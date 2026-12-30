//! How the others see the person: their picture, their name and a line about themselves. The page's is the editor of
//! `PersonalSettings.tsx` and `ProfileAvatarControls.tsx` of `platform/client-core`.

use gpui::{
    Context, Div, Entity, Render, Role, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::{
    Capability,
    identity::{
        AccountAvatarRemove, AccountAvatarRemoveInput, AccountAvatarSet, AccountAvatarSetInput,
        AccountProfileUpdate, AccountProfileUpdateInput as Edits,
    },
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Sides, Words, Workspace,
    fields::hint,
    files,
    parts::{
        Pressed, Waits, avatar, button, column, failed, input, row, small_button, symbol, toast,
        toast_problem, waiting_rows,
    },
    people::person,
    picture::square,
    pieces,
    said::{Kind, Said},
    texts::Given,
    tip::Tip,
    work,
};
use serde::Deserialize;

/// The longest name and the longest line, as the server has them.
const NAME: usize = 100;
const BIO: usize = 160;
/// How many points wide an uploaded picture is at most.
const SIDE: u32 = 256;

/// The portraits there are to choose from: `portraitCollections` of `platform/core/src/member-portraits.ts`.
const TEAM: [u32; 24] = [
    2, 62, 3, 7, 44, 8, 10, 21, 1, 17, 94, 60, 25, 97, 43, 24, 46, 85, 9, 28, 95, 90, 59, 86,
];
const OFFICE: std::ops::RangeInclusive<u32> = 101..=115;
const TECH: std::ops::RangeInclusive<u32> = 116..=130;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Portraits {
    Team,
    Office,
    Tech,
}
impl Portraits {
    const ALL: [Self; 3] = [Self::Team, Self::Office, Self::Tech];
    fn id(self) -> &'static str {
        match self {
            Self::Team => "team",
            Self::Office => "office",
            Self::Tech => "tech",
        }
    }
    fn ids(self) -> Vec<u32> {
        match self {
            Self::Team => TEAM.into(),
            Self::Office => OFFICE.collect(),
            Self::Tech => TECH.collect(),
        }
    }
    /// The ones the chosen picture is of.
    fn with(picture: Option<&str>) -> Self {
        let all = Self::ALL.into_iter();
        let mut with = all.filter(|one| {
            let mut ids = one.ids().into_iter();
            ids.any(|id| picture == Some(portrait(id).as_str()))
        });
        with.next().unwrap_or(Self::Team)
    }
}
fn portrait(id: u32) -> String {
    let set = if id < 101 { "avatarly" } else { "fluent" };
    format!("/avatars/{set}/{id}.webp")
}

/// `GET /workspace-api/identity/profile`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Who {
    id: String,
    name: String,
    picture: Option<String>,
    bio: Option<String>,
    can_edit_name: bool,
    can_edit_avatar: bool,
}

/// Nothing where there is nothing to save, or where a name is missing.
fn edits(who: &Who, name: &str, bio: &str) -> Option<Edits> {
    let (name, bio) = (name.trim(), bio.trim());
    // What differs from what is kept. A line that is empty is taken away.
    let edits = Edits {
        name: (who.can_edit_name && name != who.name).then(|| name.to_owned()),
        bio: (bio != who.bio.as_deref().unwrap_or_default()).then(|| bio.to_owned()),
    };
    let saves = edits != Edits::default() && edits.name.as_deref() != Some("");
    saves.then_some(edits)
}

pub struct Profile {
    who: Loaded<Who>,
    name: Entity<InputState>,
    bio: Entity<InputState>,
    /// The portraits that are shown, while the person chooses one.
    choosing: Option<Portraits>,
    busy: bool,
    /// Whether it is a step of something else, whose button saves it.
    within: bool,
    _heard: Vec<Subscription>,
}

impl Profile {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = |most: usize, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                InputState::new(window, cx).validate(move |text, _| text.chars().count() <= most)
            })
        };
        let (name, bio) = (field(NAME, window, cx), field(BIO, window, cx));
        let hint = cx.text("shell.profile.bioPlaceholder");
        bio.update(cx, |bio, cx| bio.set_placeholder(hint, window, cx));
        let heard = [&name, &bio].map(|field| {
            cx.subscribe_in(
                field,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.save(window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            )
        });
        let mut this = Self {
            who: Loaded::Waiting,
            name,
            bio,
            choosing: None,
            busy: false,
            within: false,
            _heard: heard.into(),
        };
        this.read(window, cx);
        this
    }

    /// The same as a step of something else.
    pub fn within(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            within: true,
            ..Self::new(window, cx)
        }
    }
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// Asks again, where nothing is being written.
    pub fn read(&mut self, window: &Window, cx: &mut Context<Self>) {
        let kept = self.who.ready().is_none_or(|_| self.edits(cx).is_none());
        if self.busy || !kept {
            return;
        }
        let asks = |api: ows_client::Api| api.get::<Who>("/workspace-api/identity/profile");
        cx.work_in(window, asks, |this, answer, window, cx| {
            this.who.take(answer);
            this.fill(window, cx);
        });
    }
    fn fill(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(who) = self.who.ready() else { return };
        let bio = who.bio.clone().unwrap_or_default();
        for (field, text) in [(&self.name, who.name.clone()), (&self.bio, bio)] {
            if field.read(cx).value() != text {
                field.update(cx, |field, cx| field.set_value(text, window, cx));
            }
        }
    }
    fn edits(&self, cx: &gpui::App) -> Option<Edits> {
        let (name, bio) = (self.name.read(cx).value(), self.bio.read(cx).value());
        edits(self.who.ready()?, &name, &bio)
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Enter in a field of a step leaves the saving to its button.
        if self.edits(cx).is_some() && !self.within {
            self.keep(window, cx, |_, _| {});
        }
    }
    /// Saves what is new and then goes on, also where nothing is. A name that is empty keeps the person here.
    pub fn keep(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Window, &mut gpui::App) + 'static,
    ) {
        if self.busy || matches!(self.who, Loaded::Waiting) {
            return;
        }
        let may_name = self.who.ready().is_some_and(|who| who.can_edit_name);
        if may_name && self.name.read(cx).value().trim().is_empty() {
            let text = cx.text("shell.profile.enterName");
            return Said::new(Kind::Problem, text).say(window, cx);
        }
        let Some(edits) = self.edits(cx) else {
            // Whoever waits is in the middle of a change of their own.
            return window.defer(cx, then);
        };
        self.busy = true;
        cx.call_in::<AccountProfileUpdate>(window, edits, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(now) => {
                    if let Some(who) = this.who.ready_mut() {
                        (who.name, who.bio) = (now.name, now.bio);
                    }
                    this.fill(window, cx);
                    this.changed(window, cx);
                    window.defer(cx, then);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
        });
        cx.notify();
    }
    /// The person has another name or picture: the client shows them from here on, wherever it draws them.
    fn changed(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(who) = self.who.ready().cloned() {
            let me = &mut cx.global_mut::<Workspace>().me.user;
            (me.name, me.picture) = (who.name, who.picture);
        }
        toast(cx.text("shell.profile.saved"), window, cx);
        cx.refresh_windows();
    }

    /// A portrait, a picture the person uploads, or none for what the organization gives everyone.
    fn show<C: Capability>(
        &mut self,
        input: C::Input,
        picture: impl FnOnce(C::Output) -> Option<String> + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        cx.call_in::<C>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(now) => {
                    if let Some(who) = this.who.ready_mut() {
                        who.picture = picture(now);
                    }
                    this.changed(window, cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
        });
        cx.notify();
    }
    fn upload(&mut self, window: &Window, cx: &mut Context<Self>) {
        files::choose(false, window, cx, |this, mut paths, window, cx| {
            let Some(path) = paths.pop() else { return };
            this.busy = true;
            let made = work::aside(move || square(&path, SIDE));
            cx.spawn_in(window, async move |this, cx| {
                let made = made.await.ok().flatten();
                let _ = this.update_in(cx, |this, window, cx| {
                    this.busy = false;
                    match made {
                        Some(content) => {
                            let input = AccountAvatarSetInput {
                                media_type: Some("image/png".into()),
                                data_base64: Some(content),
                                ..Default::default()
                            };
                            this.show::<AccountAvatarSet>(input, |now| now.picture, window, cx);
                        }
                        None => {
                            let text = cx.text("shell.profile.photoUnsupported");
                            Said::new(Kind::Problem, text).say(window, cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            cx.notify();
        });
    }

    fn picture(&self, who: &Who, cx: &mut Context<Self>) -> Div {
        let shown = self.name.read(cx).value().trim().to_owned();
        let name = if shown.is_empty() { &who.name } else { &shown };
        let face = person(&who.id, name.clone(), who.picture.clone(), 72., cx);
        let face = face.plain().square();
        let press = |id: &'static str, text: &str, cx: &Context<Self>| {
            small_button(id)
                .label(cx.text(text))
                .disabled(self.busy)
                .named(id)
        };
        let controls = if who.can_edit_avatar {
            let is_open = self.choosing.is_some();
            let choose = press("choose-portrait", "shell.profile.choosePortrait", cx).on_click(
                cx.listener(move |this, _, _, cx| {
                    let picture = this.who.ready().and_then(|who| who.picture.as_deref());
                    let first = (!is_open).then(|| Portraits::with(picture));
                    this.choosing = first;
                    cx.notify();
                }),
            );
            let upload = press("upload-photo", "shell.profile.uploadPhoto", cx)
                .on_click(cx.listener(|this, _, window, cx| this.upload(window, cx)));
            let none = who.picture.is_some().then(|| {
                press("no-photo", "shell.profile.organizationDefault", cx).on_click(cx.listener(
                    |this, _, window, cx| {
                        let input = AccountAvatarRemoveInput {};
                        this.show::<AccountAvatarRemove>(input, |now| now.picture, window, cx);
                    },
                ))
            });
            row()
                .flex_wrap()
                .gap(px(6.))
                .child(choose)
                .child(upload)
                .children(none)
        } else {
            let paint = cx.paint();
            row()
                .gap(px(6.))
                .text_color(paint.on_surface_variant)
                .child(symbol("lock").size(px(16.)))
                .says(cx.text("shell.profile.managedByOrg"))
        };
        row()
            .gap(px(14.))
            .child(face)
            .child(controls.flex_1().min_w_0())
    }

    fn gallery(&self, who: &Who, which: Portraits, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (ring, focus) = (paint.primary, paint.focus_ring);
        let tabs = Portraits::ALL.map(|one| {
            let count = i64::try_from(one.ids().len()).unwrap_or_default();
            let label = cx.text_with(
                &format!("shell.profile.collection.{}", one.id()),
                &[("count", Given::Count(count))],
            );
            pieces::segment(one.id(), label, one == which, cx)
                .named(format!("portraits {}", one.id()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choosing = Some(one);
                    cx.notify();
                }))
        });
        let faces = which.ids().into_iter().enumerate().map(|(at, id)| {
            let label: SharedString = match which {
                Portraits::Team => cx.text(&format!("shell.portrait.{id}")),
                _ => {
                    let number = i64::try_from(at + 1).unwrap_or_default();
                    let of = format!("shell.profile.fluent.{}", which.id());
                    cx.text_with(&of, &[("number", Given::Count(number))])
                }
            };
            let path = portrait(id);
            let chosen = who.picture.as_ref() == Some(&path);
            let busy = self.busy;
            div()
                .id(("portrait", id))
                .role(Role::Button)
                .aria_label(label.clone())
                .aria_selected(chosen)
                .relative()
                .p(px(2.))
                .rounded(px(10.))
                .border_2()
                .border_color(gpui::transparent_black())
                .pressed(focus)
                .when(chosen, |face| face.border_color(ring))
                .hover(|face| face.border_color(ring))
                .tip(label)
                .child(avatar("", Some(path), 44.).square())
                .named(format!("portrait {id}"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !busy {
                        let input = AccountAvatarSetInput {
                            portrait_id: Some(id.into()),
                            ..Default::default()
                        };
                        this.show::<AccountAvatarSet>(input, |now| now.picture, window, cx);
                    }
                }))
        });
        let faces: Vec<_> = faces.collect();
        column()
            .gap(px(12.))
            .child(row().child(pieces::segments(cx).children(tabs)))
            .child(row().flex_wrap().gap(px(4.)).children(faces))
    }

    fn form(&self, who: &Who, cx: &mut Context<Self>) -> Div {
        let field =
            |name: &'static str, state: &Entity<InputState>, off: bool, cx: &Context<Self>| {
                let label = cx.text(name);
                let field = input(state, cx).disabled(off).aria_label(label.clone());
                column()
                    .gap(px(6.))
                    .child(div().font_weight(ows_ui::MEDIUM).says(label))
                    .child(div().relative().child(field).named(name))
            };
        let managed = (!who.can_edit_name).then(|| hint(cx.text("shell.profile.managedByOrg"), cx));
        let named = field(
            "shell.profile.displayName",
            &self.name,
            !who.can_edit_name || self.busy,
            cx,
        )
        .children(managed);
        let about = field("shell.profile.bio", &self.bio, self.busy, cx);
        let waits = self.busy || self.edits(cx).is_none();
        let save = button("save-profile")
            .primary()
            .label(cx.text("shell.profile.save"))
            .loading(self.busy)
            .waits(waits, cx)
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
            .named("save-profile");
        let gallery = self.choosing.filter(|_| who.can_edit_avatar);
        column()
            .py(px(16.))
            .gap(px(16.))
            .child(self.picture(who, cx))
            .children(gallery.map(|which| self.gallery(who, which, cx)))
            .child(div().relative().child(named).named("display-name"))
            .child(div().relative().child(about).named("signature"))
            .when(!self.within, |form| {
                form.child(row().justify_to_end().child(save))
            })
    }
}

impl Render for Profile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.who {
            Loaded::Waiting => div().py(px(16.)).child(waiting_rows(3)).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, window: &mut Window, cx| this.read(window, cx));
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(who) => {
                let who = who.clone();
                self.form(&who, cx).into_any_element()
            }
        };
        let title = (!self.within).then(|| cx.text("shell.profile.edit"));
        pieces::group(title, vec![content], cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_what_differs_is_saved() {
        let who = Who {
            name: "Ada".into(),
            bio: Some("Numbers".into()),
            can_edit_name: true,
            ..Default::default()
        };
        assert_eq!(edits(&who, " Ada ", "Numbers"), None);
        assert_eq!(edits(&who, "  ", "Numbers and more"), None);
        let said = |edits: Option<Edits>| serde_json::to_value(edits.unwrap()).unwrap();
        assert_eq!(
            said(edits(&who, "Ada L.", "Numbers")),
            json!({"name": "Ada L."})
        );
        assert_eq!(said(edits(&who, "Ada", " ")), json!({"bio": ""}));
        // A name the organization keeps is not sent, whatever stands in the field.
        let kept = Who {
            can_edit_name: false,
            ..who
        };
        assert_eq!(edits(&kept, "Other", "Numbers"), None);
    }

    #[test]
    fn the_portraits_open_where_the_chosen_one_is() {
        assert_eq!(portrait(2), "/avatars/avatarly/2.webp");
        assert_eq!(portrait(116), "/avatars/fluent/116.webp");
        for (id, which) in [
            (62, Portraits::Team),
            (103, Portraits::Office),
            (130, Portraits::Tech),
        ] {
            assert_eq!(Portraits::with(Some(&portrait(id))), which);
        }
        assert_eq!(
            Portraits::with(Some("/workspace-api/faces/ada")),
            Portraits::Team
        );
        assert_eq!(Portraits::with(None), Portraits::Team);
    }
}

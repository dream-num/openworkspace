//! Publishing a version of a site: at which address, which version, and who will see it, which the person looks at
//! before it is done. The workspace gives a token with what it showed, and refuses one that is no longer true.

use crate::{
    access::{Names, name_of, section},
    copy_link,
    detail::{Detail, Whole},
    place, published_at,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window,
    div, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_api::sites::{
    PreviewCreate, PreviewCreateInput, PreviewCreateOutput, ProjectUpdate, ProjectUpdateInput,
    ReleasePublish, ReleasePublishInput, ReleaseUnpublish, ReleaseUnpublishInput,
    draft_versions::Draft, preview_create::Publication, project_get::Project,
};
use ows_ui::{
    CallError, Calls, Loaded, Named, Paints, Sides, Words, Workspace,
    checkbox::Checkbox,
    cut::cut,
    parts::{
        Waits, button, column, failed, framed, input, quiet, row, toast, toast_with, waiting_rows,
    },
    pick::choice_field,
};

/// The longest name an address may have.
const LONGEST: usize = 63;

struct Publish {
    detail: Entity<Detail>,
    project: Project,
    versions: Vec<Draft>,
    address: Entity<InputState>,
    version: i64,
    hidden: bool,
    review: Loaded<PreviewCreateOutput>,
    names: Names,
    /// Data of the site has to be bound again: it is published only when the person says so once more.
    repair: bool,
    busy: bool,
    /// Why it was not done.
    problem: Option<SharedString>,
    turn: usize,
    _typed: Subscription,
}

pub fn ask(detail: Entity<Detail>, whole: &Whole, window: &mut Window, cx: &mut App) {
    let dialog = cx.new(|cx| Publish::new(detail, whole, window, cx));
    window.open_dialog(cx, move |shown, window, cx| {
        let of = dialog.read(cx);
        let busy = of.busy;
        let ready = is_address(&of.address(cx)) && of.publication().is_some();
        let out = of.project.published.is_some() && of.project.access.can_publish;
        let anyway = of.repair;
        let unpublish = out.then(|| {
            let dialog = dialog.clone();
            let unpublish = button("unpublish-site")
                .ghost()
                .text_color(cx.paint().primary)
                .label(cx.text("sites.unpublish"))
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    dialog.update(cx, |this, cx| this.unpublish(window, cx));
                });
            place("unpublish-site", unpublish)
        });
        let cancel = button("cancel")
            .ghost()
            .text_color(cx.paint().primary)
            .label(cx.text("sites.cancel"))
            .on_click(|_, window, cx| window.close_dialog(cx));
        let says = if anyway {
            "sites.publishAnyway"
        } else {
            "sites.publish"
        };
        let publishes = dialog.clone();
        // It closes itself, once the workspace has published.
        let publish = button("confirm")
            .primary()
            .label(cx.text(says))
            .waits(busy || !ready, cx)
            .on_click(move |_, window, cx| {
                publishes.update(cx, |this, cx| this.publish(window, cx));
            });
        // As high as the window lets it, and scrolling inside.
        let most = ows_ui::frame::inner(window).size.height - px(240.);
        framed(shown, cx.text("sites.publishTitle"), 500.)
            .child(
                div()
                    .id("publishing")
                    .max_h(most)
                    .overflow_y_scroll()
                    .child(dialog.clone()),
            )
            .footer(
                row()
                    .w_full()
                    .gap(px(8.))
                    .justify_to_end()
                    .children(unpublish)
                    .child(place("cancel", cancel))
                    .child(place("confirm", publish)),
            )
    });
}

/// The name an address may have: 1 to 63 small letters, digits and hyphens, with none of these at either end.
fn is_address(name: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    let ends = |byte: Option<&u8>| byte.is_some_and(|&byte| plain(byte));
    let bytes = name.as_bytes();
    bytes.len() <= LONGEST
        && ends(bytes.first())
        && ends(bytes.last())
        && bytes.iter().all(|&byte| plain(byte) || byte == b'-')
}

/// `Team home 2` suggests `team-home-2`, and a name without any of the letters suggests `site`.
fn suggested(name: &str) -> String {
    let mut address = String::new();
    for letter in name.to_lowercase().chars() {
        if letter.is_ascii_alphanumeric() {
            address.push(letter);
        } else if !address.is_empty() && !address.ends_with('-') {
            address.push('-');
        }
    }
    address.truncate(50);
    let address = address.trim_matches('-');
    if address.is_empty() {
        "site".into()
    } else {
        address.into()
    }
}

impl Publish {
    fn new(
        detail: Entity<Detail>,
        whole: &Whole,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let project = whole.project.clone();
        let address = project
            .address
            .clone()
            .unwrap_or_else(|| suggested(&project.name));
        let address = cx.new(|cx| InputState::new(window, cx).default_value(address));
        let typed = cx.subscribe(&address, |_, _, event, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });
        let mut this = Self {
            detail,
            versions: whole.versions.clone(),
            address,
            version: project.version,
            hidden: project.search_indexing != Some(true),
            project,
            review: Loaded::Waiting,
            names: Names::default(),
            repair: false,
            busy: false,
            problem: None,
            turn: 0,
            _typed: typed,
        };
        this.look(cx);
        this
    }

    /// Asks who will see the version, and what it carries.
    fn look(&mut self, cx: &mut Context<Self>) {
        self.review = Loaded::Waiting;
        self.repair = false;
        self.turn += 1;
        let turn = self.turn;
        let input = PreviewCreateInput {
            site: self.project.id.clone(),
            version: Some(self.version),
            publication: Some(true),
        };
        cx.call::<PreviewCreate>(input, move |this, answer, cx| {
            if this.turn != turn {
                return;
            }
            this.review.take(answer);
            let audience = this
                .review
                .ready()
                .and_then(|review| review.publication.as_ref())
                .map(|publication| publication.audience.clone())
                .unwrap_or_default();
            let ids = audience.into_iter().filter_map(|subject| subject.id);
            Names::read(ids.collect(), cx, |this| &mut this.names);
            cx.notify();
        });
        cx.notify();
    }

    fn address(&self, cx: &App) -> String {
        self.address.read(cx).value().trim().to_lowercase()
    }

    /// What the workspace showed of the version, with the token that says so.
    fn publication(&self) -> Option<&Publication> {
        self.review.ready()?.publication.as_ref()
    }
    fn refuse(&mut self, error: &CallError, cx: &mut Context<Self>) {
        self.busy = false;
        self.problem = Some(cx.problem(error));
        cx.notify();
    }

    /// Takes the site down.
    fn unpublish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.busy, self.problem) = (true, None);
        cx.notify();
        let input = ReleaseUnpublishInput {
            site: self.project.id.clone(),
        };
        cx.call_in::<ReleaseUnpublish>(window, input, |this, answer, window, cx| match answer {
            Ok(_) => {
                window.close_dialog(cx);
                toast(cx.text("sites.unpublished"), window, cx);
                this.detail.update(cx, |detail, cx| detail.changed(cx));
            }
            Err(error) => this.refuse(&error, cx),
        });
    }

    fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let address = self.address(cx);
        if !is_address(&address) {
            return self.address.update(cx, |field, cx| field.focus(window, cx));
        }
        let review = self.publication().map(|shown| shown.token.clone());
        let Some(review) = review.filter(|_| !self.busy) else {
            return;
        };
        (self.busy, self.problem) = (true, None);
        cx.notify();
        let publish = ReleasePublishInput {
            site: self.project.id.clone(),
            version: Some(self.version),
            address: Some(address),
            confirm_repair: self.repair.then_some(true),
            review: Some(review),
        };
        let found = !self.hidden;
        let changes =
            self.project.access.can_manage && found != (self.project.search_indexing == Some(true));
        if !changes {
            return self.release(publish, window, cx);
        }
        let input = ProjectUpdateInput {
            site: self.project.id.clone(),
            search_indexing: Some(found),
            ..Default::default()
        };
        cx.call_in::<ProjectUpdate>(
            window,
            input,
            move |this, answer, window, cx| match answer {
                Ok(project) => {
                    this.project = project;
                    this.release(publish, window, cx);
                }
                Err(error) => this.refuse(&error, cx),
            },
        );
    }

    fn release(&mut self, input: ReleasePublishInput, window: &mut Window, cx: &mut Context<Self>) {
        cx.call_in::<ReleasePublish>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(done) => {
                    window.close_dialog(cx);
                    let address = done.address;
                    let url = published_at(&address, cx);
                    let said = cx.text_with("sites.publishedAt", &[("url", url.into())]);
                    let copies =
                        move |window: &mut Window, cx: &mut App| copy_link(&address, window, cx);
                    toast_with(said, cx.text("sites.copyLink"), copies, window, cx);
                    this.detail.update(cx, |detail, cx| detail.changed(cx));
                }
                Err(error) => {
                    let code = error.code();
                    // Who sees it changed since it was shown: it is shown again.
                    if code == "conflict" {
                        this.look(cx);
                    }
                    this.repair = code == "precondition_failed";
                    this.refuse(&error, cx);
                }
            }
            cx.notify();
        });
    }

    fn draw_versions(&self, cx: &mut Context<Self>) -> AnyElement {
        let label = |version: i64, cx: &App| {
            let made = self.versions.iter().find(|one| one.version == version);
            match made {
                Some(made) => cx.text_with(
                    "sites.versionBy",
                    &[
                        ("version", version.into()),
                        ("name", (&made.created_by.name).into()),
                    ],
                ),
                None => cx.text_with("sites.version", &[("version", version.into())]),
            }
        };
        let (this, at) = (cx.entity().downgrade(), self.version);
        let choices: Vec<_> = match self.versions.is_empty() {
            true => vec![(at, label(at, cx))],
            false => {
                let made = self.versions.iter().map(|one| one.version);
                made.map(|version| (version, label(version, cx))).collect()
            }
        };
        choice_field("version", &at, choices, move |version, _, cx| {
            let _ = this.update(cx, |this, cx| {
                this.version = version;
                this.look(cx);
            });
        })
        .into_any_element()
    }

    fn draw_review(&self, cx: &mut Context<Self>) -> AnyElement {
        let review = match &self.review {
            Loaded::Waiting => return waiting_rows(2).into_any_element(),
            Loaded::Failed(error) => {
                let retry = cx.listener(|this, _, _, cx| this.look(cx));
                return failed(error, retry, cx).into_any_element();
            }
            Loaded::Ready(review) => review,
        };
        let Some(publication) = &review.publication else {
            return div().into_any_element();
        };
        let lines = |text: Vec<SharedString>| {
            text.into_iter()
                .map(|text| row().gap(px(8.)).child("\u{2022}").child(cut(text)))
        };
        let seen = publication.audience.iter().map(|subject| {
            let (_, name) = name_of(&subject.kind, subject.id.as_deref(), &self.names, cx);
            name
        });
        let media = publication.media.iter().map(|file| {
            let hash = file.hash.get(..12).unwrap_or(&file.hash);
            format!("{}  {hash}", file.path).into()
        });
        let media = (!publication.media.is_empty()).then(|| {
            section(cx.text("sites.media"))
                .pt(px(12.))
                .children(lines(media.collect()))
        });
        let inherited = publication
            .inherited
            .then(|| quiet(cx.text("sites.inheritedViewers"), cx).whitespace_normal());
        column()
            .gap(px(4.))
            .children(lines(seen.collect()))
            .children(inherited)
            .children(media)
            .named("review")
            .into_any_element()
    }
}

impl Render for Publish {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let address = self.address(cx);
        let right = is_address(&address);
        let host = Workspace::of(cx).api.address().to_string();
        let host = host
            .split_once("://")
            .map_or(host.as_str(), |parts| parts.1);
        let host = quiet(format!("{host}/s/"), cx).ps(px(4.));
        let address = input(&self.address, cx)
            .prefix(host)
            .aria_label(cx.text("sites.address"));
        let lead = if right {
            quiet(cx.text("sites.addressStays"), cx).text_size(px(13.))
        } else {
            quiet(cx.text("sites.addressRule"), cx)
                .text_color(cx.paint().error)
                .named("address-wrong")
        };
        let address = column()
            .gap(px(4.))
            .child(place("address", address))
            .child(lead.whitespace_normal());
        let problem = self.problem.clone().map(|problem| {
            let ink = cx.paint().error;
            div()
                .relative()
                .text_color(ink)
                .says(problem)
                .named("problem")
        });
        let hidden = Checkbox::new("hidden")
            .label(cx.text("sites.notInSearch"))
            .checked(self.hidden)
            .disabled(!self.project.access.can_manage || self.busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.hidden = !this.hidden;
                cx.notify();
            }));
        let versions = self.draw_versions(cx);
        column()
            .gap(px(16.))
            .children(problem)
            .child(labeled(cx.text("sites.address"), address, cx))
            .child(labeled(cx.text("sites.whichVersion"), versions, cx))
            .child(under(cx.text("sites.whoSees"), self.draw_review(cx)))
            .child(under(
                cx.text("sites.searchSettings"),
                place("hidden", hidden),
            ))
            .named("publish-dialog")
    }
}

/// A field of this dialog: its label is as large as the text, as on the page.
fn labeled(label: SharedString, field: impl IntoElement, cx: &App) -> Div {
    let label = div()
        .text_size(px(14.))
        .line_height(px(20.))
        .font_weight(ows_ui::MEDIUM)
        .text_color(cx.paint().on_surface_variant)
        .says(label);
    column().gap(px(6.)).child(label).child(field)
}
fn under(title: SharedString, body: impl IntoElement) -> Div {
    section(title)
        .pt(px(4.))
        .child(div().pt(px(4.)).child(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_follows_the_rule() {
        for name in ["a", "team-home-2", "2026"] {
            assert!(is_address(name), "{name}");
        }
        for name in [
            "",
            "-team",
            "team-",
            "Team",
            "te am",
            "t\u{e9}am",
            &"a".repeat(64),
        ] {
            assert!(!is_address(name), "{name}");
        }
    }

    #[test]
    fn a_name_suggests_an_address() {
        assert_eq!(suggested("Team home  2!"), "team-home-2");
        assert_eq!(suggested("\u{56e2}\u{961f}"), "site");
        assert!(is_address(&suggested(&"long name ".repeat(12))));
    }
}

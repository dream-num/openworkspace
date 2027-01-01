//! The settings: the page's list of them, and the parts the client draws itself. What is about the person is kept in the
//! workspace and holds on the page too; what is about this computer stays here.

mod elsewhere;
mod list;
mod look;
mod profile;
mod region;
pub(crate) mod told;

pub use elsewhere::arrived;
pub(crate) use elsewhere::{Elsewhere, Invitation};
pub(crate) use list::{ATTENTION, Models, Place, To, Whom, among, groups};

use crate::{
    account::here_is_personal,
    computer::Computer,
    local::part::LocalPart,
    shell::{Elsewhere as Another, Ended},
};
use gpui::{
    AnyElement, AnyView, App, Context, Div, Entity, EventEmitter, FontWeight, Render, SharedString,
    Window, div, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use list::{Part, named};
use ows_api::{
    identity::{OnboardingGet, OnboardingGetInput, OnboardingGetOutput},
    localization::PreferencesGetOutput,
    organization::{PeopleGet, PeopleGetInput, people_get::PeopleItem},
};
use ows_client::workspaces;
use ows_ui::{
    Calls, Entry, Named, News, Paints, Route, SettingsPart, Sides, Words, Workspace, beside, marks,
    offer::leave,
    open,
    parts::{
        Worded, column, confirm, glyph, heading, main_head, quiet, row, side, side_head, side_row,
        side_section, small_button, symbol,
    },
    people::person,
    pieces,
};
pub use profile::Profile;
use region::Region;
use std::{collections::HashMap, rc::Rc};
use told::Told;

/// What the menu under the person's picture says of them besides their name.
#[derive(Clone, Debug, Default)]
pub struct Standing {
    /// Their department and their title.
    pub details: Option<SharedString>,
    /// How many steps of the first-time setup are left.
    pub steps: usize,
    pub is_guest: bool,
}
/// How wide the lines of the settings grow, with the room around them.
const WIDTH: f32 = 832.;

pub struct Settings {
    entries: Rc<Vec<Entry>>,
    /// Whether the workspace has a model, for what is only useful with one.
    models: Models,
    /// What is open of the list, by its id.
    open: Place,
    /// The page of an app that is nothing but settings, while it is what is open.
    page: Option<AnyView>,
    /// The views the apps bring, each made once.
    views: HashMap<&'static str, AnyView>,
    profile: Entity<Profile>,
    look: Entity<look::Look>,
    region: Entity<Region>,
    told: Entity<Told>,
    computer: Option<(Entity<Computer>, Entity<LocalPart>)>,
    pub standing: Standing,
    pub elsewhere: Elsewhere,
    /// The keys of the menu under the person's picture.
    pub menu: gpui::FocusHandle,
    _subscriptions: Vec<gpui::Subscription>,
}
impl EventEmitter<Ended> for Settings {}

impl Settings {
    pub fn new(
        preferences: PreferencesGetOutput,
        entries: Rc<Vec<Entry>>,
        models: Models,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hub = Workspace::hub(cx);
        let heard = cx.subscribe_in(&hub, window, |this, _, news: &News, window, cx| {
            let changed = |kind: &str| match news {
                News::Event(event) => event.kind.starts_with(kind),
                News::Reread => true,
                _ => false,
            };
            if changed("localization.") {
                this.read_words(window, cx);
            }
            if changed("identity.account.") {
                this.profile
                    .update(cx, |profile, cx| profile.read(window, cx));
            }
        });
        let mut subscriptions = vec![heard];
        let computer = (!Workspace::of(cx).api.is_offline()).then(|| {
            let computer = cx.new(Computer::new);
            let local = cx.new(LocalPart::new);
            subscriptions
                .push(cx.subscribe(&computer, |_, _, ended: &Ended, cx| cx.emit(ended.clone())));
            subscriptions
                .push(cx.subscribe(&local, |_, _, ended: &Ended, cx| cx.emit(ended.clone())));
            (computer, local)
        });
        let region = cx.new(|cx| Region::new(preferences, &entries, window, cx));
        region.update(cx, |region, cx| region.read(window, cx));
        Self {
            open: list::FIRST,
            page: None,
            standing: Standing::default(),
            elsewhere: Elsewhere::default(),
            menu: cx.focus_handle(),
            entries,
            models,
            views: HashMap::new(),
            profile: cx.new(|cx| Profile::new(window, cx)),
            look: cx.new(|_| look::Look),
            region,
            told: cx.new(Told::new),
            computer,
            _subscriptions: subscriptions,
        }
    }

    /// Asks for the person's language and what the organization says in it.
    pub fn read_words(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.region.update(cx, |region, cx| region.read(window, cx));
    }

    /// What the menu says of the person, asked when it opens.
    pub fn read_standing(&mut self, cx: &mut Context<Self>) {
        self.read_elsewhere(cx);
        let me = Workspace::of(cx).me.clone();
        self.standing.is_guest = me.workspace.is_some_and(|here| here.role == "guest");
        if !self.standing.is_guest {
            let ids = vec![me.user.id];
            cx.call::<PeopleGet>(PeopleGetInput { ids }, |this, answer, _| {
                let Ok(answer) = answer else { return };
                this.standing.details = answer.people.first().and_then(details);
            });
        }
        cx.call::<OnboardingGet>(OnboardingGetInput {}, |this, answer, _| {
            this.standing.steps = answer.map_or(0, |answer| {
                steps_left(&answer, this.standing.is_guest, this.models.there)
            });
        });
    }

    pub fn services(&mut self, entries: Rc<Vec<Entry>>, cx: &mut Context<Self>) {
        self.region
            .update(cx, |region, cx| region.services(&entries, cx));
        self.entries = entries;
        let parts = SettingsPart::all(cx);
        self.views
            .retain(|id, _| parts.iter().any(|part| part.id == *id));
        if !self
            .groups(cx)
            .iter()
            .any(|(_, places)| places.iter().any(|place| place.id == self.open.id))
        {
            self.page = None;
            self.open = list::FIRST;
        }
        cx.notify();
    }

    /// The groups of the list, for this person.
    fn groups(&self, cx: &App) -> Vec<(&'static str, Vec<Place>)> {
        let whom = Whom::of(Workspace::of(cx), self.models);
        let mut groups = groups(&self.entries, &SettingsPart::all(cx), whom);
        if self.computer.is_none() {
            groups.retain(|(title, _)| *title != "shell.settings.section.computer");
        }
        groups
    }

    /// Opens one of the parts, the client's own or an app's, by its id: `settings/<part>`.
    pub fn show(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = named(id);
        let groups = self.groups(cx);
        let mut places = groups.into_iter().flat_map(|(_, places)| places);
        if let Some(place) = places.find(|place| place.id == id) {
            self.press(place, window, cx);
        }
    }
    /// Puts the page of such an app beside the list, at the address given.
    pub fn hold(&mut self, route: &Route, page: AnyView, cx: &mut Context<Self>) {
        if let Some(place) = list::at(route) {
            self.open = place;
        }
        self.page = Some(page);
        cx.notify();
    }
    /// The settings themselves are open again: what was looked at last, or else their first page.
    pub fn alone(&mut self, cx: &mut Context<Self>) {
        self.page = None;
        if matches!(self.open.to, To::App(..)) {
            self.open = list::FIRST;
        }
        cx.notify();
    }
    fn press(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        match place.to {
            To::App(..) => return open(place.route(), window, cx),
            To::Added(id) => self.make(id, window, cx),
            To::Own(Part::Notices) => self.make(ATTENTION, window, cx),
            To::Own(_) => {}
        }
        self.open = place;
        self.page = None;
        cx.notify();
    }
    /// Makes the view an app brings, the first time it is opened.
    fn make(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let part = SettingsPart::all(cx).into_iter().find(|part| part.id == id);
        if let Some(part) = part.filter(|_| !self.views.contains_key(id)) {
            let view = (part.view)(window, cx);
            self.views.insert(id, view);
        }
    }

    /// Goes to another workspace, once everything that is open here may go.
    pub fn go_elsewhere(&mut self, to: Another, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity();
        leave(window, cx, move |_, cx| {
            this.update(cx, |_, cx| cx.emit(Ended::Elsewhere(to)));
        });
    }

    /// Asks, and signs out of this computer.
    pub fn sign_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity();
        let (title, lead, action) = if here_is_personal(cx) {
            (
                "shell.local.leave.title",
                "shell.local.leave.lead",
                "shell.local.leave",
            )
        } else if Workspace::of(cx).is_waiting() {
            (
                "shell.account.signOut.title",
                "shell.account.signOut.waiting",
                "shell.account.signOut",
            )
        } else {
            (
                "shell.account.signOut.title",
                "shell.account.signOut.lead",
                "shell.account.signOut",
            )
        };
        // With several of them the question says which one.
        let store = &Workspace::of(cx).store;
        let here = Workspace::of(cx).api.address();
        let several = workspaces::all(store).len() > 1 && !here_is_personal(cx);
        let title = match workspaces::of(store, here) {
            Some(known) if several => {
                let name = known.name();
                cx.text_with("shell.account.signOut.of", &[("name", name.into())])
            }
            _ => cx.text(title),
        };
        confirm(
            title,
            cx.text(lead),
            cx.text(action),
            false,
            move |window, cx| {
                let this = this.clone();
                leave(window, cx, move |_, cx| {
                    this.update(cx, |_, cx| cx.emit(Ended::SignOut));
                });
            },
            window,
            cx,
        );
    }

    /// Where this computer is signed in, and the way out of it.
    fn signed_in(&self, cx: &mut Context<Self>) -> Div {
        let workspace = Workspace::of(cx);
        let here = workspace.me.workspace.as_ref();
        let organization = here.map(|here| SharedString::from(here.name.clone()));
        let address = workspace.api.address().clone();
        let page = address.to_string();
        let name = organization.unwrap_or_else(|| address.name().into());
        let browser = small_button("page")
            .icon(glyph("open_in_new"))
            .worded(cx.text("shell.account.page"))
            .on_click(move |_, _, cx| cx.open_url(&page));
        let label = if here_is_personal(cx) {
            "shell.local.leave"
        } else {
            "shell.account.signOut"
        };
        let out = small_button("sign-out")
            .icon(glyph("logout"))
            .worded(cx.text(label))
            .named("sign-out")
            .on_click(cx.listener(|this, _, window, cx| this.sign_out(window, cx)));
        let line = pieces::choice(
            name,
            Some(address.name().into()),
            row().gap(px(8.)).child(browser).child(out),
            cx,
        );
        pieces::group(
            Some(cx.text("shell.account.here")),
            vec![line.into_any_element()],
            cx,
        )
    }

    fn own_part(&self, part: Part, cx: &mut Context<Self>) -> AnyElement {
        let body = column().gap(px(20.));
        let body = match part {
            Part::Personal => body.child(self.profile.clone()).child(self.look.clone()),
            Part::Region => body.child(self.region.clone()),
            Part::Notices => body.child(self.told.clone()),
            Part::Computer => match &self.computer {
                Some((computer, local)) => body
                    .child(self.signed_in(cx))
                    .child(local.clone())
                    .child(computer.clone()),
                None => body,
            },
        };
        div()
            .id(self.open.id)
            .size_full()
            .overflow_y_scrollbar()
            .child(pieces::page(WIDTH).child(body))
            .into_any_element()
    }

    /// Who the settings are about, over the list.
    fn who(&self, cx: &App) -> Div {
        let paint = cx.paint();
        let me = Workspace::of(cx).me.user.clone();
        let words = column()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::BOLD)
                    .child(ows_ui::cut::cut(me.name.clone())),
            )
            .children(me.email.clone().map(|email| {
                quiet(email, cx)
                    .truncate()
                    .text_color(paint.on_chrome_container)
                    .opacity(0.76)
            }));
        row()
            .flex_none()
            .mx(px(10.))
            .px(px(6.))
            .pb(px(12.))
            .gap(px(10.))
            .border_b_1()
            .border_color(paint.on_chrome_container.opacity(0.16))
            .child(
                person(&me.id, me.name, me.picture, 36., cx)
                    .plain()
                    .square(),
            )
            .child(words)
    }
    fn row(&self, place: Place, cx: &mut Context<Self>) -> AnyElement {
        let label = cx.text(place.name);
        let icon = if place.icon == marks::STAR {
            // Its own face, as soon as it is known.
            let agent = beside::all(cx).into_iter();
            let face = agent.filter_map(|one| (one.face)(18., cx)).next();
            face.unwrap_or_else(|| marks::star(18.))
        } else {
            symbol(place.icon).size(px(18.)).into_any_element()
        };
        side_row(place.id, label.clone(), self.open.id == place.id, cx)
            .child(icon)
            .child(div().min_w_0().truncate().child(ows_ui::cut::cut(label)))
            .named(format!("settings {}", place.id))
            .on_click(cx.listener(move |this, _, window, cx| this.press(place, window, cx)))
            .into_any_element()
    }
}

/// A department with those over it, and a title: `Engineering / Core \u{b7} Designer`.
fn details(card: &PeopleItem) -> Option<SharedString> {
    let path = card.department_path.as_deref().unwrap_or_default();
    let path: Vec<_> = path.split('/').map(str::trim).collect();
    let path: Vec<_> = path.into_iter().filter(|name| !name.is_empty()).collect();
    let title = card.title.as_deref().unwrap_or_default().trim();
    let parts = [path.join(" / "), title.to_owned()];
    let parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join(" \u{b7} ").into())
}

/// The steps of what everyone is asked at first that are for this person, in their order.
pub fn steps_shown(is_guest: bool, models: bool) -> &'static [&'static str] {
    match (is_guest, models) {
        (true, _) => &["profile"],
        (_, false) => &["profile", "skills"],
        _ => &["profile", "agent", "skills"],
    }
}

/// How many of the steps are left that the page shows this person: `onboardingFor` of `platform/client-core`.
fn steps_left(progress: &OnboardingGetOutput, is_guest: bool, models: bool) -> usize {
    if progress.state == "completed" {
        return 0;
    }
    let shown = steps_shown(is_guest, models);
    let left = progress.remaining_steps.iter();
    left.filter(|step| shown.contains(&step.as_str())).count()
}

impl Settings {
    /// What is open of those that are drawn here, under its head.
    fn draw_open(&self, cx: &mut Context<Self>) -> Div {
        let view = match self.open.to {
            To::Added(id) => self.views.get(id),
            To::Own(Part::Notices) => self.views.get(ATTENTION),
            _ => None,
        };
        let body = match (view.cloned(), self.open.to) {
            (Some(view), _) => view.into_any_element(),
            (None, To::Own(part)) => self.own_part(part, cx),
            (None, _) => div().into_any_element(),
        };
        column()
            .size_full()
            .child(main_head(cx).child(heading(cx.text(self.open.name))))
            .child(pieces::ground(cx).child(div().flex_1().min_h_0().child(body)))
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = vec![];
        for (title, places) in self.groups(cx) {
            rows.push(side_section(cx.text(title)).into_any_element());
            rows.extend(places.into_iter().map(|place| self.row(place, cx)));
        }
        let content = match self.page.clone() {
            Some(page) => page.into_any_element(),
            None => self.draw_open(cx).into_any_element(),
        };
        let content = div().flex_1().min_w_0().h_full().child(content);
        let rows = div()
            .id("settings-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .child(column().pb(px(16.)).children(rows));
        div()
            .along()
            .size_full()
            .child(
                side(cx)
                    .child(side_head(cx.text("shell.settings"), div()))
                    .child(self.who(cx))
                    .child(rows),
            )
            .child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_says_where_the_person_works() {
        let card = |path: &str, title: &str| PeopleItem {
            department_path: Some(path.into()),
            title: Some(title.into()),
            ..Default::default()
        };
        assert_eq!(
            details(&card("/Engineering/Core", " Designer ")).unwrap(),
            "Engineering / Core \u{b7} Designer"
        );
        assert_eq!(details(&card("", "Designer")).unwrap(), "Designer");
        assert_eq!(details(&card("/", "")), None);
        assert_eq!(details(&PeopleItem::default()), None);
    }

    #[test]
    fn it_counts_the_steps_the_page_shows() {
        let progress = |state: &str| OnboardingGetOutput {
            state: state.into(),
            remaining_steps: vec!["profile".into(), "agent".into()],
            ..Default::default()
        };
        let now = progress("in_progress");
        assert_eq!(steps_left(&now, false, true), 2);
        assert_eq!(steps_left(&now, false, false), 1);
        assert_eq!(steps_left(&now, true, true), 1);
        assert_eq!(steps_left(&progress("completed"), false, true), 0);
        assert_eq!(steps_left(&Default::default(), false, true), 0);
    }
}

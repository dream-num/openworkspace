//! The page: the views of the groups on the left, the groups of the one that is chosen, and beside a group that is open
//! the same groups in short lines.

use crate::{
    create, faces,
    list::{List, Star, Stars, groups, stars},
    shared::*,
};
use gpui::{Div, Pixels, Subscription};
use gpui_component::input::{InputEvent, InputState};
use ows_api::organization::{GroupCreation, GroupCreationInput};
use ows_ui::{
    Page, Sides,
    edge::Limits,
    lists::{self, Lists},
    workspace::{Neighbor, Opened},
};

const VIEWS: [(&str, &str); 5] = [
    ("my_groups", "group"),
    ("recent", "schedule"),
    ("all", "corporate_fare"),
    ("favorite", "folder"),
    ("stars", "star"),
];
/// What a group is read in before the views have room beside it as well.
const CONTENT: f32 = 600.;

/// What a view lists.
#[derive(Clone)]
enum Listed {
    Group(Box<Group>),
    Star(Box<Star>),
}
impl Listed {
    fn route(&self) -> Route {
        match self {
            Self::Group(group) => place(&group.id),
            Self::Star(star) => {
                let topic = &star.topic;
                Route::of(["groups", &topic.group_id, "conversations", &topic.id])
            }
        }
    }
    /// Its name, and what stands under it.
    fn words(&self, cx: &App) -> (SharedString, SharedString) {
        match self {
            Self::Group(group) => {
                let count = [("count", (group.member_count as i64).into())];
                let members = || cx.text_with("groups.app.memberCount", &count);
                let under = group.email.clone().or(group.description.clone());
                let under = under.map_or_else(members, SharedString::from);
                (group.name.clone().into(), under)
            }
            Self::Star(star) => (star.topic.subject.clone().into(), star.group.clone().into()),
        }
    }
}

pub struct Groups {
    view: String,
    /// The page of a view, by its name.
    current: Option<(String, Box<dyn Opened>)>,
    creates: bool,
    lists: Lists,
    /// The group that is open at the right.
    open: Option<Route>,
    /// What stands beside it. Read when it is needed, and again when something changed.
    listed: Loaded<Vec<Listed>>,
    turn: usize,
    /// What was opened is still to be brought into sight.
    unseen: bool,
    /// The page of the view is there again, and what was done beside it is not in it yet.
    back: bool,
    search: Entity<InputState>,
    _heard: [Subscription; 2],
}

impl Groups {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = GroupCreationInput {};
        cx.call::<GroupCreation>(input, |this, answer, _| {
            this.creates = answer.is_ok_and(|answer| answer.allowed);
        });
        let placeholder = cx.text("groups.app.searchPlaceholder");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let heard = [
            cx.subscribe(&search, |_, _, event, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            }),
            cx.follow(&["organization."], |this: &mut Self, cx| {
                if this.lists.is_beside() {
                    this.read(cx);
                }
            }),
        ];
        Self {
            view: "my_groups".into(),
            current: None,
            creates: false,
            lists: Lists::kept("groups", CONTENT, cx),
            open: None,
            listed: Loaded::Waiting,
            turn: 0,
            unseen: false,
            back: false,
            search,
            _heard: heard,
        }
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let (turn, view) = (self.turn, self.view.clone());
        let work = move |api: Api| -> Answer<Vec<Listed>> {
            if view == "stars" {
                return Ok(stars(&api)?
                    .into_iter()
                    .map(|star| Listed::Star(Box::new(star)))
                    .collect());
            }
            let groups = groups(&api, &view)?.into_iter();
            Ok(groups.map(|group| Listed::Group(Box::new(group))).collect())
        };
        cx.work(work, move |this, answer, cx| {
            if this.turn != turn {
                return;
            }
            this.listed.take(answer);
            let listed = this.listed.ready().into_iter().flatten();
            let new = listed.filter_map(|one| match one {
                Listed::Group(group) if group.picture.is_none() => Some(group.id.clone()),
                _ => None,
            });
            faces::read(new.collect(), cx, |_, cx| cx.notify());
            this.see(cx);
        });
    }
    fn found(&self, cx: &App) -> Vec<Listed> {
        let words = self.search.read(cx).value().trim().to_lowercase();
        let fits = |one: &&Listed| {
            let (name, under) = one.words(cx);
            words.is_empty() || format!("{name} {under}").to_lowercase().contains(&words)
        };
        let listed = self.listed.ready().into_iter().flatten();
        listed.filter(fits).cloned().collect()
    }
    /// Whether it is what is open: a conversation the person starred where that is, and otherwise its group.
    fn is_open(&self, one: &Listed) -> bool {
        let open = self.open.as_ref();
        open.is_some_and(|open| open.path.starts_with(&one.route().path))
    }
    fn see(&mut self, cx: &mut Context<Self>) {
        if self.unseen
            && self.listed.ready().is_some()
            && let Some(line) = self.found(cx).iter().position(|one| self.is_open(one))
        {
            self.unseen = false;
            self.lists.sees(line);
        }
        cx.notify();
    }

    fn draw_side(&self, cx: &mut Context<Self>) -> Div {
        // Beside an open group the list has it.
        let create = (self.creates && !self.lists.is_beside()).then(|| {
            side_main("create", cx)
                .icon(glyph("add").size(px(18.)))
                .label(cx.text("groups.createAction"))
                .accessibility_label(cx.text("groups.create"))
                .on_click(|_, window, cx| create::ask(window, cx))
                .named("create")
        });
        let rows = VIEWS.map(|(view, icon)| {
            let name = cx.text(&format!("groups.app.filter.{view}"));
            side_row(view, name.clone(), self.view == view, cx)
                .child(symbol(icon).size(px(18.)))
                .says(name)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.lists.chose();
                    open(Route::of(["groups"]).with("view", view), window, cx);
                }))
                .named(format!("view {view}"))
        });
        let create = create.map(IntoElement::into_any_element);
        side(cx)
            .child(side_head(
                cx.text("groups.app.title"),
                row().children(create),
            ))
            .child(column().children(rows))
    }

    fn draw_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let title = cx.text(&format!("groups.app.filter.{}", self.view));
        let create = self.creates.then(|| {
            icon_button("create", "add", cx.text("groups.create"))
                .on_click(|_, window, cx| create::ask(window, cx))
                .named("create")
        });
        let head = self
            .lists
            .head(|this| &mut this.lists, title, div().children(create), cx);
        let list = match &self.listed {
            Loaded::Waiting => waiting_rows(8).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.listed = Loaded::Waiting;
                    this.read(cx);
                });
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(_) => {
                let listed = self.found(cx);
                if listed.is_empty() {
                    let words = cx.text(&format!("groups.emptyView.{}", self.view));
                    empty("group", words, None, cx).into_any_element()
                } else {
                    let count = listed.len();
                    let line = move |this: &mut Self,
                                     at: usize,
                                     _: &mut Window,
                                     cx: &mut Context<Self>| {
                        this.draw_line(&listed[at], cx)
                    };
                    self.lists.lines(count, line, cx).into_any_element()
                }
            }
        };
        column()
            .size_full()
            .bg(cx.paint().surface)
            .child(head)
            .child(lists::search(&self.search, cx))
            .child(div().flex_1().min_h_0().flex().flex_col().child(list))
            .into_any_element()
    }
    fn draw_line(&self, one: &Listed, cx: &mut Context<Self>) -> AnyElement {
        let (name, under) = one.words(cx);
        let to = one.route();
        let id = SharedString::from(to.path.join("/"));
        let sign = match one {
            Listed::Group(group) => preview(group, cx).into_any_element(),
            Listed::Star(_) => {
                let ink = cx.paint().primary;
                let sign = symbol("star-fill").size(px(18.)).text_color(ink);
                sign.into_any_element()
            }
        };
        lists::item(id, self.is_open(one), cx)
            .aria_label(name.clone())
            .on_click(move |_, window, cx| open(to.clone(), window, cx))
            .child(sign)
            .child(lists::words(name.clone(), under, cx))
            .named(format!("group {name}"))
            .into_any_element()
    }
}

impl Page for Groups {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        if route.get("create").is_some() {
            create::ask(window, cx);
        }
        let asked = route.get("view").map(str::to_owned);
        let browsing = route.get("browse").map(|_| "all".to_owned());
        let known = |view: &String| VIEWS.iter().any(|(known, _)| known == view);
        if let Some(view) = asked.or(browsing).filter(known)
            && self.view != view
        {
            self.view = view;
            self.listed = Loaded::Waiting;
            if self.lists.is_beside() {
                self.read(cx);
            }
        }
        let new = |(open, _): &(String, _)| *open != self.view;
        if self.current.as_ref().is_none_or(new) {
            let view = self.view.clone();
            let page: Box<dyn Opened> = if view == "stars" {
                Box::new(cx.new(|cx| Board::new(window, cx, Stars::new)))
            } else {
                let list = |window: &mut Window, cx: &mut Context<_>| List::new(view, window, cx);
                Box::new(cx.new(|cx| Board::new(window, cx, list)))
            };
            self.current = Some((self.view.clone(), page));
        }
        cx.notify();
    }
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, page)) = &self.current {
            page.shown(shown, window, cx);
        }
    }
    fn beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        let was = self.lists.is_beside();
        let other = other.filter(|other| other.place.part(0) == Some("groups"));
        let open = other.as_ref().map(|other| other.place.clone());
        let stands = self.lists.beside(other.as_ref(), cx);
        self.back |= was && stands.is_none();
        if self.open != open || was != stands.is_some() {
            (self.unseen, self.open) = (open.is_some(), open);
            // The server announces no new group: one that was just made is not among them yet.
            let known = self.listed.ready().into_iter().flatten();
            let is_known = known.into_iter().any(|one| self.is_open(one));
            if stands.is_some() && (!was || !is_known) {
                self.read(cx);
            }
            self.see(cx);
        }
        stands
    }
    fn keeps(&self, route: &Route) -> bool {
        route.path.len() == 1
    }
}

impl Render for Groups {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((_, page)) = self.current.as_ref().filter(|_| self.back) {
            page.shown(true, window, cx);
            self.back = false;
        }
        let content = if self.lists.is_beside() {
            self.draw_list(cx)
        } else {
            let page = self.current.as_ref();
            let page = page.map(|(_, page)| page.view());
            div().size_full().children(page).into_any_element()
        };
        let side = |cx: &mut Context<Self>| self.draw_side(cx);
        self.lists.draw(|this| &mut this.lists, side, content, cx)
    }
}

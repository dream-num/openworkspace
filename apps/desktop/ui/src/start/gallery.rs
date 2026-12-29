//! The templates over the files of an app: the product's in the groups of the administrators, and beside them the ones
//! that the organization published. The page's `TemplateRow.tsx`.

use super::{
    EDGE, GAP, Shown, card, cover, eye, lines, new_mark, over_card, published::Published, sheet,
};
use crate::{
    Calls, Loaded, Named, Paints, Route, Words, Workspace,
    cut::cut,
    loading::Bar,
    parts::{
        Worded, column, icon_button, input, menu_choice, menu_words, quiet, row, small_button,
        symbol, toast_problem,
    },
    pieces::pill,
    sides::Sides,
    tip::Tip,
};
use gpui::{
    Anchor, AnyElement, App, AppContext, Context, Div, Entity, FontWeight, Pixels, SharedString,
    Stateful, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    button::Button,
    input::{InputEvent, InputState},
    menu::DropdownMenu,
};
use ows_api::{
    drive::PolicyCreationGet,
    office::{
        TemplateBuiltinGallery, TemplateBuiltinGalleryInput, TemplateBuiltinGalleryOutput,
        template_builtin_gallery::Category,
    },
};
use serde_json::{Value, json};

/// Which templates administrators took out of the gallery, and the groups they made.
pub type Groups = TemplateBuiltinGalleryOutput;

/// What tells the apps apart that begin files with templates.
#[derive(Clone, Copy, Debug)]
pub struct About {
    /// The kind of file it begins.
    pub kind: &'static str,
    /// How its texts begin: `sites` for `sites.startNew`, `sites.blank` and `sites.untitled`, and for what a template
    /// is called and what is said of it, `sites.template.folio` and `sites.subtitle.folio`.
    pub texts: &'static str,
    /// Under which name the client keeps that the templates are not shown.
    pub without: &'static str,
}

/// A template of the product.
pub struct Starter {
    pub id: &'static str,
    pub category: &'static str,
}

/// How the templates of an app stand on its page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tiles {
    /// The frame of a picture.
    pub frame: (f32, f32),
    /// How many stand beside each other.
    pub many: usize,
    /// All of them are in one line that goes sideways, until the gallery is opened. Otherwise it has as many as fit.
    pub sideways: bool,
    /// How wide the field is that searches in them.
    pub seek: f32,
    /// The space under the last of them.
    pub foot: f32,
}

/// An app that has a [`Start`] over its files.
pub trait Starts: Sized + 'static {
    fn start(&self) -> &Start;
    fn start_mut(&mut self) -> &mut Start;
    /// The templates of the product, in the order of the page.
    fn starters(&self) -> &'static [Starter];
    fn tiles(&self, width: f32) -> Tiles;
    /// The space at both sides of everything: more of it where the page is as wide as it gets.
    fn edge(&self) -> f32 {
        EDGE
    }
    /// The frame a template is looked at in.
    fn look(&self, window: &Window) -> (f32, f32);
    /// What stands for a template of which the workspace has no picture: `words` are the first ones of a published one.
    fn unseen(&self, words: &str, frame: (f32, f32), cx: &App) -> Div;
    /// Reads the files again: there is a new one.
    fn made(&mut self, cx: &mut Context<Self>);
}

pub struct Start {
    pub(super) about: About,
    /// The whole gallery is open, and not only what stands in the first line.
    pub(super) whole: bool,
    groups: Loaded<Groups>,
    /// What is looked for in the gallery, and the kind that is shown.
    seek: Entity<InputState>,
    pub(super) kind: Option<String>,
    pub(super) published: Published,
    /// No templates stand over the files.
    without: bool,
    /// How high they stand there, with the gallery when it is open. Nothing until they were drawn.
    high: Pixels,
    /// Why nobody may make a file here, where the organization forbids it.
    refusal: Option<SharedString>,
    /// A file is being made: a second click makes no second one.
    making: bool,
    _typed: Subscription,
}

impl Start {
    pub fn new<V: Starts>(about: About, window: &mut Window, cx: &mut Context<V>) -> Self {
        let hint = cx.text("ui.start.search");
        let seek = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let typed = cx.subscribe(&seek, |_, _, event, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });
        let mut this = Self {
            about,
            whole: false,
            groups: Loaded::Waiting,
            seek,
            kind: None,
            published: Published::default(),
            without: false,
            high: px(0.),
            refusal: None,
            making: false,
            _typed: typed,
        };
        this.recall(cx);
        this.read(cx);
        this
    }

    /// Reads what the organization says of templates and of new files. Nothing tells of a change, so that it is asked
    /// for whenever the person comes back.
    pub fn read<V: Starts>(&self, cx: &mut Context<V>) {
        let kind = self.about.kind;
        self.read_groups(cx);
        self.published.read(kind, cx);
        cx.call::<PolicyCreationGet>(Default::default(), move |view, answer, cx| {
            let Ok(policy) = answer else {
                return;
            };
            let off = || cx.text("ui.start.creationOff");
            view.start_mut().refusal = if policy.allow_file_creation {
                let mut disabled = policy.disabled_kinds;
                disabled.remove(kind).map(Into::into)
            } else {
                Some(policy.reason.map_or_else(off, Into::into))
            };
            cx.notify();
        });
    }
    fn read_groups<V: Starts>(&self, cx: &mut Context<V>) {
        let kind = self.about.kind;
        let input = TemplateBuiltinGalleryInput { kind: kind.into() };
        cx.read::<TemplateBuiltinGallery>(kind, input, |view, answer, cx| {
            view.start_mut().groups.take(answer);
            cx.notify();
        });
    }
    /// Whether the templates are shown is one choice of the person, which several apps may share.
    pub fn recall(&mut self, cx: &App) {
        let store = &Workspace::of(cx).store;
        self.without = store.choice(self.about.without).unwrap_or(false);
    }

    /// Why nobody may make a file here.
    pub fn refusal(&self) -> Option<SharedString> {
        self.refusal.clone()
    }
    /// Whether the templates are put away.
    pub fn is_away(&self) -> bool {
        self.without
    }
    /// Closes the gallery, for whoever comes back from somewhere else.
    pub fn fold(&mut self) {
        self.whole = false;
    }
    pub fn high(&self) -> Pixels {
        self.high
    }
    pub(super) fn drawn_so_high(&mut self, high: Pixels) -> bool {
        let changed = (self.high - high).abs() > px(0.5);
        if changed {
            self.high = high;
        }
        changed
    }
    fn text(&self, of: &str, cx: &App) -> SharedString {
        cx.text(&format!("{}.{of}", self.about.texts))
    }
    /// The name of a template, and what is said of it.
    fn said_of(&self, id: &str, cx: &App) -> (SharedString, SharedString) {
        let text = |of: &str| self.text(&format!("{of}.{id}"), cx);
        (text("template"), text("subtitle"))
    }

    /// Makes a file and opens its editor, which begins it with the template. The file remembers which one that was.
    fn make<V: Starts>(
        view: &mut V,
        template: Option<&'static str>,
        name: SharedString,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let kind = view.start().about.kind;
        let mut input = json!({ "kind": kind, "name": name.as_ref(), "parentId": null });
        if let Some(template) = template {
            input["templateId"] = template.into();
        }
        Self::begin(view, window, cx, move |api| {
            let file: Value = api.post("/workspace-api/files", &input)?;
            let id = file["id"].as_str().unwrap_or_default().to_owned();
            Ok((id, name.to_string()))
        });
    }
    /// Lets `make` make a file, and opens it by the id and the name it answers.
    pub(super) fn begin<V: Starts>(
        view: &mut V,
        window: &mut Window,
        cx: &mut Context<V>,
        make: impl FnOnce(ows_client::Api) -> crate::Answer<(String, String)> + Send + 'static,
    ) {
        let start = view.start_mut();
        if start.making {
            return;
        }
        start.making = true;
        let kind = start.about.kind;
        cx.work_in(window, make, move |view, answer, window, cx| {
            view.start_mut().making = false;
            match answer {
                Ok((id, name)) => {
                    Workspace::expect_file(&id, &name, kind, cx);
                    crate::open(Route::of(["file", &id]), window, cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            view.made(cx);
        });
    }
    pub fn make_blank<V: Starts>(view: &mut V, window: &mut Window, cx: &mut Context<V>) {
        let name = view.start().text("untitled", cx);
        Self::make(view, None, name, window, cx);
    }

    /// A blank file and the first templates, over the person's own files. In the gallery there are all that are looked
    /// for.
    pub(super) fn draw<V: Starts>(
        view: &V,
        width: f32,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Div {
        let (this, tiles, paint) = (view.start(), view.tiles(width), cx.paint());
        let (whole, own) = (this.whole, this.published.shown);
        let words = match whole {
            true => this.seek.read(cx).value().trim().to_lowercase(),
            false => String::new(),
        };
        let shown_kinds = this.shown_kinds(view.starters(), cx);
        let kind = this.chosen_kind(&shown_kinds);
        let most = if whole || tiles.sideways {
            usize::MAX
        } else {
            tiles.many
        };
        let cards = if own {
            let sought = (words.as_str(), kind.as_deref());
            Published::draw(view, sought, most, tiles.frame, window, cx)
        } else {
            let blank = kind.is_none() && words.is_empty();
            let mut cards: Vec<_> = blank
                .then(|| Self::draw_blank(view, tiles.frame, cx))
                .into_iter()
                .collect();
            let rest = this.offered(view.starters(), &words, kind.as_deref(), cx);
            let rest = rest.into_iter().take(most.saturating_sub(cards.len()));
            cards.extend(rest.map(|one| Self::draw_starter(view, one, tiles.frame, window, cx)));
            cards
        };
        let none = cards
            .is_empty()
            .then(|| quiet(cx.text("ui.start.noMatches"), cx).named("no-templates"));
        let note = this.refusal.clone().map(|reason| {
            div()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(6.))
                .border_1()
                .border_color(paint.outline_variant)
                .bg(paint.surface)
                .text_size(px(13.))
                .text_color(paint.on_surface_variant)
                .says(reason)
                .named("no-creation")
        });
        let cards = if tiles.sideways && !whole {
            div()
                .id("templates-line")
                .overflow_x_scroll()
                .restrict_scroll_to_axis()
                .child(row().in_order().items_start().gap(px(GAP)).children(cards))
                .into_any_element()
        } else {
            lines(tiles.many, cards).into_any_element()
        };
        let filters = whole.then(|| Self::draw_filters(view, shown_kinds, &kind, tiles.seek, cx));
        column()
            .relative()
            .flex_none()
            .w_full()
            .px(px(view.edge()))
            .pt(px(16.))
            .pb(px(tiles.foot))
            .gap(px(12.))
            .bg(paint.surface_tonal)
            .border_b_1()
            .border_color(paint.outline_variant)
            .child(Self::draw_head(view, cx))
            .children(note)
            .children(this.draw_state(own, cx))
            .children(filters.map(|filters| filters.pb(px(4.))))
            .children(none)
            .child(cards)
    }
    /// That the templates are still read, or could not be. A blank file is there either way.
    fn draw_state<V: Starts>(&self, own: bool, cx: &mut Context<V>) -> Option<AnyElement> {
        match self.groups {
            _ if own => None,
            Loaded::Ready(_) => None,
            Loaded::Waiting => {
                let bar = div().absolute().top_0().at_start().w_full();
                Some(bar.child(Bar::default()).into_any_element())
            }
            Loaded::Failed(_) => {
                let again = small_button("templates-again")
                    .worded(cx.text("ui.retry"))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.start_mut().groups = Loaded::Waiting;
                        view.start().read_groups(cx);
                        cx.notify();
                    }))
                    .named("templates-again");
                let said = quiet(cx.text("ui.start.failed"), cx);
                Some(
                    row()
                        .gap(px(10.))
                        .child(said)
                        .child(again)
                        .into_any_element(),
                )
            }
        }
    }

    fn shown_kinds(&self, starters: &[Starter], cx: &App) -> Vec<(String, SharedString)> {
        if self.published.shown {
            return self.published.kinds(cx);
        }
        let Some(groups) = self.groups.ready() else {
            return vec![];
        };
        kinds(
            groups,
            starters.iter().map(|one| (one.id, one.category)),
            cx,
        )
    }
    /// The kind that is chosen in the gallery. One that is gone shows them all again.
    fn chosen_kind(&self, kinds: &[(String, SharedString)]) -> Option<String> {
        let chosen = self.kind.clone().filter(|_| self.whole)?;
        let mut all = kinds.iter();
        all.any(|(one, _)| *one == chosen).then_some(chosen)
    }
    /// The templates that administrators left, of a kind and with these words where they are given. None as long as it
    /// is not known what they left.
    fn offered(
        &self,
        starters: &'static [Starter],
        words: &str,
        chosen: Option<&str>,
        cx: &App,
    ) -> Vec<&'static Starter> {
        let Some(groups) = self.groups.ready() else {
            return vec![];
        };
        let kinds = self.shown_kinds(starters, cx);
        let shown = |one: &&Starter| {
            let id = kind_of(groups, one.id, one.category);
            let kind = kinds.iter().find(|(own, _)| *own == id);
            let kind = kind.map(|(_, name)| name.clone()).unwrap_or_default();
            let says = self.said_of(one.id, cx);
            !is_hidden(groups, one.id)
                && chosen.is_none_or(|chosen| chosen == id)
                && [says.0, says.1, kind]
                    .iter()
                    .any(|text| text.to_lowercase().contains(words))
        };
        starters.iter().filter(shown).collect()
    }

    /// What is looked for in the gallery, and the kinds of templates.
    fn draw_filters<V: Starts>(
        view: &V,
        kinds: Vec<(String, SharedString)>,
        chosen: &Option<String>,
        wide: f32,
        cx: &mut Context<V>,
    ) -> Div {
        let this = view.start();
        let (line, label) = (cx.paint().outline_variant, cx.text("ui.start.search"));
        let seek = input(&this.seek, cx).border_color(line).aria_label(label);
        let scope = this
            .published
            .shown
            .then(|| Published::draw_scope(view, cx));
        let pills = pills(
            kinds,
            chosen,
            |view: &mut V, kind| view.start_mut().kind = kind,
            cx,
        );
        let seek = div().relative().flex_none().w(px(wide)).child(seek);
        row()
            .flex_wrap()
            .gap(px(8.))
            .child(seek.named("seek"))
            .children(scope)
            .children(pills)
    }

    /// A template as it is, before a file is made of it.
    fn look_at<V: Starts>(
        view: &V,
        one: &'static Starter,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let (name, about) = view.start().said_of(one.id, cx);
        let (frame, maker, drawn) = (view.look(window), cx.entity(), cx.entity());
        let shown = Shown {
            name: name.clone(),
            about,
            more: vec![],
            frame,
            refused: view.start().refusal.is_some(),
        };
        shown.show(
            move |window, cx| Self::pictured(&drawn, one, frame, window, cx),
            move |window, cx| {
                maker.update(cx, |view, cx| {
                    Self::make(view, Some(one.id), name.clone(), window, cx);
                });
            },
            window,
            cx,
        );
    }

    /// The picture of a template, what stands for it, or nothing as long as it is on its way.
    fn pictured<V: Starts>(
        view: &Entity<V>,
        one: &Starter,
        frame: (f32, f32),
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let kind = view.read(cx).start().about.kind;
        match cover(kind, one.id, window, cx) {
            Some(Some(picture)) => sheet(picture, frame),
            Some(None) => view.read(cx).unseen("", frame, cx),
            None => div(),
        }
    }

    /// Shows the gallery, or the other templates, from the beginning.
    pub(super) fn look_anew(&mut self, window: &mut Window, cx: &mut App) {
        self.seek
            .update(cx, |field, cx| field.set_value("", window, cx));
        (self.kind, self.published.scope) = (None, None);
    }

    /// What a card does when it is pressed, or why it does nothing.
    pub(super) fn offers<V: Starts>(
        &self,
        card: Stateful<Div>,
        cx: &mut Context<V>,
        act: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    ) -> Stateful<Div> {
        match self.refusal.clone() {
            None => card.on_click(cx.listener(move |view, _, window, cx| act(view, window, cx))),
            Some(reason) => card.opacity(0.45).cursor_not_allowed().tip(reason),
        }
    }

    fn draw_head<V: Starts>(view: &V, cx: &mut Context<V>) -> Div {
        let this = view.start();
        let icon = if this.whole {
            "unfold_less"
        } else {
            "unfold_more"
        };
        let left = |groups: &Groups| {
            let mut all = view.starters().iter();
            all.any(|one| !is_hidden(groups, one.id))
        };
        let some = !this.published.is_empty() || this.groups.ready().is_some_and(left);
        let line = cx.paint().outline_variant;
        let gallery = some.then(|| {
            small_button("gallery")
                .border_color(line)
                .worded(cx.text("ui.start.gallery"))
                .child(symbol(icon).size(px(16.)))
                .on_click(cx.listener(|view, _, window, cx| {
                    let start = view.start_mut();
                    start.whole = !start.whole;
                    start.look_anew(window, cx);
                    cx.notify();
                }))
                .named("gallery")
        });
        row()
            .h(px(28.))
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::BOLD)
                    .child(cut(this.text("startNew", cx))),
            )
            .children(Published::draw_tabs(view, cx))
            .children(gallery)
            .children(some.then(|| div().w(px(1.)).h(px(24.)).bg(line)))
            .child(Self::draw_menu(view, cx))
    }
    /// The way to take the templates off the page, and to get them back.
    pub fn draw_menu<V: Starts>(view: &V, cx: &mut Context<V>) -> Div {
        let (this, away) = (cx.entity(), view.start().without);
        let button = icon_button("templates", "more_vert", cx.text("ui.start.more"))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                let item = match away {
                    true => menu_choice("show-templates", cx.text("ui.start.show"), false),
                    false => menu_words("hide-templates", cx.text("ui.start.hide")),
                };
                let this = this.clone();
                menu.item(item.on_click(move |_, _, cx| {
                    this.update(cx, |view, cx| {
                        let start = view.start_mut();
                        (start.without, start.whole) = (!away, false);
                        let store = &Workspace::of(cx).store;
                        store.choose(start.about.without, &!away);
                        cx.notify();
                    });
                }))
            });
        div().relative().child(button).named("templates")
    }

    fn draw_blank<V: Starts>(view: &V, frame: (f32, f32), cx: &mut Context<V>) -> AnyElement {
        let this = view.start();
        let sheet = column()
            .size_full()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            // A sheet is white in every look, as on the page.
            .bg(gpui::white())
            .child(new_mark(56.));
        let says = (this.text("blank", cx), SharedString::default());
        let card = card("blank", sheet, says, frame, cx);
        this.offers(card, cx, Self::make_blank)
            .named("template blank")
            .into_any_element()
    }
    fn draw_starter<V: Starts>(
        view: &V,
        one: &'static Starter,
        frame: (f32, f32),
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let this = view.start();
        let (name, about) = this.said_of(one.id, cx);
        let look = this.whole.then(|| {
            let look = cx.listener(move |view, _, window, cx| Self::look_at(view, one, window, cx));
            over_card(one.id, eye(one.id, &name, cx).on_click(look))
        });
        let sheet = match cover(this.about.kind, one.id, window, cx) {
            Some(Some(picture)) => sheet(picture, frame),
            Some(None) => view.unseen("", frame, cx),
            None => div(),
        };
        let card = card(one.id, sheet, (name.clone(), about), frame, cx).children(look);
        this.offers(card, cx, move |view, window, cx| {
            Self::make(view, Some(one.id), name.clone(), window, cx);
        })
        .named(format!("template {}", one.id))
        .into_any_element()
    }
}

/// Before the name of a kind that no administrator made.
const USUAL: &str = "default:";
/// Whether administrators took a template out.
pub fn is_hidden(groups: &Groups, id: &str) -> bool {
    groups.hidden.iter().any(|one| one == id)
}
/// The kind of a template: the group administrators put it in, or its own.
pub fn kind_of(groups: &Groups, id: &str, category: &str) -> String {
    // The last group that names it has it, as on the page.
    let mut all = groups.categories.iter().rev();
    let group = all.find(|group| group.starter_ids.iter().any(|one| one == id));
    match group {
        Some(group) => group.id.clone(),
        None => format!("{USUAL}{category}"),
    }
}
/// The kinds of the templates that are left, each an id and a category, in the order of the page: where administrators
/// put theirs, and the usual ones as they come.
pub fn kinds<'a>(
    groups: &Groups,
    templates: impl Iterator<Item = (&'a str, &'a str)>,
    cx: &App,
) -> Vec<(String, SharedString)> {
    let mut usual: Vec<&str> = vec![];
    let mut kinds: Vec<(i64, String, SharedString)> = vec![];
    for (template, category) in templates {
        let at = usual.iter().position(|one| *one == category);
        let at = at.unwrap_or_else(|| {
            usual.push(category);
            usual.len() - 1
        });
        let id = kind_of(groups, template, category);
        if is_hidden(groups, template) || kinds.iter().any(|(_, own, _)| *own == id) {
            continue;
        }
        let group = groups.categories.iter().find(|one| one.id == id);
        let (place, name) = match group {
            Some(group) => (group.position.unwrap_or(100), named(group, cx)),
            None => (1000 + at as i64 * 10, usually(category, cx)),
        };
        kinds.push((place, id, name));
    }
    kinds.sort_by_key(|(place, ..)| *place);
    kinds.into_iter().map(|(_, id, name)| (id, name)).collect()
}
fn usually(category: &str, cx: &App) -> SharedString {
    cx.text(&format!("ui.start.category.{category}"))
}
/// What a group is called: a kind of the product in the reader's language, with whose it is.
fn named(group: &Category, cx: &App) -> SharedString {
    let name = match &group.default_category {
        Some(usual) if *usual == group.name => usually(usual, cx),
        _ => group.name.clone().into(),
    };
    let whose = whose(group.department_name.as_deref(), &group.scope, cx);
    format!("{name} \u{b7} {whose}").into()
}
/// Whom templates are for: a department by its name.
pub(super) fn whose(department: Option<&str>, scope: &str, cx: &App) -> SharedString {
    if let Some(department) = department {
        return department.to_owned().into();
    }
    let scope = match scope {
        "deployment" | "department" => scope,
        _ => "organization",
    };
    cx.text(&format!("ui.start.scope.{scope}"))
}

/// The kinds as a row of choices, of which the first is all of them.
pub fn pills<V: 'static>(
    kinds: Vec<(String, SharedString)>,
    chosen: &Option<String>,
    choose: fn(&mut V, Option<String>),
    cx: &mut Context<V>,
) -> Vec<Button> {
    let all = (None, cx.text("ui.start.allTypes"));
    let kinds = kinds.into_iter().map(|(id, name)| (Some(id), name));
    let pills = std::iter::once(all).chain(kinds).map(|(id, name)| {
        let key = id.as_deref().unwrap_or("all");
        let key = format!("kind {}", key.trim_start_matches(USUAL));
        pill(SharedString::from(key.clone()), *chosen == id, cx)
            .label(name)
            .on_click(cx.listener(move |view, _, _, cx| {
                choose(view, id.clone());
                cx.notify();
            }))
            .named(key)
    });
    pills.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(id: &str, position: Option<i64>, starters: &[&str]) -> Category {
        Category {
            id: id.into(),
            name: id.into(),
            position,
            starter_ids: starters.iter().map(|one| (*one).to_owned()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn the_last_group_that_names_a_template_has_it() {
        let groups = Groups {
            categories: vec![
                group("first", None, &["target", "year"]),
                group("second", Some(5), &["year"]),
            ],
            hidden: vec!["ads".into()],
        };
        assert_eq!(kind_of(&groups, "target", "sales"), "first");
        assert_eq!(kind_of(&groups, "year", "finance"), "second");
        assert_eq!(kind_of(&groups, "wallet", "finance"), "default:finance");
        assert!(is_hidden(&groups, "ads") && !is_hidden(&groups, "year"));
    }
}

//! Choosing departments: a field that names those that are chosen, and a dialog with the organization as a tree, after
//! the page's `platform/client-core/src/people/DepartmentPicker.tsx`.

use crate::model::Department;
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, Role, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, Selectable,
    input::{InputEvent, InputState},
    scroll::ScrollableElement,
};
use ows_ui::{
    Named, Paints, Sides, Words,
    checkbox::Checkbox,
    cut::cut,
    parts::{
        Ask, Worded, button, column, icon_button, input, quiet, row, small_button, symbol, tonal,
    },
    people::person,
    radio::Radio,
    written::seeks,
};
use std::{
    collections::{BTreeSet, HashSet},
    rc::Rc,
};

/// How many lines are drawn at first, and with each "Show more".
const LINES: usize = 50;

/// What a field for departments asks for.
#[derive(Clone, Default)]
pub struct Asks {
    /// What the tour finds it by.
    pub name: SharedString,
    pub label: SharedString,
    /// What it says while none is chosen.
    pub empty: Option<SharedString>,
    pub several: bool,
    pub required: bool,
    /// How many heads, none of them twice, the chosen ones must have.
    pub least_heads: usize,
    pub off: bool,
}
type Took = Rc<dyn Fn(Vec<String>, &mut Window, &mut App)>;

fn title(id: &str, all: &[Department], cx: &App) -> SharedString {
    all.iter().find(|one| one.id == id).map_or_else(
        || cx.text("approvals.departments.unavailable"),
        |one| one.path().to_owned().into(),
    )
}

/// The field: what is chosen, and a press opens the dialog.
pub fn draw(
    asks: Asks,
    all: &[Department],
    ids: &[String],
    took: impl Fn(Vec<String>, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let words = if ids.is_empty() {
        let none = asks.empty.clone();
        none.unwrap_or_else(|| cx.text("approvals.departments.select"))
    } else {
        let names: Vec<_> = ids.iter().map(|id| title(id, all, cx)).collect();
        names
            .join(&cx.text("approvals.departments.separator"))
            .into()
    };
    let (name, off) = (asks.name.clone(), asks.off);
    let said = format!("{}: {words}", asks.label);
    let (all, ids, took): (Vec<_>, Vec<_>, Took) = (all.to_vec(), ids.to_vec(), Rc::new(took));
    let field = button(name.clone())
        .w_full()
        .font_weight(gpui::FontWeight::NORMAL)
        .px(px(12.))
        .accessibility_label(said)
        .disabled(off)
        .child(
            row()
                .w_full()
                .gap(px(8.))
                .child(
                    symbol("corporate_fare")
                        .size(px(18.))
                        .flex_none()
                        .text_color(paint.primary),
                )
                .child(div().flex_1().min_w_0().child(cut(words)))
                .child(
                    symbol("chevron_right")
                        .size(px(18.))
                        .flex_none()
                        .text_color(paint.primary),
                ),
        )
        .on_click(move |_, window, cx| {
            open(asks.clone(), all.clone(), &ids, took.clone(), window, cx);
        });
    div().relative().w_full().min_w_0().child(field).named(name)
}

/// The same for one department out of a list that may hold more than departments, as "None" does. It is as wide as what
/// it says.
pub fn field(
    name: &'static str,
    label: SharedString,
    value: Option<String>,
    all: Vec<(String, SharedString)>,
    took: impl Fn(Option<String>, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let all: Vec<_> = all
        .into_iter()
        .map(|(id, name)| Department {
            id,
            name: name.into(),
            ..Default::default()
        })
        .collect();
    let asks = Asks {
        name: name.into(),
        label,
        empty: Some(cx.text("approvals.filter.all")),
        ..Default::default()
    };
    let took = move |ids: Vec<String>, window: &mut Window, cx: &mut App| {
        took(ids.into_iter().next(), window, cx)
    };
    draw(asks, &all, value.as_slice(), took, cx)
        .w_auto()
        .flex_none()
        .max_w(px(280.))
}

fn open(
    asks: Asks,
    all: Vec<Department>,
    ids: &[String],
    took: Took,
    window: &mut Window,
    cx: &mut App,
) {
    let title = asks.label.clone();
    let picker = cx.new(|cx| Picker::new(asks, all, ids.to_vec(), window, cx));
    let search = picker.read(cx).search.clone();
    search.update(cx, |search, cx| search.focus(window, cx));
    let (drawn, asked) = (picker.clone(), picker.clone());
    Ask::new(title, cx.text("ui.done"))
        .width(608.)
        .ready(move |cx| asked.read(cx).problem().is_none())
        .open(
            move |_, _| drawn.clone().into_any_element(),
            move |window, cx| {
                let chosen = picker.read(cx).chosen.clone();
                took(chosen, window, cx);
                true
            },
            window,
            cx,
        );
}

struct Picker {
    asks: Asks,
    all: Vec<Department>,
    chosen: Vec<String>,
    search: Entity<InputState>,
    /// The department whose neighbors are shown instead of the tree.
    beside: Option<String>,
    open: HashSet<String>,
    lines: usize,
    _heard: Subscription,
}

/// What is wrong with a choice.
#[derive(Debug, PartialEq)]
enum Problem {
    Nothing,
    Gone,
    TooFew,
}

impl Picker {
    fn new(
        asks: Asks,
        all: Vec<Department>,
        chosen: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = cx.text("approvals.departments.search");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.lines = LINES;
                cx.notify();
            }
        });
        let open = opened(&all, &chosen);
        Self {
            asks,
            all,
            chosen,
            search,
            beside: None,
            open,
            lines: LINES,
            _heard: heard,
        }
    }
    fn known(&self, id: &str) -> Option<&Department> {
        self.all.iter().find(|one| one.id == id)
    }
    /// How many people lead the chosen ones, each counted once.
    fn heads(&self) -> usize {
        let heads = self.chosen.iter().filter_map(|id| self.known(id));
        let heads = heads.flat_map(|one| one.heads.iter().map(|head| &head.member_id));
        heads.collect::<BTreeSet<_>>().len()
    }
    fn problem(&self) -> Option<Problem> {
        let least = self.asks.least_heads;
        let gone = self.chosen.iter().any(|id| {
            self.known(id)
                .is_none_or(|one| least > 0 && one.heads.is_empty())
        });
        let few = least > 0
            && (self.asks.several || !self.chosen.is_empty())
            && (self.chosen.len() < least || self.heads() < least);
        if gone {
            Some(Problem::Gone)
        } else if few {
            Some(Problem::TooFew)
        } else {
            (self.asks.required && self.chosen.is_empty()).then_some(Problem::Nothing)
        }
    }
    fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(at) = self.chosen.iter().position(|one| one == id) {
            self.chosen.remove(at);
        } else if self.asks.several {
            self.chosen.push(id.to_owned());
        } else {
            self.chosen = vec![id.to_owned()];
        }
        cx.notify();
    }
    fn show(&mut self, beside: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.beside = beside;
        self.lines = LINES;
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        cx.notify();
    }

    /// The departments that are drawn, each with how deep it stands, and whether they are a tree.
    fn visible(&self, cx: &App) -> (Vec<(&Department, usize)>, bool) {
        let term = self.search.read(cx).value().trim().to_lowercase();
        if term.is_empty() && self.beside.is_none() {
            let mut lines = vec![];
            walk(&self.all, None, 0, &self.open, &mut lines);
            return (lines, true);
        }
        let of = |one: &Department| one.parent_id.clone().unwrap_or_default();
        let peer = self.beside.as_ref().and_then(|id| self.known(id)).map(of);
        let fits = |one: &&Department| {
            let near = peer.as_ref().is_none_or(|peer| of(one) == *peer);
            let heads = one.heads.iter().filter_map(|head| head.name.as_deref());
            let words = [
                &one.name,
                one.path(),
                one.code.as_deref().unwrap_or_default(),
            ];
            near && words
                .into_iter()
                .chain(heads)
                .any(|word| word.to_lowercase().contains(&term))
        };
        (
            self.all.iter().filter(fits).map(|one| (one, 0)).collect(),
            false,
        )
    }

    fn draw_line(
        &self,
        one: &Department,
        depth: usize,
        tree: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let on = self.chosen.contains(&one.id);
        let least = self.asks.least_heads;
        let off = least > 0 && one.heads.is_empty() && !on;
        let below = tree && has_children(&self.all, &one.id);
        let shown = self.open.contains(&one.id);
        let fold = below.then(|| {
            let (icon, word) = if shown {
                ("keyboard_arrow_down", "approvals.departments.fold")
            } else {
                ("chevron_right", "approvals.departments.expand")
            };
            let id = one.id.clone();
            icon_button(
                SharedString::from(format!("fold {id}")),
                icon,
                cx.text_with(word, &[("name", one.name.as_str().into())]),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&id) {
                    this.open.insert(id.clone());
                }
                cx.notify();
            }))
        });
        let place = (tree && !below).then(|| div().flex_none().size(px(28.)));
        let name = SharedString::from(format!("choose {}", one.path()));
        let mark = if self.asks.several {
            Checkbox::new(name.clone())
                .checked(on)
                .disabled(off)
                .into_any_element()
        } else {
            Radio::new(name.clone())
                .checked(on)
                .disabled(off)
                .into_any_element()
        };
        let more = [one.code.as_deref(), Some(one.path())];
        let more: Vec<_> = more
            .into_iter()
            .flatten()
            .filter(|word| !tree && !word.is_empty() && *word != one.name)
            .map(|word| quiet(word.to_owned(), cx))
            .collect();
        let heads = (least > 0).then(|| {
            let faces: Vec<_> = one
                .heads
                .iter()
                .map(|head| {
                    let name = head.name.clone().unwrap_or_default();
                    row()
                        .gap(px(6.))
                        .child(person(
                            &head.member_id,
                            &name,
                            head.picture.clone(),
                            20.,
                            cx,
                        ))
                        .says(name)
                })
                .collect();
            let none = faces
                .is_empty()
                .then(|| quiet(cx.text("approvals.departments.noHead"), cx));
            row()
                .flex_none()
                .max_w(gpui::relative(0.42))
                .flex_wrap()
                .justify_to_end()
                .gap(px(6.))
                .text_size(px(13.))
                .children(faces)
                .children(none)
        });
        let id = one.id.clone();
        row()
            .relative()
            .flex_none()
            .min_h(px(40.))
            .gap(px(4.))
            .ps(px(4. + depth.min(5) as f32 * 14.))
            .pe(px(8.))
            .rounded(px(8.))
            .when(on, |line| {
                line.bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
            })
            .when(!on, |line| line.hover(|line| line.bg(paint.state_hover)))
            .children(fold)
            .children(place)
            .child(
                row()
                    .id(SharedString::from(format!("choose {}", one.id)))
                    .flex_1()
                    .min_w_0()
                    .min_h(px(36.))
                    .gap(px(10.))
                    .px(px(6.))
                    .when(off, |line| line.text_color(paint.on_surface_variant))
                    .when(!off, |line| {
                        line.cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle(&id, cx)))
                    })
                    // The line hears the press for its mark, which would hear it as well.
                    .child(div().flex_none().child(mark))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .child(cut(one.name.clone()))
                            .children(more),
                    ),
            )
            .children(heads)
            .named(name)
            .into_any_element()
    }
}

/// Those whose lines are open at first: whatever a chosen one stands under, and the only one at the top.
fn opened(all: &[Department], chosen: &[String]) -> HashSet<String> {
    let mut open = HashSet::new();
    let parent = |id: &str| {
        let one = all.iter().find(|one| one.id == id)?;
        one.parent_id.clone().filter(|id| !id.is_empty())
    };
    for id in chosen {
        let mut above = parent(id);
        while let Some(id) = above.filter(|id| open.insert(id.clone())) {
            above = parent(&id);
        }
    }
    let mut tops = all.iter().filter(|one| is_top(all, one));
    if let (Some(only), None) = (tops.next(), tops.next()) {
        open.insert(only.id.clone());
    }
    open
}
/// One stands at the top when it has nothing over it, or nothing that this person may see.
fn is_top(all: &[Department], one: &Department) -> bool {
    let parent = one.parent_id.as_deref().unwrap_or_default();
    parent.is_empty() || !all.iter().any(|other| other.id == parent)
}
fn has_children(all: &[Department], id: &str) -> bool {
    all.iter().any(|one| one.parent_id.as_deref() == Some(id))
}
fn walk<'a>(
    all: &'a [Department],
    under: Option<&str>,
    depth: usize,
    open: &HashSet<String>,
    lines: &mut Vec<(&'a Department, usize)>,
) {
    let here = all.iter().filter(|one| match under {
        Some(id) => one.parent_id.as_deref() == Some(id),
        None => is_top(all, one),
    });
    for one in here {
        lines.push((one, depth));
        if open.contains(&one.id) {
            walk(all, Some(&one.id), depth + 1, open, lines);
        }
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let count = ("count", self.chosen.len().into());
        let state = if self.asks.least_heads > 0 {
            let heads = ("heads", self.heads().into());
            cx.text_with("approvals.departments.heads", &[count, heads])
        } else {
            cx.text_with("approvals.departments.selected", &[count])
        };
        let tags: Vec<_> = self
            .chosen
            .iter()
            .enumerate()
            .map(|(at, id)| {
                let (name, id) = (title(id, &self.all, cx), id.clone());
                let off = cx.text_with(
                    "approvals.departments.remove",
                    &[("name", name.as_ref().into())],
                );
                row()
                    .id(("chosen", at))
                    .role(Role::Button)
                    .aria_label(off)
                    .min_h(px(28.))
                    .max_w_full()
                    .gap(px(6.))
                    .px(px(10.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
                    .child(div().min_w_0().child(cut(name)))
                    .child(symbol("close").size(px(16.)).flex_none())
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(&id, cx)))
            })
            .collect();
        let peer = self.beside.as_ref().or(self.chosen.first());
        let peer = peer.and_then(|id| self.known(id)).cloned();
        let way = |id: &'static str, words: SharedString, on: bool, cx: &App| {
            let button = small_button(id).worded(words).selected(on);
            if on { tonal(button, cx) } else { button }
        };
        let tree = way(
            "departments-tree",
            cx.text("approvals.departments.tree"),
            self.beside.is_none(),
            cx,
        )
        .on_click(cx.listener(|this, _, window, cx| this.show(None, window, cx)));
        let near =
            peer.map(|peer| {
                let words = cx.text_with(
                    "approvals.departments.siblings",
                    &[("name", peer.name.as_str().into())],
                );
                let on = self.beside.is_some();
                way("departments-beside", words, on, cx).on_click(cx.listener(
                    move |this, _, window, cx| this.show(Some(peer.id.clone()), window, cx),
                ))
            });
        let (lines, is_tree) = self.visible(cx);
        let rest = lines.len() > self.lines;
        let lines: Vec<_> = lines
            .into_iter()
            .take(self.lines)
            .map(|(one, depth)| (one.clone(), depth))
            .collect();
        let none = lines.is_empty().then(|| {
            div()
                .py(px(16.))
                .text_color(paint.on_surface_variant)
                .says(cx.text("approvals.departments.none"))
        });
        let lines: Vec<_> = lines
            .iter()
            .map(|(one, depth)| self.draw_line(one, *depth, is_tree, cx))
            .collect();
        let more = rest.then(|| {
            row().child(
                small_button("more-departments")
                    .worded(cx.text("approvals.departments.more"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.lines += LINES;
                        cx.notify();
                    })),
            )
        });
        let wrong = match self.problem() {
            Some(Problem::Gone) => Some(cx.text("approvals.departments.gone")),
            Some(Problem::TooFew) => {
                let least = ("count", self.asks.least_heads.into());
                Some(cx.text_with("approvals.departments.minimum", &[least]))
            }
            _ => None,
        };
        let sign = symbol("search")
            .size(px(18.))
            .text_color(paint.on_surface_variant);
        column()
            .gap(px(10.))
            .child(
                div()
                    .relative()
                    .child(input(seeks(&self.search, cx), cx).prefix(sign))
                    .named("search-departments"),
            )
            .child(quiet(state, cx).text_size(px(13.)))
            .children((!tags.is_empty()).then(|| row().flex_wrap().gap(px(6.)).children(tags)))
            .child(row().flex_wrap().gap(px(6.)).child(tree).children(near))
            .child(
                div().h(px(300.)).child(
                    column()
                        .size_full()
                        .overflow_y_scrollbar()
                        .gap(px(4.))
                        .children(lines)
                        .children(none)
                        .children(more),
                ),
            )
            .children(wrong.map(|words| div().text_color(paint.error).says(words)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Head;

    fn all() -> Vec<Department> {
        let one = |id: &str, parent: &str, head: &str| Department {
            id: id.into(),
            name: id.to_uppercase(),
            parent_id: Some(parent.to_owned()).filter(|id| !id.is_empty()),
            heads: (!head.is_empty())
                .then(|| Head {
                    member_id: head.into(),
                    ..Default::default()
                })
                .into_iter()
                .collect(),
            ..Default::default()
        };
        vec![
            one("a", "", "ada"),
            one("b", "a", "ada"),
            one("c", "b", ""),
            one("d", "gone", "bo"),
        ]
    }

    #[test]
    fn what_a_chosen_one_stands_under_is_open() {
        let all = all();
        let open = opened(&all, &["c".into()]);
        assert!(open.contains("a") && open.contains("b") && !open.contains("c"));
        let mut lines = vec![];
        walk(&all, None, 0, &open, &mut lines);
        let lines: Vec<_> = lines
            .iter()
            .map(|(one, depth)| (one.id.as_str(), *depth))
            .collect();
        // The last one stands under a department this person does not see.
        assert_eq!(lines, [("a", 0), ("b", 1), ("c", 2), ("d", 0)]);
    }
}

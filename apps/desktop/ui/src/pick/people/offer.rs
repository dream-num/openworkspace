//! Who is offered under a field for people: the lines of its list, by their kind, and what each says.

use super::{Found, People, Someone, group_name, stands};
use crate::{
    checkbox::Checkbox,
    look::Paints,
    parts::{Named, column, lifted, row, waiting},
    sides::Sides,
    who,
    workspace::Words,
};
use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Role,
    SharedString, Styled, Window, deferred, div, prelude::*, px,
};

/// The list is there only while the field has the focus: whatever dialog is open is its own, and it stands over that
/// one.
const OVER_DIALOGS: usize = usize::MAX / 4;
/// How high the list grows, and how much room it needs under the field before it goes over it.
const HIGH: f32 = 392.;
const LEAST: f32 = 200.;
/// How wide it is at least and at most.
const WIDE: (f32, f32) = (280., 533.);
const KINDS: [(&str, &str); 4] = [
    ("person", "ui.people.people"),
    ("group", "ui.people.groups"),
    ("label", "ui.people.labels"),
    ("agent", "ui.people.agents"),
];

/// Somebody who was found, and what the list says of them.
#[derive(Clone)]
pub struct Offer {
    pub one: Someone,
    under: SharedString,
    /// The department, and whether it is offered without those below it, where one may choose.
    direct: Option<(String, bool)>,
}
impl Offer {
    pub fn of(found: Found, cx: &App) -> Self {
        let under = under(&found, cx);
        let mut one = Someone::from(found);
        one.name = group_name(&one.id, &one.name, cx);
        Self {
            one,
            under: under.into(),
            direct: None,
        }
    }
    /// The same for somebody the address book was not asked for.
    pub fn said(one: Someone, under: SharedString) -> Self {
        Self {
            one,
            under,
            direct: None,
        }
    }
    /// The department it is, and whether without those below it.
    fn department(&self) -> Option<(&str, bool)> {
        let id = self.one.id.strip_prefix("dept-group:")?;
        let (id, depth) = id.split_once(':')?;
        match depth {
            "direct" => Some((id, true)),
            "subtree" => Some((id, false)),
            _ => None,
        }
    }
}
fn under(found: &Found, cx: &App) -> String {
    let count = |id: &str| {
        let count = found.member_count.unwrap_or_default();
        Some(cx.text_with(id, &[("count", count.into())]).to_string())
    };
    let parts = match found.kind.as_str() {
        "agent" => {
            let of = found.of_name.as_ref().filter(|name| !name.is_empty());
            let of = of.map(|name| cx.text_with("ui.who.agent.of", &[("name", name.into())]));
            let of = of.unwrap_or_else(|| cx.text("ui.who.agent.organization"));
            vec![Some(of.to_string())]
        }
        "group" => vec![found.email.clone(), count("ui.who.members")],
        "label" => vec![count("ui.who.contacts")],
        _ => vec![
            found.email.clone(),
            found.company.clone().or(found.department_path.clone()),
            found.title.clone(),
            (found.guest == Some(true)).then(|| cx.text("ui.who.guest").to_string()),
        ],
    };
    let parts = parts.into_iter().flatten();
    let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
    parts.join(" \u{b7} ")
}

/// A department is two groups, with those below it and without. Where both may be chosen it is offered once, with those
/// below it unless `direct` has it.
pub fn departments(all: &[Offer], direct: &[String]) -> Vec<Offer> {
    let has = |id: &str, alone: bool| {
        all.iter()
            .find(|offer| offer.department() == Some((id, alone)))
    };
    let mut offers = vec![];
    for offer in all {
        let Some((id, alone)) = offer.department() else {
            offers.push(offer.clone());
            continue;
        };
        let (Some(only), Some(whole)) = (has(id, true), has(id, false)) else {
            offers.push(offer.clone());
            continue;
        };
        if alone {
            // It stands where the other does.
            continue;
        }
        let chosen = direct.iter().any(|one| one == id);
        let mut shown = Offer::clone(if chosen { only } else { whole });
        shown.direct = Some((id.to_owned(), chosen));
        offers.push(shown);
    }
    offers
}
/// In the order in which the list shows them.
pub fn sorted(mut offers: Vec<Offer>) -> Vec<Offer> {
    offers.sort_by_key(|offer| place_of(&offer.one.kind));
    offers
}
fn place_of(kind: &str) -> usize {
    let at = KINDS.iter().position(|(known, _)| *known == kind);
    at.unwrap_or(KINDS.len())
}
/// The line of the list that shows this one: each kind has a line over it.
pub fn line_of(offers: &[Offer], at: usize) -> usize {
    let mut kinds: Vec<_> = offers[..=at].iter().map(|offer| &offer.one.kind).collect();
    kinds.dedup();
    at + kinds.len()
}

impl People {
    pub(super) fn draw_list(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let field = self.place.get();
        let room = |room: gpui::Pixels| (room - px(12.)).min(px(HIGH));
        let under = room(window.viewport_size().height - field.bottom());
        let over = room(field.top());
        let below = under >= px(LEAST) || under >= over;
        let mut lines = vec![];
        let mut kind = None;
        for (at, offer) in self.found.iter().enumerate() {
            if kind != Some(&offer.one.kind) {
                kind = Some(&offer.one.kind);
                let named = KINDS.get(place_of(&offer.one.kind));
                let named = named.map(|(_, name)| cx.text(name));
                lines.push(
                    div()
                        .pt(px(8.))
                        .pb(px(4.))
                        .ps(px(16.))
                        .pe(px(12.))
                        .text_color(paint.on_surface_variant)
                        .font_weight(crate::MEDIUM)
                        .children(named)
                        .into_any_element(),
                );
            }
            lines.push(self.draw_offer(at, offer, cx));
        }
        let end = if !self.found.is_empty() {
            let end = if self.more {
                "ui.people.typeMore"
            } else {
                "ui.people.noMore"
            };
            (!self.waits()).then_some(end)
        } else if self.waits() {
            let runs = div().h(px(3.)).child(waiting(cx));
            lines.push(div().px(px(16.)).py(px(16.)).child(runs).into_any_element());
            None
        } else if self.failed {
            Some("ui.people.failed")
        } else {
            Some("ui.people.none")
        };
        let end = end.map(|end| {
            div()
                .px(px(16.))
                .py(px(8.))
                .text_color(paint.on_surface_muted)
                .says(cx.text(end))
        });
        let list = column()
            .id("found")
            .role(Role::ListBox)
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .max_h(if below { under } else { over })
            .py(px(8.))
            .children(lines)
            .children(end);
        let list = div()
            .absolute()
            .at_start()
            .w_full()
            .min_w(px(WIDE.0))
            .max_w(px(WIDE.1))
            .map(|list| match below {
                true => list.top_full().mt(px(4.)),
                false => list.bottom_full().mb(px(4.)),
            })
            .occlude()
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.raised())
            .shadow(lifted())
            .text_size(px(14.))
            .line_height(px(20.))
            .overflow_hidden()
            .child(list)
            .child(stands(self.list.clone(), cx));
        deferred(list)
            .with_priority(OVER_DIALOGS)
            .into_any_element()
    }

    fn draw_offer(&self, at: usize, offer: &Offer, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let one = &offer.one;
        // The card stands beside the list, and a press on the face chooses like one on the line.
        let card = one.card().filter(|_| one.kind == "person");
        let face = div()
            .relative()
            .flex_none()
            .child(one.face(32., cx))
            .children(card.map(|card| who::rests_beside(card, self.list.clone())));
        let among_others = self
            .sources
            .iter()
            .any(|source| matches!(source.as_str(), "contact" | "other" | "external" | "label"));
        let source = among_others.then_some(one.source.as_str());
        let name = row()
            .gap(px(6.))
            .min_w_0()
            .child(div().min_w_0().child(crate::cut::cut(one.name.clone())))
            .children(source.and_then(|source| who::source(source, cx)));
        let with_below = offer.direct.clone().map(|(id, direct)| {
            Checkbox::new(("below", at))
                .label(cx.text("ui.people.includeBelow"))
                .checked(!direct)
                .on_click(cx.listener(move |this, _, _, cx| {
                    match this.direct.iter().position(|one| *one == id) {
                        Some(at) => drop(this.direct.remove(at)),
                        None => this.direct.push(id.clone()),
                    }
                    this.offer();
                    cx.notify();
                }))
        });
        let with_below = with_below.map(|check| {
            // A press on it chooses nobody, and leaves the keyboard in the field.
            div()
                .flex_none()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .child(check)
        });
        let under = (!offer.under.is_empty()).then(|| {
            div()
                .min_w_0()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(paint.on_surface_variant)
                .child(crate::cut::cut(offer.under.clone()))
        });
        let chosen = one.clone();
        row()
            .id(("found", at))
            .role(Role::ListBoxOption)
            .aria_label(one.name.clone())
            .aria_selected(at == self.at)
            .relative()
            .flex_none()
            .h(px(44.))
            .ps(px(16.))
            .pe(px(12.))
            .gap(px(12.))
            .cursor_pointer()
            .hover(|line| line.bg(paint.state_hover))
            .when(at == self.at, |line| line.bg(paint.state_active))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.at != at {
                    this.at = at;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.choose(chosen.clone(), window, cx);
                }),
            )
            .child(face)
            .child(
                column().flex_1().min_w_0().child(name).child(
                    row()
                        .gap(px(8.))
                        .min_w_0()
                        .children(with_below)
                        .children(under),
                ),
            )
            .named(format!("found {}", one.name))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(kind: &str, id: &str) -> Offer {
        let one = Someone {
            kind: kind.into(),
            id: id.into(),
            name: id.into(),
            ..Someone::default()
        };
        Offer {
            one,
            under: SharedString::default(),
            direct: None,
        }
    }

    #[test]
    fn each_kind_has_a_line_over_it() {
        let offers = sorted(vec![
            offer("agent", "comet"),
            offer("person", "ada"),
            offer("group", "crew"),
            offer("person", "grace"),
        ]);
        let ids: Vec<_> = offers.iter().map(|offer| offer.one.id.as_str()).collect();
        assert_eq!(ids, ["ada", "grace", "crew", "comet"]);
        let lines: Vec<_> = (0..4).map(|at| line_of(&offers, at)).collect();
        assert_eq!(lines, [1, 2, 4, 6]);
    }
}

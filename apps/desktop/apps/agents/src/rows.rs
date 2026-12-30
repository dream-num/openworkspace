//! The lines in which something that was learned stands: its mark, what it is, and what unfolds under it. The page's
//! are `modules/models/client/LearningRows.tsx`.

use gpui::{
    AnyElement, App, Div, IntoElement, Role, SharedString, Stateful, Window, div, prelude::*, px,
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides,
    cut::cut,
    open_link,
    parts::{Parts, Pressed, chip, column, row, symbol},
};

/// What was learned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Knowledge,
    Memory,
    Skill,
    Flow,
    Weekly,
    Approval,
}
impl Kind {
    /// The kind of an asset, as the workspace names it.
    pub fn of(asset: &str) -> Option<Self> {
        Some(match asset {
            "knowledge" => Self::Knowledge,
            "memory" => Self::Memory,
            "skill" => Self::Skill,
            "flow" => Self::Flow,
            _ => return None,
        })
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Knowledge => "menu_book",
            Self::Memory => "bookmark",
            Self::Skill => "bolt",
            Self::Flow => "flowchart",
            Self::Weekly => "schedule",
            Self::Approval => "fact_check",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Knowledge => "agents.assets.knowledge",
            Self::Memory => "agents.assets.memory",
            Self::Skill => "agents.assets.skill",
            Self::Flow => "agents.assets.flow",
            Self::Weekly => "agents.assets.recurring",
            Self::Approval => "agents.assets.approval",
        }
    }
}

fn mark(kind: Kind, cx: &App) -> Div {
    let paint = cx.paint();
    let (ground, ink) = match kind {
        Kind::Knowledge => (paint.primary_container, paint.on_primary_container),
        Kind::Flow | Kind::Weekly => (paint.tertiary_container, paint.on_tertiary_container),
        Kind::Approval | Kind::Memory => (paint.success_container, paint.on_success_container),
        Kind::Skill => (paint.warning_container, paint.on_warning_container),
    };
    row()
        .justify_center()
        .flex_none()
        .size(px(36.))
        .rounded_full()
        .bg(ground)
        .text_color(ink)
        .child(symbol(kind.icon()).size(px(20.)))
}

/// The quieter words of a line and of what unfolds under it.
pub fn caption(words: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(cx.paint().on_surface_variant)
        .says(words.into())
}
/// How something stands, at the right of its line.
pub fn badge(words: impl Into<SharedString>, good: Option<bool>, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let (ground, ink) = match good {
        Some(true) => (paint.success_container, paint.on_success_container),
        Some(false) => (paint.warning_container, paint.on_warning_container),
        None => (paint.surface_container_high, paint.on_surface_variant),
    };
    chip(words, ground, ink).rounded_full().into_any_element()
}

/// One line. `back` is what stands at its right, such as a state or what can be done with it.
pub struct Line {
    pub kind: Kind,
    pub title: SharedString,
    pub under: AnyElement,
    pub back: Parts,
    /// Whether what is at the right takes a row of its own where there is little room.
    pub apart: bool,
}
impl Line {
    pub fn new(kind: Kind, title: impl Into<SharedString>, under: impl IntoElement) -> Self {
        Self {
            kind,
            title: title.into(),
            under: under.into_any_element(),
            back: vec![],
            apart: false,
        }
    }
    pub fn back(mut self, back: Parts) -> Self {
        self.back = back;
        self
    }
    pub fn apart(mut self) -> Self {
        self.apart = true;
        self
    }

    fn head(self, narrow: bool, cx: &App) -> Div {
        let paint = cx.paint();
        let words = column()
            .flex_grow_1()
            .flex_shrink_1()
            .flex_basis(px(if narrow { 85. } else { 130. }))
            .min_w_0()
            .child(
                div()
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .font_weight(MEDIUM)
                    .text_color(paint.on_surface)
                    .says(self.title),
            )
            .child(self.under);
        let alone = self.apart && narrow;
        let back = (!self.back.is_empty()).then(|| {
            row()
                .flex_none()
                .max_w_full()
                .flex_wrap()
                .gap(px(8.))
                .when(alone, |back| back.w_full().justify_to_end())
                .children(self.back)
        });
        row()
            .w_full()
            .flex_wrap()
            .gap(px(if narrow { 8. } else { 12. }))
            .py(px(14.))
            .child(mark(self.kind, cx))
            .child(words)
            .children(back)
    }

    pub fn draw(self, narrow: bool, cx: &App) -> AnyElement {
        self.head(narrow, cx).into_any_element()
    }

    /// The same, with what unfolds under it. The tour finds it by `name`.
    pub fn folds(
        self,
        name: impl Into<SharedString>,
        panel: Option<Div>,
        narrow: bool,
        turn: impl Fn(&mut Window, &mut App) + 'static,
        cx: &App,
    ) -> AnyElement {
        let paint = cx.paint();
        let name = name.into();
        let is_open = panel.is_some();
        let sign = if is_open {
            "keyboard_arrow_up"
        } else {
            "keyboard_arrow_down"
        };
        let sign = symbol(sign).flex_none().size(px(20.));
        let called = self.title.clone();
        let head = self
            .head(narrow, cx)
            .child(sign.text_color(paint.on_surface_variant))
            .id(name.clone())
            .role(Role::Button)
            .aria_label(called)
            .aria_expanded(is_open)
            .relative()
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|head| head.bg(paint.state_hover))
            .pressed(paint.focus_ring)
            .on_click(move |_, window, cx| turn(window, cx))
            .named(name);
        let panel = panel.map(|panel| {
            panel
                .w_full()
                .pb(px(16.))
                .when(!narrow, |panel| panel.ps(px(48.)))
        });
        column()
            .w_full()
            .child(div().relative().w_full().child(head))
            .children(panel)
            .into_any_element()
    }
}

/// Lines on the ground they share, with a rule between them. `name` tells them from other lines on the screen.
pub fn lines(name: &'static str, lines: Parts, cx: &App) -> Option<Stateful<Div>> {
    let paint = cx.paint();
    let (rule, ground) = (paint.outline_variant, paint.surface_container_low);
    let lines = lines.into_iter().enumerate().map(|(at, line)| {
        div()
            .id(at)
            .w_full()
            .when(at > 0, |line| line.border_t_1().border_color(rule))
            .child(line)
    });
    (lines.len() > 0).then(|| {
        column()
            .id(name)
            .w_full()
            .px(px(16.))
            .rounded(px(16.))
            .bg(ground)
            .children(lines)
    })
}

/// A word that unfolds more of what stands around it, and what it unfolds. `called` is what a screen reader says.
pub fn more(
    name: impl Into<SharedString>,
    called: impl Into<SharedString>,
    words: impl IntoElement,
    held: Option<Div>,
    turn: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let name = name.into();
    let is_open = held.is_some();
    let sign = if is_open {
        "keyboard_arrow_down"
    } else {
        "chevron_right"
    };
    let ink = paint.primary;
    let head = row()
        .id(name.clone())
        .role(Role::Button)
        .aria_label(called)
        .aria_expanded(is_open)
        .relative()
        .max_w_full()
        .gap(px(6.))
        .py(px(6.))
        .cursor_pointer()
        .hover(move |head| head.text_color(ink))
        .pressed(paint.focus_ring)
        .child(symbol(sign).flex_none().size(px(18.)))
        .child(words)
        .on_click(move |_, window, cx| turn(window, cx))
        .named(name);
    column()
        .w_full()
        .text_size(px(13.))
        .line_height(px(20.))
        .child(row().relative().child(head))
        .children(held)
}

/// Something that has a place of its own: its name leads there.
pub fn way(
    name: impl Into<SharedString>,
    words: impl Into<SharedString>,
    to: String,
    cx: &App,
) -> AnyElement {
    let (name, words) = (name.into(), words.into());
    let link = div()
        .id(name.clone())
        .role(Role::Link)
        .aria_label(words.clone())
        .relative()
        .min_w_0()
        .max_w_full()
        .cursor_pointer()
        .text_color(cx.paint().primary)
        .hover(|link| link.underline())
        .pressed(cx.paint().focus_ring)
        .child(cut(words))
        .on_click(move |_, window, cx| open_link(&to, window, cx))
        .named(name);
    div()
        .relative()
        .min_w_0()
        .max_w_full()
        .child(link)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_asset_of_another_kind_has_no_line() {
        assert_eq!(Kind::of("skill"), Some(Kind::Skill));
        assert_eq!(Kind::of("model"), None);
    }
}

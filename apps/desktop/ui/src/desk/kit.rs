//! One scale of type, one way to act and one kind of row for the widgets of every app, so that they read as one page.
//! The measures are those of the page's `platform/client-core/src/widget-kit.css`.

use super::{Frame, Tints, u};
use crate::{
    Look, Named, Paints, Words,
    cut::{cut, cut_in},
    look::over,
    parts::{column, row, symbol, waiting},
};
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Hsla, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use gpui_component::tooltip::Tooltip;

/// What the cards stand on: one flat tone. What is on it brings the color.
pub fn ground(cx: &App) -> Hsla {
    let paint = cx.paint();
    if cx.global::<Look>().dark {
        paint.surface
    } else {
        over(paint.surface_container, 0.6, paint.surface)
    }
}
/// How round a card is.
pub fn round(compact: bool) -> f32 {
    if compact { 14. } else { 16. }
}
/// The card a widget stands on, as large as its place.
pub fn card(frame: &Frame, cx: &App) -> Div {
    let tints = frame.tints(cx);
    div()
        .relative()
        .w(u(frame.width))
        .h(u(frame.height))
        .rounded(u(round(frame.compact)))
        .bg(tints.tile)
        .shadow(vec![edge(cx)])
}
/// The fine line at a card's edge, inside of it.
fn edge(cx: &App) -> gpui::BoxShadow {
    gpui::BoxShadow {
        color: cx.paint().on_surface.opacity(0.09),
        offset: gpui::point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: true,
    }
}

/// A widget's content: a column as large as its card allows. `tints` is [`Frame::tints`], or [`Frame::solid`] for a card
/// in the app's color. `flush` draws to the edge of the card.
pub fn body(frame: &Frame, tints: &Tints, flush: bool) -> Div {
    let (x, y) = if flush { (0., 0.) } else { frame.pad() };
    column()
        .size_full()
        .px(u(x))
        .py(u(y))
        .rounded(u(round(frame.compact)))
        .overflow_hidden()
        .when(tints.solid, |body| body.bg(tints.tile))
        .text_color(tints.on)
        .text_size(u(14.))
        .line_height(u(20.))
}

/// What a card is about, small and in the app's color. A state that passes, such as an event under way, and not the
/// widget's own name, which nobody needs to read each day.
pub fn kicker(words: impl Into<SharedString>, tints: &Tints) -> Div {
    row()
        .flex_none()
        .min_w_0()
        .gap(u(6.))
        .text_color(tints.ink)
        .text_size(u(13.))
        .line_height(u(18.))
        .font_weight(crate::MEDIUM)
        .child(div().min_w_0().child(cut(words)))
}
/// The one sentence of a widget, of at most `lines` lines.
pub fn title(words: impl Into<SharedString>, lines: usize, frame: &Frame) -> Div {
    let (size, high) = if frame.compact {
        (16., 22.)
    } else {
        (20., 28.)
    };
    let title = div().min_w_0().text_size(u(size)).line_height(u(high));
    let words = words.into();
    if lines == 1 {
        title.child(cut(words))
    } else {
        title.overflow_hidden().child(cut_in(words, lines))
    }
}
/// The name of one thing among others.
pub fn head(words: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .text_size(u(14.))
        .line_height(u(20.))
        .font_weight(crate::MEDIUM)
        .child(cut(words))
}
/// What is said about it, quieter, of at most `lines` lines.
pub fn text(words: impl Into<SharedString>, lines: usize, tints: &Tints) -> Div {
    says(words, lines, 14., 20.).text_color(tints.soft)
}
pub fn note(words: impl Into<SharedString>, lines: usize, tints: &Tints) -> Div {
    says(words, lines, 13., 18.).text_color(tints.soft)
}
/// Words in a size and a height of the page.
pub fn says(words: impl Into<SharedString>, lines: usize, size: f32, high: f32) -> Div {
    let said = div().min_w_0().text_size(u(size)).line_height(u(high));
    let words = words.into();
    if lines == 1 {
        said.child(cut(words))
    } else {
        said.overflow_hidden().child(cut_in(words, lines))
    }
}

/// Roughly how wide a text is in ems, as the page reckons it.
fn ems(text: &str) -> f32 {
    let width: f32 = (text.chars())
        .map(|letter| match letter {
            '.' | ',' | ':' | ';' | '\'' | '’' | ' ' | '\u{a0}' | '\u{202f}' | '|' => 0.29,
            '1' | 'I' | 'i' | 'j' | 'l' => 0.5,
            'M' | 'W' | '%' | '€' | '¥' | '£' | '$' => 0.86,
            '\u{1100}'..='\u{11ff}'
            | '\u{2e80}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7af}'
            | '\u{f900}'..='\u{faff}'
            | '\u{ff00}'..='\u{ff60}' => 1.02,
            _ => 0.635,
        })
        .sum();
    width.max(0.6)
}
/// The one figure of a widget. All are of one height, and a long one shrinks to its place, which is `room` wide.
pub fn figure(words: impl Into<SharedString>, room: f32, frame: &Frame) -> Div {
    let words = words.into();
    let high: f32 = if frame.compact { 34. } else { 48. };
    let size = high.min(room / ems(&words));
    div()
        .flex_none()
        .min_w_0()
        .whitespace_nowrap()
        .text_size(u(size))
        .line_height(u(size * 0.84))
        .pb(u(size * 0.04))
        .map(|figure| match words.is_ascii() {
            true => figure.flex().children(closer(&words, size)),
            false => figure.child(words),
        })
}
/// Large digits stand closer together, as the page's do. The framework has no measure for it, so that each stands alone.
fn closer(words: &str, size: f32) -> impl Iterator<Item = Div> {
    let letters: Vec<char> = words.chars().collect();
    (letters.into_iter().enumerate()).map(move |(at, letter)| {
        div()
            .flex_none()
            .when(at > 0, |place| place.ml(u(size * -0.035)))
            .child(SharedString::from(letter.to_string()))
    })
}

/// A round button with an icon alone, quiet until the pointer is on it. `id` is its name for the tour too,
/// `hint` what is shown on hover. The colors are the icon's, and the ground and the icon's under the pointer.
pub fn icon_act(
    id: impl Into<SharedString>,
    icon: impl IntoElement,
    (label, hint): (SharedString, SharedString),
    off: bool,
    (soft, ground, ink): (Hsla, Hsla, Hsla),
    pressed: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let id = id.into();
    row()
        .id(ElementId::Name(id.clone()))
        .role(Role::Button)
        .aria_label(label)
        .relative()
        .flex_none()
        .justify_center()
        .size(u(40.))
        .rounded_full()
        .border_1()
        .border_color(gpui::transparent_black())
        .text_color(soft)
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        .when(off, |button| button.opacity(0.45))
        .when(!off, |button| {
            button
                .tab_index(0)
                .cursor_pointer()
                .hover(move |button| button.bg(ground).text_color(ink))
                .focus_visible(move |button| button.border_color(ink.opacity(0.4)))
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    pressed(event, window, cx);
                })
        })
        .child(icon)
        .named(id)
}

/// How a button of a widget looks. The first carries the color, the rest are quiet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Act {
    Filled,
    Tonal,
    /// Words alone.
    Text,
}
type Pressed = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// A button of a widget.
#[derive(IntoElement)]
pub struct Actions {
    id: &'static str,
    at: usize,
    label: SharedString,
    kind: Act,
    icon: Option<&'static str>,
    after: Option<&'static str>,
    off: bool,
    busy: bool,
    compact: bool,
    low: bool,
    shares: bool,
    tints: Tints,
    pressed: Option<Pressed>,
}
/// `id` is its name for the tour. Several of one name are told apart by [`Actions::at`].
pub fn act(
    id: &'static str,
    label: impl Into<SharedString>,
    kind: Act,
    frame: &Frame,
    tints: &Tints,
) -> Actions {
    Actions {
        id,
        at: 0,
        label: label.into(),
        kind,
        icon: None,
        after: None,
        off: false,
        busy: false,
        compact: frame.compact,
        low: false,
        shares: false,
        tints: *tints,
        pressed: None,
    }
}
impl Actions {
    pub fn at(mut self, at: usize) -> Self {
        self.at = at;
        self
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    /// An icon behind the words, as the one that says they lead on.
    pub fn after(mut self, icon: &'static str) -> Self {
        self.after = Some(icon);
        self
    }
    /// 28 high, inside of something that is small itself.
    pub fn low(mut self) -> Self {
        self.low = true;
        self
    }
    /// It takes its part of the width with those beside it.
    pub fn shares(mut self, shares: bool) -> Self {
        self.shares = shares;
        self
    }
    /// It cannot be pressed now.
    pub fn off(mut self, off: bool) -> Self {
        self.off = off;
        self
    }
    /// What it does is under way.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }
    pub fn on_click(
        mut self,
        pressed: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pressed = Some(Box::new(pressed));
        self
    }
}
impl RenderOnce for Actions {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let paint = cx.paint();
        let tints = self.tints;
        let clear = gpui::transparent_black();
        let (ground, ink, hover) = match self.kind {
            // On a card in the app's color the button is white, with the color in its words.
            Act::Filled if tints.solid => (gpui::white(), tints.tile, gpui::white().opacity(0.88)),
            Act::Filled => (
                paint.primary,
                paint.on_primary,
                over(paint.on_primary, 0.1, paint.primary),
            ),
            Act::Tonal => (tints.fill, tints.on, tints.press),
            Act::Text => (clear, tints.soft, tints.fill),
        };
        let (high, side, size) = match (self.compact, self.kind) {
            _ if self.low => (28., 11., 13.),
            _ if self.shares => (32., 10., 13.),
            (true, Act::Text) => (32., 10., 13.),
            (true, _) => (32., 13., 13.),
            (false, Act::Text) => (36., 10., 14.),
            (false, _) => (36., 15., 14.),
        };
        let live = !self.off && !self.busy;
        row()
            .id((self.id, self.at))
            .role(Role::Button)
            .aria_label(self.label.clone())
            .relative()
            .map(|button| {
                if self.shares {
                    button.flex_auto()
                } else {
                    button.flex_none()
                }
            })
            .max_w_full()
            .justify_center()
            .h(u(high))
            .px(u(side))
            .gap(u(8.))
            .rounded(u(6.))
            .border_1()
            .border_color(clear)
            .bg(ground)
            .text_color(ink)
            .text_size(u(size))
            .line_height(u(20.))
            .font_weight(crate::MEDIUM)
            .whitespace_nowrap()
            .when(self.off, |button| button.opacity(0.45))
            .when(live && !tints.sample, |button| button.tab_index(0))
            .when(live, |button| {
                button
                    .cursor_pointer()
                    .hover(move |button| match self.kind {
                        Act::Text => button.bg(hover).text_color(tints.on),
                        _ => button.bg(hover),
                    })
                    .focus_visible(|button| button.border_color(paint.focus_ring))
                    .when_some(self.pressed, |button, pressed| {
                        button.on_click(move |event, window, cx| {
                            // The card under it may lead somewhere itself.
                            cx.stop_propagation();
                            pressed(event, window, cx);
                        })
                    })
            })
            .when(self.busy, |button| button.child(turning(18.)))
            .when_some(self.icon.filter(|_| !self.busy), |button, icon| {
                button.child(symbol(icon).size(u(18.)))
            })
            .child(self.label)
            .when_some(self.after, |button, icon| {
                let near = u(side - 5.);
                let button = button.pl(u(side - 3.)).pr(near).gap(u(2.));
                button.child(symbol(icon).size(u(18.)))
            })
            .named(if self.at == 0 {
                self.id.to_owned()
            } else {
                format!("{}-{}", self.id, self.at)
            })
    }
}
/// Something is under way.
fn turning(size: f32) -> impl IntoElement {
    use gpui::{Animation, AnimationExt, Transformation, percentage};
    let turn = Animation::new(std::time::Duration::from_millis(900)).repeat();
    symbol("progress_activity")
        .size(u(size))
        .with_animation("turns", turn, |icon, way| {
            icon.transform(Transformation::rotate(percentage(way)))
        })
}
/// The buttons, on the lower edge of the widget.
pub fn does(frame: &Frame) -> Div {
    row()
        .flex_none()
        .flex_wrap()
        .gap(u(8.))
        .mt_auto()
        .pt(u(if frame.compact { 6. } else { 10. }))
}

/// The large round check of a to-do. It fills under the pointer, and says what it did. `size` is the circle's; what can
/// be pressed is never smaller than 32.
pub fn check(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    done: bool,
    size: f32,
    busy: bool,
    tints: &Tints,
) -> Stateful<Div> {
    let (label, ink) = (label.into(), tints.mark);
    let group = "check";
    let said = label.clone();
    row()
        .id(id)
        .group(group)
        .role(Role::CheckBox)
        .aria_label(label)
        .aria_selected(done)
        .relative()
        .flex_none()
        .justify_center()
        .size(u(size.max(32.)))
        .tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
        .when(!busy && !tints.sample, |check| check.tab_index(0))
        .when(!busy, |check| check.cursor_pointer())
        .child(
            row()
                .justify_center()
                .size(u(size))
                .rounded_full()
                .border(u(1.6))
                .border_color(ink)
                .when(done, |circle| circle.bg(ink))
                .when(!done, |circle| {
                    circle.group_hover(group, |circle| circle.bg(ink.opacity(0.12)))
                })
                .child(
                    div()
                        .when(!done, |mark| {
                            mark.invisible().group_hover(group, |mark| mark.visible())
                        })
                        .child(
                            symbol("check")
                                .size(u((size * 0.62).round()))
                                .text_color(if done { tints.tile } else { ink }),
                        ),
                ),
        )
        .focus_visible(|check| check.rounded_full().bg(ink.opacity(0.12)))
}

/// A row: a mark, words, and what can be done with it at its end. It reaches a little over the card's own room, so that
/// what is in it stands in line with everything else.
pub fn line(id: impl Into<ElementId>, tints: &Tints) -> Stateful<Div> {
    let fill = tints.fill;
    row()
        .id(id)
        .relative()
        .min_w_0()
        .min_h(u(44.))
        .gap(u(10.))
        .px(u(8.))
        .mx(u(-8.))
        .rounded(u(12.))
        .hover(move |line| line.bg(fill))
        .focus_visible(move |line| line.bg(fill))
}

/// Nothing here, said calmly, with one thing to do about it.
pub fn empty(
    words: impl Into<SharedString>,
    more: Option<SharedString>,
    action: Option<AnyElement>,
    frame: &Frame,
    tints: &Tints,
) -> Div {
    column()
        .flex_1()
        .min_h_0()
        .justify_center()
        .child(title(words, 3, frame))
        .children(more.map(|more| text(more, 3, tints).mt(u(5.))))
        .children(action.map(|action| row().flex_wrap().gap(u(8.)).pt(u(16.)).child(action)))
}

/// In place of what a widget shows while its first answer is on its way.
pub fn waits(cx: &App) -> Div {
    waiting(cx)
}
/// In place of it when the answer did not come. `retry` reads again.
pub fn problem(
    frame: &Frame,
    retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let tints = frame.tints(cx);
    column()
        .size_full()
        .items_center()
        .justify_center()
        .gap(u(4.))
        .p(u(12.))
        .text_center()
        .child(note(cx.text("ui.widget.failed"), 2, &tints))
        .child(
            act(
                "widget-retry",
                cx.text("ui.retry"),
                Act::Text,
                frame,
                &tints,
            )
            .on_click(retry),
        )
}

#[cfg(test)]
mod tests {
    use super::ems;

    #[test]
    fn a_long_figure_shrinks_to_its_place() {
        assert!(ems("7") < ems("42") && ems("42") < ems("1:23"));
        assert!(ems("¥86,400") > 3.);
        assert!(ems("三天") > 2.);
    }
}

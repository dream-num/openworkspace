//! The parts every app is drawn with. They follow the client's one arrangement: a list on the left in the palette's
//! own color, and the content on the right. What `gpui-component` has is used as it is; these are what it has not.

use crate::{
    brand,
    face::{Living, Moves},
    loading::{Bar, Shapes},
    look::{Look, Paints, contrast, of_person, over},
    palette::AVATARS,
    people::{self, Owner},
    picture::picture,
    said::{Kind, Said},
    switch::Switch,
    who::Card,
    workspace::Words,
    written::{Keeps, seeks},
};
use crate::{sides::Sides, tip::Tip};
use gpui::{
    AnyElement, App, BoxShadow, Canvas, ClickEvent, Context, Div, Element, ElementId, Entity,
    FocusHandle, Focusable, Font, FontWeight, Hsla, Image, ImageFormat, ImageSource,
    InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Role, SharedString, Size,
    Stateful, StatefulInteractiveElement, Styled, Window, div, img, prelude::*, px, relative,
};
use gpui_base::{ScrollBounce, ScrollbarHandle};
use gpui_component::{
    ActiveTheme, Disableable, Icon, Selectable, Sizable, WindowExt,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    dialog::{Dialog, DialogEntrance},
    input::{Input, InputState, Textarea, TextareaState},
    menu::{PopupMenu, PopupMenuItem},
    scroll::ScrollableElement,
};
use ows_client::CallError;
use std::{
    cell::RefCell,
    collections::HashMap,
    panic::Location,
    rc::Rc,
    sync::{Arc, LazyLock},
};

thread_local! {
    /// How wide each letter is, by its size and its weight.
    static LETTERS: RefCell<HashMap<(char, u32, u32), f32>> = RefCell::default();
}
/// How wide a text is drawn, to know how much has room.
pub fn wide(text: &str, size: f32, weight: FontWeight, cx: &App) -> f32 {
    let system = cx.text_system();
    let font = Font {
        weight,
        ..gpui::font(cx.theme().font_family.clone())
    };
    let font = system.resolve_font(&font);
    LETTERS.with_borrow_mut(|letters| {
        text.chars()
            .map(|letter| {
                let key = (letter, size.to_bits(), weight.0.to_bits());
                *letters
                    .entry(key)
                    .or_insert_with(|| f32::from(system.layout_width(font, px(size), letter)))
            })
            .sum()
    })
}

/// An icon of `icons/`, by its name.
pub fn symbol(name: &str) -> Icon {
    Icon::empty().path(format!("symbols/{}.svg", crate::sides::pointing(name)))
}
/// The same for more than 20 pixels, where the page has a finer drawing of it.
pub fn large(name: &str) -> Icon {
    Icon::empty().path(format!(
        "symbols/large/{}.svg",
        crate::sides::pointing(name)
    ))
}
/// The same where the size is not known: in the form for it.
pub fn sized(name: &str, size: f32) -> Icon {
    let icon = if size > 20. { large } else { symbol };
    icon(name).size(px(size))
}

/// A name by which the tour finds an element, and clicks it. A person sees nothing of it.
pub trait Named: Sized {
    fn named(self, name: impl Into<String>) -> Self;
}
impl<E: ParentElement> Named for E {
    #[cfg(not(feature = "testing"))]
    fn named(self, _: impl Into<String>) -> Self {
        self
    }
    #[cfg(feature = "testing")]
    fn named(self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.child(
            gpui::canvas(
                move |bounds, window, _| crate::tour::stands(name, bounds, window),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .at_start()
            .size_full(),
        )
    }
}

/// A place that scrolls by a handle of its own, where the page around it scrolls as well. It has the wheel until it is at
/// its end, as on the page. Without this, the page's scroller takes the wheel for itself on macOS and the place stands
/// still.
pub fn wheeled(
    id: impl Into<ElementId>,
    handle: &(impl ScrollbarHandle + Clone),
    place: impl IntoElement,
) -> impl IntoElement {
    // What lies over the place, as a line of names, would not stretch with it.
    ScrollBounce::new(id, handle, place).enabled(false)
}

/// Tells a view how much room a place has, each time that is drawn. It lies over the whole place, which is `.relative()`.
///
/// The view hears of it when the drawing is over. In the middle of one it must not change: a list would then ask for
/// rows that are no longer there, which ends the program, and a wish to be drawn again is not heard.
pub fn measured<V: 'static>(
    told: impl Fn(&mut V, Size<Pixels>, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> Canvas<()> {
    let view = cx.weak_entity();
    gpui::canvas(
        move |bounds, _, cx| {
            cx.defer(move |cx| {
                let _ = view.update(cx, |view, cx| told(view, bounds.size, cx));
            });
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .at_start()
    .size_full()
}

/// A field that cannot be written in now. The components fill it with the color of its line, too dark to read what it
/// holds, so it is `field.off(…, cx)` and not `field.disabled(…)`.
pub trait Off: Styled {
    fn off(self, off: bool, cx: &App) -> Self;
}
macro_rules! off {
    ($field:ty) => {
        impl Off for $field {
            fn off(self, off: bool, cx: &App) -> Self {
                let field = self.disabled(off);
                if off {
                    field.bg(cx.paint().surface_container)
                } else {
                    field
                }
            }
        }
    };
}
off!(Input);
off!(Textarea);

/// The one action of a place that waits for something: `.primary().waits(…, cx)`. It keeps its color and is paler, as
/// on the page. The components take nearly all of the color from a `.disabled(…)` one.
pub trait Waits {
    fn waits(self, waits: bool, cx: &App) -> Self;
}
impl Waits for Button {
    fn waits(self, waits: bool, cx: &App) -> Self {
        let button = self.disabled(waits);
        if !waits {
            return button;
        }
        let paint = cx.paint();
        button
            .bg(paint.primary.opacity(0.4))
            .text_color(paint.on_primary)
    }
}

pub fn row() -> Div {
    div().along().items_center()
}
pub fn column() -> Div {
    div().flex().flex_col()
}

/// An icon in a button beside its words. A button sizes the icon it is given by its own steps, all smaller than the
/// pack's 18 pixels; the least size holds against them.
pub fn glyph(name: &str) -> Icon {
    symbol(name).min_size(px(18.))
}

/// The button the others are made of. One that opens a menu hears nothing itself, as the menu hears the press, and a
/// button that hears nothing is one that a screen reader cannot press. What `on_click` says later takes its place.
pub fn base_button(id: impl Into<ElementId>) -> Button {
    Button::new(id).on_click(|_, _, _| {})
}
/// The pack's sizes of a control (`interfaces/slack/skin/controls.css`): 36 pixels in a form or a dialog, 28 in a head,
/// a card or a line, 24 inside of something small. A button that is a link in a text keeps the text's own size, with
/// `Button::new(…).link()`.
pub fn button(id: impl Into<ElementId>) -> Button {
    base_button(id)
        .h(px(36.))
        .px(px(14.))
        .font_weight(crate::MEDIUM)
}
pub fn small_button(id: impl Into<ElementId>) -> Button {
    base_button(id)
        .small()
        .h(px(28.))
        .px(px(10.))
        .font_weight(crate::MEDIUM)
}
/// The words on a `small_button`, in the 13 pixels the pack gives them. `Button::label` has 14 and hears no other size.
pub trait Worded {
    fn worded(self, words: impl Into<SharedString>) -> Self;
    /// A file or person's name may fill the whole card. Keep its full text for hover and screen readers.
    fn shows_name(self, name: impl Into<SharedString>) -> Self;
}
impl Worded for Button {
    fn worded(self, words: impl Into<SharedString>) -> Self {
        let words = words.into();
        self.accessibility_label(words.clone()).child(
            div()
                .min_w_0()
                .text_size(px(13.))
                .whitespace_nowrap()
                .text_ellipsis()
                .says(words),
        )
    }
    fn shows_name(self, name: impl Into<SharedString>) -> Self {
        let name = name.into();
        self.max_w_full()
            .accessibility_label(name.clone())
            .tip(name.clone())
            .child(
                div()
                    .min_w_0()
                    .text_size(px(13.))
                    .child(crate::cut::cut(name)),
            )
    }
}
pub fn tiny_button(id: impl Into<ElementId>) -> Button {
    base_button(id)
        .xsmall()
        .h(px(24.))
        .px(px(8.))
        .font_weight(crate::MEDIUM)
}
/// The page's button of no variant: its words in the palette's color, without a line. Cancel is one everywhere.
pub fn bare(button: Button, cx: &App) -> Button {
    let paint = cx.paint();
    // `.ghost()` takes the ink of the text again under the pointer.
    let look = ButtonCustomVariant::new(cx)
        .color(gpui::transparent_black())
        .foreground(paint.primary)
        .hover(paint.state_hover)
        .active(paint.state_hover);
    button.custom(look)
}
/// A button that matters beside the first: on a ground of its own, and quieter than `.primary()`.
pub fn tonal(button: Button, cx: &App) -> Button {
    let (ground, ink) = chosen(cx);
    let look = ButtonCustomVariant::new(cx)
        .color(ground)
        .foreground(ink)
        .hover(over(gpui::black(), 0.05, ground))
        .active(over(gpui::black(), 0.05, ground));
    // A look of one's own is drawn at a fifth of its color until the pointer comes, so the ground is said again.
    button.custom(look).bg(ground).px(px(16.))
}
/// The palette's color for what is chosen and is no main action.
fn chosen(cx: &App) -> (Hsla, Hsla) {
    let paint = cx.paint();
    match cx.global::<Look>().palette.id {
        "google" => (paint.secondary_container, paint.on_secondary_container),
        _ => (paint.primary_container, paint.on_primary_container),
    }
}
/// A button of a toolbar, which is on while what it makes is there: a bold letter, a list.
pub fn held(button: Button, on: bool, cx: &App) -> Button {
    let (ground, ink) = chosen(cx);
    button
        .selected(on)
        .when(on, |button| button.bg(ground).text_color(ink))
}
/// A button that holds one of several values: the page's `select`, with its small triangle. What it holds is content
/// and not an action, so it has the weight of a text.
pub fn holds(button: Button, value: impl Into<SharedString>) -> Button {
    button
        .font_weight(FontWeight::NORMAL)
        .ps(px(12.))
        .pe(px(10.))
        .label(value)
        .child(Falls)
}
/// The triangle of a field that offers its values.
#[derive(IntoElement)]
pub(crate) struct Falls;
impl RenderOnce for Falls {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        symbol("arrow_drop_down")
            .size(px(16.))
            .flex_none()
            .text_color(cx.paint().on_surface_variant)
    }
}
/// A field of one line, in the same sizes, on the surface in dark as well: the components' own ground is a pale gray
/// there. `Input::h` is about fields of several lines, so the style's is named.
pub fn input(state: &Entity<InputState>, cx: &App) -> Input {
    let paint = cx.paint();
    let field = Styled::h(bare_input(state, cx), px(36.));
    field
        .py_0()
        .px(px(12.))
        .bg(paint.surface)
        .border_color(paint.line())
}
/// Validation belongs to the control. It must not change the height of the form.
pub fn validated_input(
    state: &Entity<InputState>,
    control: Input,
    error: Option<SharedString>,
    cx: &App,
) -> AnyElement {
    ValidatedInput {
        id: ("field-error", state.entity_id()).into(),
        focus: state.read(cx).focus_handle(cx),
        control,
        error,
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct ValidatedInput {
    id: ElementId,
    focus: FocusHandle,
    control: Input,
    error: Option<SharedString>,
}

impl RenderOnce for ValidatedInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let field = div().relative();
        let Some(message) = self.error else {
            return field.child(self.control);
        };
        let paint = cx.paint();
        let field = field.child(self.control.border_color(paint.error));
        if !self.focus.is_focused(window) {
            return field.tip(message);
        }
        let note = div()
            .w(px(252.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(8.))
            .shadow_md()
            .border_1()
            .border_color(paint.error)
            .bg(paint.raised())
            .text_color(paint.on_surface)
            .text_size(px(13.))
            .line_height(px(18.))
            .id(self.id)
            .role(Role::Alert)
            .aria_label(message.clone())
            .says(message);
        let popup = gpui::anchored()
            .anchor(gpui::Anchor::BottomCenter)
            .offset(gpui::point(px(0.), px(-6.)))
            .snap_to_window_with_margin(px(8.))
            .child(note);
        field.child(
            gpui::deferred(div().absolute().top_0().left(relative(0.5)).child(popup))
                .with_priority(usize::MAX / 4),
        )
    }
}

pub fn small_input(state: &Entity<InputState>, cx: &App) -> Input {
    let paint = cx.paint();
    let field = Styled::h(bare_input(state, cx), px(28.));
    field
        .py_0()
        .px(px(8.))
        .text_size(px(13.))
        .bg(paint.surface)
        .border_color(paint.line())
}
/// A field of several lines.
pub fn area(state: &Entity<TextareaState>, cx: &App) -> Textarea {
    let paint = cx.paint();
    bare_area(state, cx)
        .bg(paint.surface)
        .border_color(paint.line())
}
/// A field of one line for a place that draws the rest of it. Its hint is in the person's language, as in the others.
pub fn bare_input(state: &Entity<InputState>, cx: &App) -> Input {
    hint_anew(
        state,
        |state| state.presentation().placeholder().clone(),
        InputState::set_placeholder,
        cx,
    );
    Input::new(state)
}
/// The same of several lines.
pub fn bare_area(state: &Entity<TextareaState>, cx: &App) -> Textarea {
    hint_anew(
        state,
        |state| state.presentation().placeholder().clone(),
        TextareaState::set_placeholder,
        cx,
    );
    Textarea::new(state)
}
/// A field keeps the hint it was made with. Once the person has chosen another language, it gets the same one in that
/// as soon as it is seen again.
fn hint_anew<S: 'static>(
    state: &Entity<S>,
    shows: fn(&S) -> SharedString,
    set: fn(&mut S, SharedString, &mut Window, &mut Context<S>),
    cx: &App,
) {
    if !crate::workspace::has_respoken(cx) {
        return;
    }
    let Some(hint) = crate::workspace::respoken(&shows(state.read(cx)), cx) else {
        return;
    };
    let state = state.downgrade();
    cx.spawn(async move |cx| {
        let window = cx.update(|cx| cx.windows().first().copied())?;
        window
            .update(cx, |_, window, cx| {
                state.update(cx, |state, cx| set(state, hint, window, cx))
            })
            .ok()
    })
    .detach();
}
/// On or off at once, without a button that saves it.
pub fn switch(id: impl Into<ElementId>, _: &App) -> Switch {
    Switch::new(id)
}

/// A button that is only an icon: its label is read aloud and shown on hover.
pub fn icon_button(id: impl Into<ElementId>, icon: &str, label: impl Into<SharedString>) -> Button {
    let label = label.into();
    hinted_button(id, icon, label.clone(), label)
}
/// The same where more is shown on hover than the name that is read, such as its keys.
pub fn hinted_button(
    id: impl Into<ElementId>,
    icon: &str,
    label: impl Into<SharedString>,
    hint: impl Into<SharedString>,
) -> Button {
    base_button(id)
        .ghost()
        .size(px(28.))
        // A button with a child, such as the tour's name, has the padding of one with words.
        .p_0()
        .icon(glyph(icon))
        .accessibility_label(label)
        .tip(hint)
}
/// The same with a mark that has colors of its own.
pub fn icon_mark(
    id: impl Into<ElementId>,
    mark: impl IntoElement,
    label: impl Into<SharedString>,
) -> Button {
    let label = label.into();
    base_button(id)
        .ghost()
        .size(px(28.))
        .p_0()
        .child(mark)
        .accessibility_label(label.clone())
        .tip(label)
}
/// The same where there is little room, such as in a line of a list or in a chip.
pub fn tiny_icon_button(
    id: impl Into<ElementId>,
    icon: &str,
    label: impl Into<SharedString>,
) -> Button {
    icon_button(id, icon, label)
        .size(px(24.))
        .icon(symbol(icon).min_size(px(16.)))
}

/// The same on the bar over the window, in its colors.
pub fn bar_button(
    id: impl Into<ElementId>,
    icon: &str,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    on_ground(icon_button(id, icon, label), cx.paint().on_chrome, cx)
}

/// The same with a mark that has colors of its own, such as the star of the agents.
pub fn bar_mark(
    id: impl Into<ElementId>,
    mark: impl IntoElement,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let label = label.into();
    let button = base_button(id)
        .size(px(28.))
        .p_0()
        .child(mark)
        .accessibility_label(label.clone())
        .tip(label);
    on_ground(button, cx.paint().on_chrome, cx)
}

/// The same in the list on the left, in its colors.
pub fn side_button(
    id: impl Into<ElementId>,
    icon: &str,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    side_row_button(id, icon, label, false, cx)
}

/// The same in a row of that list, which has colors of its own while it is open.
pub fn side_row_button(
    id: impl Into<ElementId>,
    icon: &str,
    label: impl Into<SharedString>,
    open: bool,
    cx: &App,
) -> Button {
    let paint = cx.paint();
    let on = if open {
        paint.on_side_selected
    } else {
        paint.on_chrome_container
    };
    on_ground(icon_button(id, icon, label), on, cx)
}
/// The one filled button over the list on the left. Where the primary color is lost on the chrome, as blue on navy, it
/// has the chrome's own colors the other way round; it is told apart from the content's filled button then, too.
pub fn side_main(id: impl Into<ElementId>, cx: &App) -> Button {
    let (paint, button) = (cx.paint(), small_button(id));
    if contrast(paint.primary, paint.chrome_container) >= 3. {
        return button.primary();
    }
    let ground = |share| over(paint.on_chrome_container, share, paint.chrome_container);
    let own = ButtonCustomVariant::new(cx)
        .color(ground(0.94))
        .foreground(paint.chrome_container)
        .hover(ground(1.))
        .active(ground(0.84));
    // The component draws a fifth of a variant's color while the pointer is elsewhere: it is named again.
    button.custom(own).bg(ground(0.94))
}
/// What a row of the list on the left offers beside itself, such as its menu. It is seen under the pointer and with the
/// keyboard's focus, so that a column of the same sign does not stand beside every list. The row is the `group`; `draw`
/// gives the button its focus.
pub fn on_row(
    id: impl Into<ElementId>,
    group: impl Into<SharedString>,
    draw: impl FnOnce(&FocusHandle) -> AnyElement + 'static,
) -> OnRow {
    OnRow {
        id: id.into(),
        group: group.into(),
        draw: Box::new(draw),
    }
}
#[derive(IntoElement)]
pub struct OnRow {
    id: ElementId,
    group: SharedString,
    draw: Box<dyn FnOnce(&FocusHandle) -> AnyElement>,
}
impl RenderOnce for OnRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window.use_keyed_state(self.id, cx, |_, cx| cx.focus_handle());
        let focus = focus.read(cx).clone();
        div()
            .flex_none()
            .when(!focus.is_focused(window), |place| {
                place
                    .opacity(0.)
                    .group_hover(self.group, |place| place.opacity(1.))
            })
            .child((self.draw)(&focus))
    }
}

/// A button without a ground of its own, on one that is not the content's.
pub(crate) fn on_ground(button: Button, on: Hsla, cx: &App) -> Button {
    button.custom(
        ButtonCustomVariant::new(cx)
            .foreground(on)
            .hover(on.opacity(0.14))
            .active(on.opacity(0.24)),
    )
}

/// The field that searches in the list on the left. It lies in the list's own color until it is written in.
pub fn side_input(
    state: &Entity<InputState>,
    hint: impl Into<SharedString>,
    window: &Window,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let on = paint.on_chrome_container;
    let writes = state.read(cx).focus_handle(cx).is_focused(window);
    let icon = symbol("search").size(px(16.));
    let field = small_input(seeks(state, cx), cx).cleanable(true);
    let place = div().relative();
    if writes {
        return place.child(field.prefix(icon.text_color(paint.on_surface_variant)));
    }
    let (ground, line) = paint.field(paint.chrome_container, on, 0.12);
    let field = field
        .bg(ground)
        .border_color(line)
        .text_color(on)
        .prefix(icon.text_color(on.opacity(0.86)));
    // The component draws its own hint in the content's grey, which cannot be read on the chrome.
    let hint = state.read(cx).value().is_empty().then(|| {
        div()
            .absolute()
            .top(px(2.))
            .bottom(px(2.))
            .starts_at(px(30.))
            .ends_at(px(4.))
            .along()
            .items_center()
            .bg(ground)
            .text_color(on.opacity(0.86))
            .child(div().truncate().child(crate::cut::cut(hint.into())))
    });
    place.child(field).children(hint)
}

/// The workspace's own mark.
pub fn brand(size: f32) -> gpui::Img {
    static MARK: LazyLock<Arc<Image>> = LazyLock::new(|| {
        let mark = include_bytes!("../../../../public/favicon.svg").to_vec();
        Arc::new(Image::from_bytes(ImageFormat::Svg, mark))
    });
    img(ImageSource::Image(MARK.clone()))
        .size(px(size))
        .flex_none()
}

/// A shadow as the page writes it: `0 <down> <blur>`. A style sheet says where it ends, and the framework how it fades,
/// which is half of that.
pub fn shade(down: f32, blur: f32, color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(down), color).blur_radius(px(blur / 2.))
}
/// The shadow of what lies over the content, such as a card that is lifted: the pack's `elevation.menu`.
pub fn lifted() -> Vec<BoxShadow> {
    let black = |share: f32| gpui::black().opacity(share);
    vec![shade(4., 12., black(0.14)), shade(0., 1., black(0.12))]
}
/// The same for what is in the hand or over everything: its `elevation.dialog`.
pub fn raised() -> Vec<BoxShadow> {
    let black = |share: f32| gpui::black().opacity(share);
    vec![shade(12., 32., black(0.36)), shade(0., 1., black(0.12))]
}
/// The same for what lies flat, such as the cards of a page: its `elevation.control`.
pub fn resting() -> Vec<BoxShadow> {
    vec![shade(1., 2., gpui::black().opacity(0.06))]
}

/// How wide the list on the left is.
pub const SIDE: f32 = 260.;
/// How high every head is with the line under it: of a list, of the content, of a panel beside it, of a file with its
/// menus, and the bar of a window of its own. Two lines of words have room in it. Whatever stands side by side then has
/// its line at one height, and so nothing says a height of its own.
pub const HEAD: f32 = 57.;
/// The list on the left of an app.
pub fn side(cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .w(px(SIDE))
        .flex_none()
        .h_full()
        .bg(paint.chrome_container)
        .text_color(paint.on_chrome_container)
}
pub fn side_head(title: impl Into<SharedString>, actions: impl IntoElement) -> Div {
    row()
        .justify_between()
        .h(px(HEAD))
        .flex_none()
        .ps(px(16.))
        .pe(px(10.))
        .gap(px(8.))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(16.))
                .line_height(px(22.))
                .font_weight(FontWeight::BOLD)
                .child(crate::cut::cut(title.into())),
        )
        .child(actions)
}
pub fn side_section(title: impl Into<SharedString>) -> Div {
    div()
        .px(px(16.))
        .pt(px(14.))
        .pb(px(4.))
        .text_size(px(12.))
        .line_height(px(18.))
        .font_weight(crate::MEDIUM)
        .opacity(0.76)
        .says(title.into())
}
/// An entry of the list. It is a button of this name to a screen reader, and shows whether it is the one that is open.
pub fn side_row(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    open: bool,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .relative()
        .gap(px(8.))
        .mx(px(8.))
        .px(px(8.))
        .min_h(px(28.))
        .rounded(px(6.))
        .cursor_pointer()
        .map(|row| {
            if open {
                row.bg(paint.side_selected)
                    .text_color(paint.on_side_selected)
                    .font_weight(crate::MEDIUM)
            } else {
                row.hover(|row| row.bg(paint.chrome_hover))
            }
        })
}

/// The head of the content: what is open, and what can be done with it.
pub fn main_head(cx: &App) -> Div {
    row()
        .h(px(HEAD))
        .flex_none()
        .px(px(16.))
        .gap(px(10.))
        .border_b_1()
        .border_color(cx.paint().outline_variant)
}
pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(16.))
        .line_height(px(22.))
        .font_weight(FontWeight::BOLD)
        .min_w_0()
        .truncate()
        .child(crate::cut::cut(text.into()))
}
/// How far something is that has an end, in hundredths: a file on its way, or a program being set up. The caller names it
/// for a screen reader. What has no known end has the page's bar under its head (`loading`).
pub fn progress(id: impl Into<ElementId>, part: u64, cx: &App) -> Stateful<Div> {
    let paint = cx.paint();
    let part = part.min(100) as f32;
    div()
        .id(id)
        .role(Role::ProgressIndicator)
        .aria_numeric_value(f64::from(part))
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(100.)
        .w_full()
        .h(px(6.))
        .rounded_full()
        .bg(paint.primary_container)
        .child(
            div()
                .h_full()
                .w(relative(part / 100.))
                .rounded_full()
                .bg(paint.primary),
        )
}

/// Words that stand behind others.
pub fn quiet(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.paint().on_surface_variant)
        .says(text.into())
}

/// The same where it may be longer than its room.
pub fn quiet_cut(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .min_w_0()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.paint().on_surface_variant)
        .child(crate::cut::cut(text))
}

/// How many wait. Nothing where none does.
pub fn count(count: usize, cx: &App) -> Option<Div> {
    let paint = cx.paint();
    (count > 0).then(|| {
        row()
            .justify_center()
            .flex_none()
            .h(px(16.))
            .min_w(px(16.))
            .px(px(4.))
            .rounded_full()
            .bg(paint.error)
            .text_color(paint.on_error)
            .text_size(px(10.))
            .line_height(px(16.))
            .font_weight(FontWeight::BOLD)
            .child(if count > 99 {
                "99+".to_owned()
            } else {
                count.to_string()
            })
    })
}

/// A word on a colored ground, such as a state.
pub fn chip(text: impl Into<SharedString>, ground: Hsla, ink: Hsla) -> Div {
    row()
        .flex_none()
        .h(px(20.))
        .px(px(8.))
        .rounded(px(4.))
        .bg(ground)
        .text_color(ink)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(crate::MEDIUM)
        .says(text.into())
}
/// The same, a tab or a pill with a sign before its words, where the page has one.
pub fn signed<E: ParentElement + Styled>(part: E, icon: &str) -> E {
    // The words are in it already: the sign follows them, and the row runs the other way.
    part.against()
        .gap(px(4.))
        .child(symbol(icon).size(px(14.)).flex_none())
}

pub fn card(cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .bg(paint.card)
        .border_1()
        .border_color(paint.card_outline)
        .rounded(px(8.))
}

/// A person's picture, or the first letter of their name on a color of theirs.
#[derive(IntoElement)]
pub struct Avatar {
    name: SharedString,
    meeting_visitor: bool,
    picture: Option<String>,
    size: f32,
    round: bool,
    card: Option<f32>,
    who: Option<Box<Card>>,
    known: bool,
    owner: Option<Box<Owner>>,
    gone: bool,
    living: Option<Box<Living>>,
}
pub fn avatar(
    name: impl Into<SharedString>,
    picture: Option<impl Into<String>>,
    size: f32,
) -> Avatar {
    Avatar {
        name: name.into(),
        meeting_visitor: false,
        picture: picture.map(Into::into),
        size,
        round: true,
        card: None,
        who: None,
        known: false,
        owner: None,
        gone: false,
        living: None,
    }
}
/// From this size on there is room for an agent's owner and its own face.
const WITH_OWNER: f32 = 24.;
impl Avatar {
    pub(crate) fn meeting_visitor(mut self) -> Self {
        self.meeting_visitor = true;
        self
    }

    /// Whose agent it is, whose picture then stands behind its face.
    pub fn owned(mut self, owner: impl Into<Option<Owner>>) -> Self {
        self.owner = owner.into().map(Box::new);
        self
    }
    /// An agent's face lives: it moves, and its picture stands in while it rests.
    pub(crate) fn living(mut self, living: Living) -> Self {
        self.living = Some(Box::new(living));
        self
    }
    fn moves(mut self, moves: Moves) -> Self {
        if let Some(living) = &mut self.living {
            living.moves = moves;
        }
        self
    }
    /// An agent's face that holds still: of one that is suspended, and in most lists.
    pub fn still(self) -> Self {
        self.moves(Moves::Never)
    }
    /// An agent's face that moves only while the agent is at something, and under the pointer: where many of them
    /// stand among what somebody reads.
    pub fn rests(self) -> Self {
        self.moves(Moves::Rests)
    }
    /// An agent's face in a good mood, as its own page shows it.
    pub fn happy(mut self) -> Self {
        if let Some(living) = &mut self.living {
            living.happy = true;
        }
        self
    }
    /// They are no longer here: without color, and paler.
    fn gone(mut self) -> Self {
        self.gone = true;
        self
    }
    /// The owner's picture, and the agent's face in a circle at its lower corner, with a ring that sets it off.
    fn with_owner(self, owner: Owner, window: &mut Window, cx: &mut App) -> AnyElement {
        const RING: f32 = 2.;
        let paint = cx.paint();
        let (size, face) = (self.size, (self.size * 0.5).round().max(14.));
        let known = self.who.clone().filter(|_| self.known);
        let circle = || {
            div()
                .size(px(size))
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .rounded_full()
        };
        let left = matches!(&owner, Owner::Person { state: Some(state), .. }
            if matches!(state.as_str(), "departed" | "erased"));
        let owner = match owner {
            Owner::Organization => {
                let mark = brand::round(window, cx);
                let letter = brand::name(cx).and_then(|name| name.chars().next());
                circle()
                    .bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
                    .text_size(px((size * 0.42).round().max(11.)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .map(|circle| match (mark, letter) {
                        (Some(mark), _) => circle.child(mark),
                        (None, Some(letter)) => circle.says(letter.to_uppercase().to_string()),
                        _ => {
                            circle.child(symbol("domain").size(px((size * 0.52).round().max(14.))))
                        }
                    })
                    .into_any_element()
            }
            Owner::Person { state, .. } if state.as_deref() == Some("erased") => circle()
                .bg(paint.surface_container_high)
                .text_color(paint.on_surface_variant)
                .child(symbol("group").size(px((size * 0.52).round().max(14.))))
                .into_any_element(),
            Owner::Person {
                id,
                name,
                picture,
                state,
            } => {
                // Of somebody who left there is only what their organization still shows.
                let owner = match state.as_deref() {
                    Some("departed") => avatar(name, picture, size).gone(),
                    _ => people::person(&id, name, picture, size, cx).plain(),
                };
                owner.into_any_element()
            }
        };
        let ringed = px(face + RING * 2.);
        let corner = px(-RING * 2.);
        let mut agent = if left { self.still() } else { self };
        (agent.size, agent.known) = (face, false);
        div()
            .relative()
            .size(px(size))
            .flex_none()
            .children(known.map(|who| crate::who::rests(*who)))
            .child(owner)
            .child(
                div()
                    .absolute()
                    .ends_at(corner)
                    .bottom(corner)
                    .size(ringed)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .overflow_hidden()
                    .bg(paint.surface)
                    .child(agent)
                    .named("agent-of-owner"),
            )
            .into_any_element()
    }
    /// Whose face it is.
    pub fn of(mut self, who: Card) -> Self {
        self.who = Some(Box::new(who));
        self
    }
    /// The pointer that rests on the face opens the card of the person or the agent (`who`). A press is the place's
    /// own: where it has none, `who::known` around the face opens the card for a press and for the keyboard as well.
    pub fn known(mut self) -> Self {
        self.known = true;
        self
    }
    /// The face alone, without its card: where that says nothing new, as on the person's own account, or would be in
    /// the way, as in a list to choose from while typing.
    pub fn plain(mut self) -> Self {
        self.known = false;
        self
    }
    /// For what is no person: an organization, a space, an app.
    pub fn square(mut self) -> Self {
        self.round = false;
        self
    }
    /// As the page draws whoever stands on a widget: the corners of a small face at every size, and a letter in the
    /// workspace's own color. `scale` is how large the widget is drawn, one where it stands on the desk.
    pub fn on_card(mut self, scale: f32) -> Self {
        self.card = Some(scale);
        self
    }
}
impl RenderOnce for Avatar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let owner = self.owner.take().filter(|_| self.size >= WITH_OWNER);
        if let Some(owner) = owner {
            return self.with_owner(*owner, window, cx);
        }
        if let Some(living) = self.living.take() {
            let (wide, known) = (self.size, self.who.take().filter(|_| self.known));
            // Its ribbons fly beyond its box.
            return div()
                .relative()
                .size(px(wide))
                .flex_none()
                .children(known.map(|who| crate::who::rests(*who)))
                .child(living.draw(wide, self.into_any_element(), cx))
                .into_any_element();
        }
        let size = px(self.size);
        let round = if let Some(scale) = self.card {
            px(6. * scale)
        } else if self.round {
            size / 2.
        } else {
            px((self.size / 6.).clamp(3., 12.))
        };
        let shown = self.picture.and_then(|path| picture(&path, window, cx));
        let (ground, ink, letter) = if self.meeting_visitor {
            let (letter, color) = crate::palette::meeting_initial(&self.name);
            (color, cx.paint().on_avatar, letter)
        } else {
            let (ground, ink) = if self.card.is_some() {
                let paint = cx.paint();
                (paint.primary_container, paint.on_primary_container)
            } else {
                let hash = self.name.bytes().fold(7u32, |hash, byte| {
                    hash.wrapping_mul(31).wrapping_add(byte.into())
                });
                let color = AVATARS[hash as usize % AVATARS.len()];
                of_person(color, cx.global::<crate::Look>().dark)
            };
            let letter = self.name.chars().find(|letter| letter.is_alphanumeric());
            (ground, ink, letter.unwrap_or('?'))
        };
        let (ground, ink) = match self.gone {
            true => (
                cx.paint().surface_container_high,
                cx.paint().on_surface_variant,
            ),
            false => (ground, ink),
        };
        let known = self.who.filter(|_| self.known);
        div()
            .relative()
            .size(size)
            .flex_none()
            .rounded(round)
            .overflow_hidden()
            .children(known.map(|who| crate::who::rests(*who)))
            .when(self.gone, |frame| frame.opacity(0.72))
            .map(|frame| match shown {
                Some(picture) => {
                    frame.child(picture.size_full().rounded(round).grayscale(self.gone))
                }
                None => frame
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(ground)
                    .text_color(ink)
                    .text_size(px((self.size
                        * if self.meeting_visitor { 0.42 } else { 0.46 })
                    .round()))
                    .when(!self.meeting_visitor, |face| {
                        face.font_weight(FontWeight::BOLD)
                    })
                    .says(letter.to_uppercase().to_string()),
            })
            .into_any_element()
    }
}

/// Nothing is here, and why, or what to do about it.
pub fn empty(
    icon: &str,
    title: impl Into<SharedString>,
    lead: Option<SharedString>,
    cx: &App,
) -> Div {
    column()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .p(px(24.))
        .text_center()
        .child(scene(icon, cx))
        .child(
            div()
                .pt(px(10.))
                .text_size(px(16.))
                .line_height(px(22.))
                .font_weight(FontWeight::BOLD)
                .says(title.into()),
        )
        .when_some(lead, |empty, lead| {
            empty.child(
                div()
                    .max_w(px(400.))
                    .pb(px(6.))
                    .text_color(cx.paint().on_surface_variant)
                    .says(lead),
            )
        })
}
/// The picture of an empty place: its icon on a card, before shapes in the palette's softer colors.
fn scene(icon: &str, cx: &App) -> Div {
    let paint = cx.paint();
    let soft = |color: Hsla, share: f32| over(color, share, paint.surface);
    let piece = |left: f32, top: f32, wide: f32, high: f32| {
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(wide))
            .h(px(high))
    };
    div()
        .relative()
        .flex_none()
        .w(px(136.))
        .h(px(104.))
        .child(
            piece(22., 6., 92., 92.)
                .rounded_full()
                .bg(soft(paint.primary_container, 0.55)),
        )
        .child(
            piece(106., 14., 18., 18.)
                .rounded_full()
                .bg(soft(paint.secondary_container, 1.)),
        )
        .child(
            piece(8., 60., 26., 26.)
                .rounded(px(8.))
                .bg(soft(paint.tertiary_container, 1.)),
        )
        .child(
            piece(108., 72., 12., 12.)
                .rounded(px(4.))
                .bg(soft(paint.warning_container, 1.)),
        )
        .child(
            piece(38., 22., 60., 60.)
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(16.))
                .bg(paint.card)
                .shadow(lifted())
                .child(
                    large(icon)
                        .size(px(30.))
                        .text_color(paint.on_primary_container),
                ),
        )
}

/// What could not be read, and a way to try again.
#[track_caller]
pub fn failed(
    error: &CallError,
    retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    // Several parts of a page can fail at once. Of buttons with one id only the first would hear a click.
    let place = ElementId::CodeLocation(*Location::caller());
    let icon = if *error == CallError::Offline {
        "cloud_off"
    } else {
        "error"
    };
    empty(icon, cx.problem(error), None, cx).child(
        small_button(place)
            .icon(glyph("refresh"))
            .label(cx.text("ui.retry"))
            .on_click(retry)
            .named("retry"),
    )
}

/// The place of what is being read: the bar that runs along its top, as everywhere in the workspace. It stands right
/// under what stays, such as a head, and a place that is there soon stays quiet.
pub fn waiting(_: &App) -> Div {
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .child(Bar::default())
        .named("waiting")
}
/// The same with the shapes of the first rows, for a list that is read.
pub fn waiting_rows(rows: usize) -> Div {
    waiting_in(rows, false)
}
/// The same in the list on the left, in its colors.
pub fn side_waiting_rows(rows: usize, _: &App) -> Div {
    waiting_in(rows, true)
}
fn waiting_in(rows: usize, on_side: bool) -> Div {
    div()
        .relative()
        .w_full()
        .px(px(16.))
        .py(px(18.))
        .child(Bar::on_side(on_side))
        .child(Shapes::new(rows, on_side))
        .named("waiting")
}

/// A long menu, as high as its window lets it be: one that ends sooner hides its last entries for nothing.
pub fn long_menu(menu: PopupMenu, window: &Window) -> PopupMenu {
    menu.max_h(window.viewport_size().height - px(24.))
        .scrollable(true)
}

/// An entry of a menu, with an icon and a name the tour finds. An empty icon leaves its place free, for the entries
/// beside others that have one: the words of a menu begin at one line.
pub fn menu_item(
    name: impl Into<SharedString>,
    icon: &'static str,
    label: impl Into<SharedString>,
) -> PopupMenuItem {
    let sign = if icon.is_empty() {
        Icon::empty()
    } else {
        symbol(icon)
    };
    menu_words(name, label).icon(sign.size(px(18.)))
}
/// One of several in a menu, of which the present one has a tick.
pub fn menu_choice(
    name: impl Into<SharedString>,
    label: impl Into<SharedString>,
    is_chosen: bool,
) -> PopupMenuItem {
    menu_words(name, label)
        .icon(check(is_chosen))
        .checked(is_chosen)
}
/// The tick of such an entry, or its place.
pub fn check(is_chosen: bool) -> Icon {
    let sign = if is_chosen {
        symbol("check")
    } else {
        Icon::empty()
    };
    sign.size(px(18.))
}
/// An entry that destroys something.
pub fn menu_danger(
    name: impl Into<SharedString>,
    icon: &'static str,
    label: impl Into<SharedString>,
    cx: &App,
) -> PopupMenuItem {
    let (name, label, error) = (name.into(), label.into(), cx.paint().error);
    let shown = label.clone();
    PopupMenuItem::element(move |_, _| {
        menu_line()
            .text_color(error)
            .says(shown.clone())
            .named(name.clone())
    })
    .accessibility_label(label)
    .icon(symbol(icon).size(px(18.)).text_color(error))
}
/// An entry of a menu where none has an icon.
pub fn menu_words(name: impl Into<SharedString>, label: impl Into<SharedString>) -> PopupMenuItem {
    let (name, label) = (name.into(), label.into());
    let shown = label.clone();
    PopupMenuItem::element(move |_, _| menu_line().says(shown.clone()).named(name.clone()))
        .accessibility_label(label)
}
/// What stands in an entry of a menu that shows more than its words. With what the component puts between two entries
/// they are 32 high, and 10 after their icon, as on the page.
pub fn menu_line() -> Div {
    row()
        .relative()
        .flex_1()
        .min_w_0()
        .min_h(px(30.))
        .ps(px(6.))
        .gap(px(10.))
}

/// Says that something was done. The same words again take the place of those that are there, as one setting after
/// another says that it is saved.
pub fn toast(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    Said::new(Kind::Done, text).say(window, cx);
}
/// Says that something was done, with a button that takes it back or leads on. It goes by itself after a while. What is
/// done next does not take it away: each stands for itself.
pub fn toast_with(
    text: impl Into<SharedString>,
    action: impl Into<SharedString>,
    then: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    Said::new(Kind::Done, text)
        .action(action, then)
        .say(window, cx);
}
/// Says why something is not done as it was asked.
pub fn toast_note(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    Said::new(Kind::Note, text).say(window, cx);
}
/// Says that something did not work, and why, until the person closes it. The same problem again takes the place of the
/// one that is there.
pub fn toast_problem(error: &CallError, window: &mut Window, cx: &mut App) {
    Said::new(Kind::Problem, cx.problem(error)).say(window, cx);
}

/// Asks before something that cannot be taken back, or reaches others. `danger` is for what destroys: then Enter does
/// not agree.
pub fn confirm(
    title: impl Into<SharedString>,
    lead: impl Into<SharedString>,
    action: impl Into<SharedString>,
    danger: bool,
    then: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let mut ask = Ask::new(title, action).width(440.);
    ask.danger = danger;
    ask.sure(lead, then, window, cx);
}

/// A dialog that asks for something: a title, what is asked, and a button that does it beside Cancel. Enter does it
/// too. The tour finds the buttons as `confirm` and `cancel`.
pub struct Ask {
    pub title: SharedString,
    pub action: SharedString,
    /// What its button says once more is known, as how many it reaches.
    says: Option<Says>,
    /// What the button beside its action says instead of "Cancel", as "Keep linked".
    keeps: Option<SharedString>,
    /// What stands before the word on its button, where the page has something there.
    pub icon: Option<&'static str>,
    pub width: f32,
    /// What it does destroys something.
    pub danger: bool,
    /// What it does reaches others, such as a decision: it waits for a click, as what destroys does.
    pub careful: bool,
    /// Its only button closes it.
    pub closes: bool,
    /// A second, quieter way on beside its action, as keeping a draft of what the action sends.
    also: Option<(SharedString, Rc<Agreed>)>,
    /// What stands before its buttons, as what deletes the thing that is changed here.
    aside: Option<Body>,
    /// Whether something written would be lost if it closed now.
    pub unsaved: Option<Unsaved>,
    /// Whether there is something to do yet. Until then the button waits.
    pub ready: Option<Ready>,
}
/// What a dialog is made of, whatever it asks: the dialog itself is then there once, and not for every question.
type Body = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type Agreed = dyn Fn(&mut Window, &mut App) -> bool;
type Then = Rc<dyn Fn(&mut Window, &mut App)>;
pub type Unsaved = Rc<dyn Fn(&App) -> bool>;
pub type Ready = Rc<dyn Fn(&App) -> bool>;
type Says = Box<dyn Fn(&App) -> SharedString>;
impl Ask {
    pub fn new(title: impl Into<SharedString>, action: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            action: action.into(),
            says: None,
            keeps: None,
            icon: None,
            width: 480.,
            danger: false,
            careful: false,
            closes: false,
            also: None,
            aside: None,
            unsaved: None,
            ready: None,
        }
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    /// The button says something else as what is written changes.
    pub fn says(mut self, says: impl Fn(&App) -> SharedString + 'static) -> Self {
        self.says = Some(Box::new(says));
        self
    }
    /// The way back says what stays as it is.
    pub fn keeps(mut self, words: impl Into<SharedString>) -> Self {
        self.keeps = Some(words.into());
        self
    }
    /// For what reaches others: Enter does not do it, and Cancel has the focus.
    pub fn careful(mut self) -> Self {
        self.careful = true;
        self
    }

    /// For what only shows something, or where each change holds at once: there is nothing to cancel.
    pub fn closes(mut self) -> Self {
        self.closes = true;
        self
    }

    /// Offers a second way on. `then` answers whether the dialog may close, as its action does.
    pub fn also(
        mut self,
        words: impl Into<SharedString>,
        then: impl Fn(&mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.also = Some((words.into(), Rc::new(then)));
        self
    }

    /// Puts something of its own before the buttons. What takes the room that is left stands apart from them.
    pub fn aside(mut self, draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.aside = Some(Box::new(draw));
        self
    }

    /// For a longer form: closing it asks first where `unsaved` says that something written would be lost.
    pub fn guard(mut self, unsaved: impl Fn(&App) -> bool + 'static) -> Self {
        self.unsaved = Some(Rc::new(unsaved));
        self
    }
    /// For what has to be found out or written first: until `ready` says so, the button cannot be pressed.
    pub fn ready(mut self, ready: impl Fn(&App) -> bool + 'static) -> Self {
        self.ready = Some(Rc::new(ready));
        self
    }
    /// Whether the dialog may close now. Where something would be lost it stays, and the question lies over it.
    fn leave(unsaved: Option<&Unsaved>, window: &mut Window, cx: &mut App) -> bool {
        if !unsaved.is_some_and(|unsaved| unsaved(cx)) {
            return true;
        }
        confirm(
            cx.text("ui.discard.title"),
            cx.text("ui.discard.lead"),
            cx.text("ui.discard"),
            true,
            |window, cx| window.close_dialog(cx),
            window,
            cx,
        );
        false
    }

    /// `body` draws what is asked, usually a view with fields. `then` answers whether the dialog may close.
    pub fn open(
        self,
        body: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
        then: impl Fn(&mut Window, &mut App) -> bool + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.show(Box::new(body), Rc::new(then), window, cx);
    }

    /// Asks whether something is to be done, and does it.
    pub fn sure(
        self,
        lead: impl Into<SharedString>,
        then: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (lead, then): (_, Then) = (lead.into(), Rc::new(then));
        self.open(
            move |_, _| div().says(lead.clone()).into_any_element(),
            move |window, cx| {
                // The dialog gives the focus back as it closes. What follows comes after it, and may put it elsewhere.
                let then = then.clone();
                window.defer(cx, move |window, cx| then(window, cx));
                true
            },
            window,
            cx,
        );
    }

    fn show(self, body: Body, then: Rc<Agreed>, window: &mut Window, cx: &mut App) {
        let cancel = self.keeps.clone().unwrap_or_else(|| cx.text("ui.cancel"));
        window.open_dialog(cx, move |dialog, window, cx| {
            let (entered, clicked) = (then.clone(), then.clone());
            let (left, escaped) = (self.unsaved.clone(), self.unsaved.clone());
            let ready = self.ready.as_ref().is_none_or(|ready| ready(cx));
            let says = self.says.as_ref().map(|says| says(cx));
            let agree = button("confirm")
                .label(says.unwrap_or_else(|| self.action.clone()))
                .when_some(self.icon, |agree, icon| agree.icon(glyph(icon)));
            let agree = if self.danger {
                agree.danger().disabled(!ready)
            } else {
                agree.primary().waits(!ready, cx)
            };
            let waits = self.danger || self.careful;
            // The first in the order of Tab has the focus: the action, unless it destroys.
            let cancel = (!self.closes).then(|| {
                bare(button("cancel"), cx)
                    .tab_index(if waits { 0 } else { 1 })
                    .label(cancel.clone())
                    .on_click(move |_, window, cx| {
                        if Self::leave(left.as_ref(), window, cx) {
                            window.close_dialog(cx);
                        }
                    })
                    .named("cancel")
            });
            let also = self.also.clone().map(|(words, then)| {
                bare(button("also"), cx)
                    .label(words)
                    .disabled(!ready)
                    .on_click(move |_, window, cx| {
                        if then(window, cx) {
                            window.close_dialog(cx);
                        }
                    })
                    .named("also")
            });
            let aside = self.aside.as_ref().map(|draw| draw(window, cx));
            framed(dialog, self.title.clone(), self.width)
                .child(body(window, cx))
                .footer(
                    row()
                        .w_full()
                        .justify_to_end()
                        .gap(px(8.))
                        .children(aside)
                        .children(cancel)
                        .children(also)
                        .child(agree.named("confirm").on_click(move |_, window, cx| {
                            if clicked(window, cx) {
                                window.close_dialog(cx);
                            }
                        })),
                )
                .leaves(move |window, cx| Self::leave(escaped.as_ref(), window, cx))
                .on_ok(move |_, window, cx| ready && !waits && entered(window, cx))
        });
    }
}

/// What every dialog has: its place, where it comes up without moving, its width, the room around what it shows, its
/// letters and its title. Enter belongs to the field it is pressed in: a dialog that does something on Enter says so
/// with `on_ok`, and no other closes on it. Once something in it was changed a press beside it leaves it open. A dialog
/// that decides itself when it may close says so with [`Keeps::leaves`].
pub fn framed(dialog: Dialog, title: impl IntoElement, width: f32) -> Dialog {
    dialog
        .centered()
        .entrance(DialogEntrance::Fade)
        .on_ok(|_, _, _| false)
        .leaves(|_, _| true)
        .w(px(width))
        .p(px(24.))
        .gap(px(20.))
        .text_size(px(14.))
        .line_height(px(20.))
        .close_button(false)
        .title(DialogHead(title.into_any_element()))
}
/// How much of a drawer its title takes with the line below, and how much its buttons with the edge below them, where it
/// has some. A little more than they do: where the body is higher than its room, the dialog scrolls and not the body.
const DRAWER_AROUND: f32 = 58.;
const DRAWER_FOOT: f32 = 55.;
/// What a drawer shows between its title and its buttons: all that is left of the window, and it scrolls. `id` is that
/// of the thing shown, so that another one begins at its top.
pub fn drawer_body(
    id: impl Into<ElementId>,
    has_foot: bool,
    body: impl IntoElement,
    window: &Window,
    cx: &App,
) -> Div {
    let foot = if has_foot { DRAWER_FOOT } else { 0. };
    let high = crate::frame::inner(window).size.height - px(DRAWER_AROUND + foot);
    div()
        .relative()
        .mx(px(-24.))
        .border_t_1()
        .border_color(cx.paint().outline_variant)
        .child(
            div()
                .id(id)
                .h(high)
                .px(px(24.))
                .py(px(20.))
                .overflow_y_scroll()
                // As high as it is, not as the room it is seen in: only so does it scroll.
                .flex()
                .flex_col()
                .child(div().flex_none().w_full().child(body)),
        )
}
/// A dialog that stands at the right edge from the top of the window to its bottom, with what it came from beside it.
pub fn drawer(
    dialog: Dialog,
    title: impl IntoElement,
    width: f32,
    window: &Window,
    cx: &App,
) -> Dialog {
    let room = crate::frame::inner(window).size;
    // A dialog keeps this much free around itself and stands in the middle. What it is moved by takes that back.
    let free = cx.theme().spacing_tokens().lg;
    let width = px(width).min(room.width - free * 2.);
    framed(dialog, title, f32::from(width))
        .ms((room.width - width) / 2.)
        .me(-free)
        .my(-free)
        .min_h(room.height)
        .rounded_none()
        .pt(px(4.))
        .pb_0()
        .gap(px(6.))
}
/// The title of a dialog and what closes it, with the page's measures. The component's own cross lies closer to the
/// corner and is called "Close" in every language.
#[derive(IntoElement)]
struct DialogHead(AnyElement);
impl RenderOnce for DialogHead {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let paint = cx.paint();
        let (label, hover, ink) = (cx.text("ui.close"), paint.state_hover, paint.on_surface);
        let ring = paint.focus_ring;
        let close = gpui_base::DialogClose::new().trigger(|button| {
            button
                .accessibility_label(label)
                // A dialog begins at what comes first in the order of Tab: at its field or its action, and not here.
                .tab_index(100)
                .flex()
                .items_center()
                .justify_center()
                .size(px(36.))
                .rounded(px(6.))
                .border_2()
                .border_color(gpui::transparent_black())
                .text_color(paint.on_surface_variant)
                .cursor_pointer()
                .hover(move |button| button.bg(hover).text_color(ink))
                .focus_visible(move |button| button.border_color(ring))
                .child(symbol("close").size(px(20.)))
        });
        row()
            // A long name of a thing takes a second line, and the head grows with it.
            .min_h(px(36.))
            .relative()
            .mb(px(4.))
            .gap(px(12.))
            .child(crate::written::Mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(20.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::BOLD)
                    .child(self.0),
            )
            .child(
                div()
                    .relative()
                    .flex_none()
                    .child(close)
                    .named("dialog-close"),
            )
    }
}

/// A line of a form or of details: what it is, and what it holds.
pub fn field(label: impl Into<SharedString>, value: impl IntoElement, cx: &App) -> Div {
    let label = quiet(label, cx).text_size(px(13.));
    column().gap(px(4.)).child(label).child(value)
}

/// A part of a page: what it is, what it means, and what it holds.
pub fn part(
    title: impl Into<SharedString>,
    lead: Option<SharedString>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    column()
        .gap(px(14.))
        .p(px(16.))
        .bg(paint.card)
        .border_1()
        .border_color(paint.card_outline)
        .rounded(px(8.))
        .child(
            column()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(15.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::BOLD)
                        .says(title.into()),
                )
                .children(lead.map(|lead| quiet(lead, cx))),
        )
        .child(body)
}

/// For what acts on a click and is no button, such as a line of a list: Tab reaches it, Enter and Space do what a click
/// does, and whoever comes by the keyboard sees a ring where they are.
/// It is a button to a screen reader, unless it said before what else it is. Its words are not read by themselves: it says
/// them in `.aria_label(…)`.
pub trait Pressed: StatefulInteractiveElement + Styled + Element {
    fn pressed(self, ring: Hsla) -> Self {
        let ring = BoxShadow::new(px(0.), px(0.), ring)
            .spread_radius(px(2.))
            .inset();
        let line = match self.a11y_role() {
            Some(_) => self,
            // Its name: who calls this gives it.
            None => self.role(Role::Button),
        };
        line.cursor_pointer()
            .tab_index(0)
            .focus_visible(|line| line.shadow(vec![ring]))
    }
}
impl<E: StatefulInteractiveElement + Styled + Element> Pressed for E {}

/// A small control that begins a line, such as a tick: named where it stands, and not over the whole line.
pub fn pointed(control: impl IntoElement, name: impl Into<String>) -> Div {
    row().child(div().relative().child(control).named(name))
}

/// The part of a pane that scrolls, with its content in the middle and no wider than `width`. Under the last line
/// stays room, so that a message in the corner never lies over its buttons.
pub fn pane(name: impl Into<String>, width: f32, content: Div) -> Div {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(
            div().size_full().overflow_y_scrollbar().child(
                content
                    .w_full()
                    .max_w(px(width))
                    .mx_auto()
                    .p(px(20.))
                    .pb(px(88.)),
            ),
        )
        .named(name)
}

/// A strip above the content that says something about all of it.
pub fn banner(icon: &str, text: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .flex_none()
        .gap(px(8.))
        .px(px(16.))
        .py(px(8.))
        .bg(paint.warning_container)
        .text_color(paint.on_warning_container)
        .child(symbol(icon).size(px(18.)))
        .child(div().min_w_0().says(text.into()))
}

/// A list of anything, for `children`.
pub type Parts = Vec<AnyElement>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language;
    use gpui::{Render, TestAppContext};

    struct Asks(Entity<InputState>);
    impl Render for Asks {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            input(&self.0, cx)
        }
    }

    #[gpui::test]
    fn a_field_asks_in_the_language_that_was_chosen_meanwhile(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            let look = crate::look::Look::parse("clear:light");
            look.expect("a palette and a mode").apply(cx);
            crate::speak(Language::Chinese, cx);
        });
        let (view, cx) = cx.add_window_view(|window, cx| {
            let hint = cx.text("ui.searchFiles");
            Asks(cx.new(|cx| InputState::new(window, cx).placeholder(hint)))
        });
        let shows = |cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            let state = view.read_with(cx, |view, _| view.0.clone());
            state.read_with(cx, |state, _| state.presentation().placeholder().clone())
        };
        assert_eq!(shows(cx), Language::Chinese.text("ui.searchFiles"));
        cx.update(|_, cx| {
            crate::speak(Language::English, cx);
            cx.refresh_windows();
        });
        assert_eq!(shows(cx), "Search files");
    }
}

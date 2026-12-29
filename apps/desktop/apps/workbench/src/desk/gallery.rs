//! Every widget there is, in every size it offers, drawn as it will stand on the desk with made-up content. The page's
//! side is `modules/workbench/client/desk/AddWidget.tsx`.

use super::{Desk, shape, size_name, state::Declared};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, Role, SharedString,
    Stateful, Window, div, prelude::*, px,
};
use gpui_component::{WindowExt, button::ButtonVariants, scroll::ScrollableElement};
use ows_ui::{
    Named, Paints, Sides, Words,
    desk::{Frame, Grid, Laid, Put, Size, Widget, card, mixed, scaled},
    parts::{Waits, button, column, framed, glyph, row, symbol},
};

const WIDTH: f32 = 760.;
/// How high the place is in which the widget is seen.
const STAGE: f32 = 320.;

/// A widget with made-up content. It is looked at, and nothing in it is pressed.
pub struct Sample {
    frame: Frame,
    laid: Box<dyn Laid>,
}
impl Sample {
    pub fn new(
        widget: &Widget,
        size: Size,
        grid: &Grid,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let frame = grid.frame(widget, size, true);
        Self {
            frame,
            laid: (widget.view)(frame, window, cx),
        }
    }
    /// Its card, with `glass` under what is on it. Everything of it is measured in `u`, for [`scaled`].
    pub fn draw(&self, glass: Option<AnyElement>, cx: &App) -> Div {
        let card = card(&self.frame, cx).children(glass);
        card.child(self.laid.view())
            .child(div().absolute().inset_0().block_mouse_except_scroll())
    }
}

struct Gallery {
    /// Its one widget is looked at in its sizes, and no other is offered.
    preview: bool,
    /// Those on the desk that have nothing to show now.
    empty: Vec<String>,
    known: Vec<(Declared, Widget)>,
    there: Vec<Put>,
    grid: Grid,
    chosen: usize,
    size: Size,
    sample: Sample,
}
impl Gallery {
    fn size_there(&self, at: usize) -> Option<Size> {
        size_there(&self.there, &self.known[at].0.id)
    }
    fn show(&mut self, at: usize, size: Size, window: &mut Window, cx: &mut Context<Self>) {
        (self.chosen, self.size) = (at, size);
        self.sample = Sample::new(&self.known[at].1, size, &self.grid, window, cx);
        cx.notify();
    }
    fn draw_widgets(
        &self,
        title: &str,
        general: bool,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let of = |(at, (declared, widget)): (usize, &(Declared, Widget))| {
            (declared.general == general).then_some((at, *widget))
        };
        let all: Vec<_> = self.known.iter().enumerate().filter_map(of).collect();
        if all.is_empty() {
            return None;
        }
        let choices: Vec<_> = all
            .into_iter()
            .map(|(at, widget)| {
                choice(widget.id, cx.text(widget.label), at == self.chosen, cx)
                    .child(symbol(widget.icon).size(px(18.)))
                    .says(cx.text(widget.label))
                    .children(self.size_there(at).map(|_| {
                        let is_empty = self.empty.iter().any(|id| id == widget.id);
                        let sign = if is_empty { "visibility_off" } else { "check" };
                        symbol(sign).size(px(16.))
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let size = this.size_there(at).unwrap_or(this.known[at].0.first);
                        this.show(at, size, window, cx);
                    }))
                    .named(format!("widget {}", widget.id))
            })
            .collect();
        Some(group(cx.text(title), choices, cx))
    }
}
fn size_there(there: &[Put], id: &str) -> Option<Size> {
    there.iter().find(|(one, _)| one == id).map(|one| one.1)
}

/// Choices under what they are for.
fn group(title: SharedString, choices: Vec<impl IntoElement>, cx: &App) -> Stateful<Div> {
    column()
        .id(title.clone())
        .role(Role::RadioGroup)
        .aria_label(title.clone())
        .min_w_0()
        .gap(px(6.))
        .child(legend(title, cx))
        .child(row().flex_wrap().gap(px(8.)).children(choices))
}
pub fn legend(title: SharedString, cx: &App) -> Div {
    div()
        .flex_none()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.paint().on_surface_variant)
        .says(title)
}
/// One of several, as a pill.
fn choice(
    id: &'static str,
    label: impl Into<SharedString>,
    chosen: bool,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    let (ground, ink) = if chosen {
        (paint.primary_container, paint.on_primary_container)
    } else {
        (paint.surface_tonal, paint.on_surface)
    };
    let hover = if chosen {
        ground
    } else {
        paint.surface_container
    };
    row()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(label)
        .aria_selected(chosen)
        .tab_index(0)
        .relative()
        .h(px(36.))
        .px(px(13.))
        .gap(px(8.))
        .rounded_full()
        .border_1()
        .border_color(gpui::transparent_black())
        .bg(ground)
        .text_color(ink)
        .cursor_pointer()
        .hover(move |pill| pill.bg(hover))
        .focus_visible(|pill| pill.border_color(paint.focus_ring))
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let (declared, widget) = &self.known[self.chosen];
        let (wide, high) = (self.sample.frame.width, self.sample.frame.height);
        let room = width(window) - 48.;
        let scale = ((room - 40.) / wide).min((STAGE - 40.) / high).min(1.);
        let given = [
            ("widget", cx.text(widget.label).into()),
            ("size", size_name(self.size, cx).into()),
        ];
        let stage = row()
            .id("stage")
            .role(Role::Image)
            .aria_label(cx.text_with("workbench.desk.sample", &given))
            .relative()
            .w_full()
            .h(px(STAGE))
            .justify_center()
            .overflow_hidden()
            .rounded(px(20.))
            .bg(mixed(paint.primary, 0.07, paint.surface_tonal))
            .child(scaled(scale, self.sample.draw(None, cx)))
            .named("stage");
        let sizes: Vec<_> = (declared.sizes.iter().copied())
            .map(|size| {
                let (at, chosen) = (self.chosen, size == self.size);
                let ink = if chosen {
                    paint.on_primary_container
                } else {
                    paint.on_surface
                };
                choice(size.name(), size_name(size, cx), chosen, cx)
                    .child(shape(size, self.grid.columns, ink))
                    .child(size_name(size, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.show(at, size, window, cx);
                    }))
                    .named(format!("size {}", size.name()))
            })
            .collect();
        let about = cx.text(widget.about);
        let sizes = group(cx.text("workbench.desk.sizes"), sizes, cx);
        let apps = self.draw_widgets("workbench.desk.apps", false, cx);
        let general = self.draw_widgets("workbench.desk.general", true, cx);
        column()
            .gap(px(16.))
            .children((!self.preview).then(|| {
                row()
                    .items_start()
                    .flex_wrap()
                    .gap_x(px(28.))
                    .gap_y(px(14.))
                    .children(apps)
                    .children(general)
            }))
            .child(stage)
            .child(sizes)
            .child(div().text_color(paint.on_surface_variant).says(about))
    }
}

fn width(window: &Window) -> f32 {
    WIDTH.min(f32::from(window.viewport_size().width) - 24.)
}

impl Desk {
    /// Offers every widget, and puts the chosen one on the desk. With `preview` it shows the sizes of that one alone.
    pub(super) fn ask_widget(
        &mut self,
        preview: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (known, there, grid) = (self.known(), self.order(), self.grid());
        if known.is_empty() {
            return;
        }
        ows_ui::said::done(window, cx);
        // The first that is not on the desk yet.
        let new = |(one, _): &(Declared, Widget)| size_there(&there, &one.id).is_none();
        let shown = preview.and_then(|id| known.iter().position(|(one, _)| one.id == id));
        let preview = shown.is_some();
        let chosen = shown.or_else(|| known.iter().position(new)).unwrap_or(0);
        let empty = there.iter().map(|(id, _)| id);
        let empty = empty.filter(|id| self.is_empty(id, cx)).cloned().collect();
        let (declared, widget) = &known[chosen];
        let size = size_there(&there, &declared.id).unwrap_or(declared.first);
        let sample = Sample::new(widget, size, &grid, window, cx);
        let gallery = cx.new(|_| Gallery {
            preview,
            empty,
            known,
            there,
            grid,
            chosen,
            size,
            sample,
        });
        let this = cx.entity();
        open(&gallery, this, window, cx);
    }
}
fn open(gallery: &Entity<Gallery>, desk: Entity<Desk>, window: &mut Window, cx: &mut App) {
    let shown = gallery.read(cx);
    let title = if shown.preview {
        let label = cx.text(shown.known[shown.chosen].1.label);
        let title = cx.text("workbench.desk.previewSizes");
        format!("{title} \u{b7} {label}").into()
    } else {
        cx.text("workbench.desk.add")
    };
    let gallery = gallery.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let shown = gallery.read(cx);
        let (there, size) = (shown.size_there(shown.chosen), shown.size);
        let id = shown.known[shown.chosen].0.id.clone();
        let is_empty = there.is_some() && shown.empty.contains(&id);
        let label = cx.text(shown.known[shown.chosen].1.label);
        let (gone, from) = (id.clone(), desk.clone());
        let (says, desk) = (
            match there {
                Some(now) if now == size && shown.preview => "workbench.desk.inUse",
                Some(now) if now == size => "workbench.desk.already",
                Some(_) => "workbench.desk.useSize",
                None => "workbench.desk.put",
            },
            desk.clone(),
        );
        let put = button("put")
            .primary()
            .label(cx.text(says))
            .waits(there == Some(size), cx)
            .on_click(move |_, window, cx| {
                window.close_dialog(cx);
                let (desk, id) = (desk.clone(), id.clone());
                // The dialog gives the focus back as it closes, and what is new takes it after that.
                window.defer(cx, move |window, cx| {
                    desk.update(cx, |desk, cx| desk.put(&id, size, window, cx));
                });
            });
        let most = f32::from(window.viewport_size().height) - 200.;
        framed(dialog, title.clone(), width(window))
            .child(
                div()
                    .id("gallery")
                    .max_h(px(most))
                    .overflow_y_scrollbar()
                    .child(gallery.clone()),
            )
            .footer(
                row()
                    .w_full()
                    .justify_to_end()
                    .gap(px(8.))
                    .when(is_empty, |foot| {
                        let says =
                            cx.text_with("workbench.desk.hidden", &[("widget", label.into())]);
                        let remove = button("take-off")
                            .ghost()
                            .icon(glyph("remove"))
                            .label(cx.text("workbench.desk.remove"))
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                let (desk, id) = (from.clone(), gone.clone());
                                window.defer(cx, move |window, cx| {
                                    desk.update(cx, |desk, cx| desk.remove(&id, window, cx));
                                });
                            });
                        foot.child(
                            div()
                                .flex_1()
                                .text_color(cx.paint().on_surface_variant)
                                .child(says)
                                .named("waits"),
                        )
                        .child(remove.named("take-off"))
                    })
                    .children((!is_empty || there != Some(size)).then(|| put.named("put"))),
            )
    });
}

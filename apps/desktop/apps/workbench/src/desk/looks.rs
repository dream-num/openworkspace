//! The desks to start from and what a desk can stand on, seen on a whole desk of made-up content before either is taken.
//! The page's side is `modules/workbench/client/desk/Looks.tsx`.

use super::{
    Desk,
    gallery::{Sample, legend},
    plain_card,
    scene::{self, BUILT, Glass, Picture, Scene, Scenes, Under},
    state::{CALM, Look, OWN, Own, Template, puts},
};
use gpui::{
    Animation, AnimationExt, App, AppContext, Bounds, Context, Div, Entity, IntoElement, Pixels,
    Render, Role, SharedString, Stateful, Subscription, Window, div, img, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants, scroll::ScrollableElement};
use ows_ui::{
    Loaded, Named, Paints, Words,
    desk::{Grid, Put, Spot, Widget, ground, place_all, scaled, u, widget},
    look::over,
    parts::{button, column, framed, measured, row, switch, symbol, waiting},
    pieces::app_symbol,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

const WIDTH: f32 = 1180.;
const HIGH: f32 = 640.;
/// How wide the list of templates is.
const LIST: f32 = 316.;
/// The page the desk is shown as.
const PAGE: f32 = 1236.;
/// The template that is no template: the desk as it is.
const MINE: &str = "mine";

/// What was decided. Without a template the widgets stay as they are.
pub struct Taken {
    pub template: Option<Template>,
    pub backdrop: String,
    pub own: Option<Own>,
    pub glass: bool,
}

pub struct Looks {
    desk: Entity<Desk>,
    now: Look,
    /// Those with something to show here, and of it only that.
    offers: Vec<(Template, Vec<Put>)>,
    present: Option<usize>,
    /// `None` is the desk as it is.
    chosen: Option<usize>,
    backdrop: String,
    own: Option<Own>,
    glass: bool,
    /// Why the picture that was picked cannot be taken: the end of a text's id.
    pub(super) refusal: Option<&'static str>,
    /// A picture is on its way to Drive.
    pub(super) sending: bool,
    scenes: Entity<Scenes>,
    under: Under,
    room: Bounds<Pixels>,
    frosted: Option<Glass>,
    samples: RefCell<HashMap<Put, Sample>>,
    _heard: Vec<Subscription>,
}

/// The arrangement as a small plan: every widget in its place, by its app's color and icon.
fn plan(widgets: &[Put], cx: &App) -> Div {
    const WIDE: f32 = 104.;
    const PAD: f32 = 5.;
    const GAP: f32 = 3.;
    const COLUMNS: usize = 6;
    let (spots, rows) = place_all(widgets, COLUMNS);
    let high = WIDE * rows as f32 * 11. / (COLUMNS as f32 * 20.);
    let across = (WIDE - 2. * PAD + GAP) / COLUMNS as f32;
    let down = (high - 2. * PAD + GAP) / rows.max(1) as f32;
    let ground_of = cx.paint();
    let tile = |(id, spot): (&str, &Spot)| {
        let widget = widget(id)?;
        let frame = grid().frame(&widget, ows_ui::desk::Size::Small, true);
        let icon = widget.icon.unwrap_or_else(|| app_symbol(widget.app));
        Some(
            row()
                .absolute()
                .left(px(PAD + spot.x as f32 * across))
                .top(px(PAD + spot.y as f32 * down))
                .w(px(spot.w as f32 * across - GAP))
                .h(px(spot.h as f32 * down - GAP))
                .justify_center()
                .overflow_hidden()
                .rounded(px(4.))
                .bg(if cx.global::<ows_ui::Look>().dark {
                    over(ground_of.on_surface, 0.12, ground_of.surface)
                } else {
                    ground_of.surface
                })
                .text_color(frame.tints(cx).ink)
                .child(symbol(icon).size(px(14.))),
        )
    };
    let tiles = widgets.iter().map(|(id, _)| id.as_str()).zip(&spots);
    div()
        .relative()
        .flex_none()
        .w(px(WIDE))
        .h(px(high))
        .rounded(px(8.))
        .bg(ground(cx))
        .children(tiles.filter_map(tile))
}
fn grid() -> Grid {
    Grid::of(PAGE)
}

impl Looks {
    pub(super) fn new(
        desk: Entity<Desk>,
        now: Look,
        templates: Vec<Template>,
        known: &[&'static str],
        scenes: Entity<Scenes>,
        cx: &mut Context<Self>,
    ) -> Self {
        let offers: Vec<_> = templates
            .into_iter()
            .filter_map(|template| {
                let mut widgets = puts(&template.widgets);
                // A widget whose app is off is not promised.
                widgets.retain(|(id, _)| known.contains(&id.as_str()));
                (!widgets.is_empty()).then_some((template, widgets))
            })
            .collect();
        let present = offers
            .iter()
            .position(|(_, widgets)| *widgets == now.widgets);
        // A picture that cannot be read any more is not offered: the desk looks clean, and so does its choice here.
        let lost = now.backdrop == OWN && now.own.is_none();
        let heard = vec![cx.observe(&scenes, |_, _, cx| cx.notify())];
        let mut this = Self {
            desk,
            backdrop: if lost {
                CALM.into()
            } else {
                now.backdrop.clone()
            },
            own: now.own.clone(),
            glass: now.glass,
            now,
            offers,
            present,
            chosen: present,
            refusal: None,
            sending: false,
            scenes,
            under: Under::default(),
            room: Bounds::default(),
            frosted: None,
            samples: RefCell::default(),
            _heard: heard,
        };
        this.look(cx);
        this
    }
    fn picture(&self) -> Option<Picture> {
        Picture::of(&self.backdrop, self.own.as_ref())
    }
    fn scene(&self, cx: &App) -> Option<Rc<Scene>> {
        self.scenes.read(cx).ready(&self.picture()?)
    }
    /// Reads the picture that is chosen, and the person's own, which is one to choose.
    fn look(&mut self, cx: &mut Context<Self>) {
        let wanted = [self.picture(), self.own.clone().map(Picture::Own)];
        self.scenes.update(cx, |scenes, cx| {
            for picture in wanted.iter().flatten() {
                scenes.load(picture, false, cx);
            }
        });
        cx.notify();
    }
    fn stand_on(&mut self, backdrop: &str, cx: &mut Context<Self>) {
        self.backdrop = backdrop.to_owned();
        self.refusal = None;
        self.look(cx);
    }
    /// A picture was picked, and is one the desk can stand on.
    pub(super) fn pick(&mut self, own: Own, cx: &mut Context<Self>) {
        self.own = Some(own);
        self.stand_on(OWN, cx);
    }
    fn widgets(&self) -> &[Put] {
        self.chosen
            .map_or(&self.now.widgets, |at| &self.offers[at].1)
    }
    /// Only another template takes the place of the desk: what is hidden while its app is off has no place in one.
    fn other(&self) -> Option<&Template> {
        let other = self.chosen.filter(|_| self.chosen != self.present);
        other.map(|at| &self.offers[at].0)
    }
    fn is_unchanged(&self) -> bool {
        let same_file = || {
            let file = |own: &Option<Own>| own.as_ref().map(|own| own.file.clone());
            file(&self.own) == file(&self.now.own)
        };
        self.backdrop == self.now.backdrop
            && (self.backdrop != OWN || same_file())
            && self.glass == self.now.glass
            && self.other().is_none()
    }
    fn may_take(&self, cx: &App) -> bool {
        !self.is_unchanged() && !self.sending && (self.backdrop != OWN || self.scene(cx).is_some())
    }

    fn draw_template(&self, at: Option<usize>, cx: &mut Context<Self>) -> Stateful<Div> {
        let paint = cx.paint();
        let chosen = self.chosen == at;
        let (id, name, about, widgets) = match at {
            Some(at) => {
                let (template, widgets) = &self.offers[at];
                let id = template.id.as_str();
                (
                    id,
                    template_text(template, "label", &template.label, cx),
                    template_text(template, "description", &template.description, cx),
                    widgets.as_slice(),
                )
            }
            None => (
                MINE,
                cx.text("workbench.desk.mine"),
                cx.text("workbench.desk.mineText"),
                self.now.widgets.as_slice(),
            ),
        };
        let hover = over(paint.on_surface, 0.06, paint.surface);
        row()
            .id(SharedString::from(id.to_owned()))
            .role(Role::RadioButton)
            .aria_label(format!("{name}. {about}"))
            .aria_selected(chosen)
            .tab_index(0)
            .relative()
            .flex_none()
            .gap(px(14.))
            .p(px(9.))
            .rounded(px(16.))
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .focus_visible(|line| line.border_color(paint.focus_ring))
            .when(chosen, |line| {
                line.bg(paint.primary_container)
                    .text_color(paint.on_primary_container)
            })
            .when(!chosen, |line| line.hover(|line| line.bg(hover)))
            .child(plan(widgets, cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .line_height(px(20.))
                            .font_weight(ows_ui::MEDIUM)
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .when(!chosen, |text| text.text_color(paint.on_surface_variant))
                            .child(about),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.chosen = at;
                cx.notify();
            }))
            .named(format!("template {id}"))
    }

    fn draw_scene(
        &mut self,
        scene: Option<&Rc<Scene>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        const PAD: f32 = 24.;
        let grid = grid();
        let glass = scene.filter(|_| self.glass).cloned();
        match glass {
            None => self.frosted = None,
            Some(scene) if (self.frosted.as_ref()).is_none_or(|glass| !glass.fits(&scene, cx)) => {
                self.frosted = Some(Glass::of(&scene, plain_card(cx), cx));
            }
            Some(_) => {}
        }
        let widgets = self.widgets().to_vec();
        let (spots, _) = place_all(&widgets, grid.columns);
        // Wide enough to be read, and cut at the foot like any page that goes on.
        let scale = ((f32::from(self.room.size.width) - 2. * PAD) / PAGE).clamp(0.1, 1.);
        let mut samples = self.samples.borrow_mut();
        let tiles: Vec<_> = (widgets.iter().zip(&spots))
            .filter_map(|(put, spot)| {
                let widget: Widget = widget(&put.0)?;
                let sample = samples
                    .entry(put.clone())
                    .or_insert_with(|| Sample::new(&widget, put.1, &grid, window, cx));
                let glass = (self.frosted.as_ref()).map(|glass| {
                    glass
                        .draw(&self.under, ows_ui::desk::round(false))
                        .into_any_element()
                });
                let [x, y, ..] = grid.bounds(*spot);
                let tile = sample.draw(glass, cx).absolute().left(u(x)).top(u(y));
                Some(tile)
            })
            .collect();
        let named = |(id, _): &Put| widget(id).map(|widget| cx.text(widget.label).to_string());
        let names: Vec<_> = widgets.iter().filter_map(named).collect();
        let label = match self.chosen {
            Some(at) => {
                let template = &self.offers[at].0;
                template_text(template, "label", &template.label, cx)
            }
            None => cx.text("workbench.desk.mine"),
        };
        let given = [
            ("template", label.into()),
            ("widgets", names.join(", ").into()),
        ];
        let label = cx.text_with("workbench.desk.preview", &given);
        let reads = self.backdrop == OWN
            && self
                .picture()
                .is_some_and(|own| matches!(self.scenes.read(cx).get(&own), Some(Loaded::Waiting)));
        let room = measured(
            |this: &mut Self, size, cx| {
                if this.room.size != size {
                    this.room.size = size;
                    cx.notify();
                }
            },
            cx,
        );
        let arrives =
            Animation::new(Duration::from_millis(320)).with_easing(gpui::ease_out_quint());
        let board = div()
            .absolute()
            .left(px(PAD))
            .top(px(PAD))
            .child(scaled(
                scale,
                div().relative().w(u(PAGE)).h(u(2000.)).children(tiles),
            ))
            .with_animation(
                SharedString::from(format!("arrives {:?}", self.chosen)),
                arrives,
                |board, way| board.opacity(way).mt(px(10. * (1. - way))),
            );
        div()
            .id("scene")
            .role(Role::Image)
            .aria_label(label)
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(24.))
            .bg(ground(cx))
            .child(room)
            .children(scene.map(|scene| scene::backdrop(scene, &self.under, false, 24., cx)))
            .children((self.room.size.width > px(0.)).then_some(board))
            .children((reads || self.sending).then(|| {
                div()
                    .absolute()
                    .inset_0()
                    .id("loads")
                    .aria_label(cx.text("workbench.desk.pictureLoading"))
                    .child(waiting(cx))
            }))
            .named("scene")
    }

    /// One of what a desk can stand on.
    fn draw_backdrop(&self, id: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let paint = cx.paint();
        let chosen = self.backdrop == id;
        let label = cx.text(&format!("workbench.backdrop.{id}"));
        let said = label.clone();
        let small = BUILT.iter().find(|built| built.id == id).map(|built| {
            img(built.small())
                .size_full()
                .rounded(px(12.))
                .object_fit(gpui::ObjectFit::Cover)
                .into_any_element()
        });
        let own = (id == OWN)
            .then(|| self.own.clone().map(Picture::Own))
            .flatten()
            .and_then(|own| self.scenes.read(cx).ready(&own))
            .map(|scene| {
                img(scene.whole())
                    .size_full()
                    .rounded(px(12.))
                    .object_fit(gpui::ObjectFit::Cover)
                    .into_any_element()
            });
        div()
            .id(id)
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_selected(chosen)
            .tooltip(move |window, cx| {
                gpui_component::tooltip::Tooltip::new(said.clone()).build(window, cx)
            })
            .tab_index(0)
            .relative()
            .flex_1()
            .min_w(px(64.))
            .max_w(px(104.))
            .h(px(58.))
            .rounded(px(12.))
            .bg(ground(cx))
            .cursor_pointer()
            .children(small)
            .children(own)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(paint.on_surface.opacity(0.1)),
            )
            .children(chosen.then(|| {
                div()
                    .absolute()
                    .inset(px(-4.))
                    .rounded(px(16.))
                    .border_2()
                    .border_color(paint.primary)
            }))
            .focus_visible(|tile| tile.border_2().border_color(paint.focus_ring))
            .on_click(cx.listener(move |this, _, _, cx| this.stand_on(id, cx)))
            .named(format!("backdrop {id}"))
    }
    fn draw_pick(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let paint = cx.paint();
        let label = cx.text("workbench.desk.pick");
        column()
            .id("pick")
            .role(Role::Button)
            .aria_label(label.clone())
            .tab_index(0)
            .relative()
            .flex_1()
            .min_w(px(64.))
            .max_w(px(104.))
            .h(px(58.))
            .px(px(4.))
            .items_center()
            .justify_center()
            .gap(px(2.))
            .rounded(px(12.))
            .border_1()
            .border_dashed()
            .border_color(paint.outline)
            .text_color(paint.on_surface_variant)
            .text_size(px(12.))
            .line_height(px(16.))
            .cursor_pointer()
            .hover(|tile| {
                tile.bg(paint.on_surface.opacity(0.06))
                    .text_color(paint.on_surface)
            })
            .focus_visible(|tile| tile.border_color(paint.focus_ring))
            .child(symbol("image").size(px(20.)))
            .child(label)
            .on_click(cx.listener(|this, _, window, cx| this.ask_picture(window, cx)))
            .named("pick")
    }
}

fn template_text(template: &Template, part: &str, own: &str, cx: &App) -> SharedString {
    let id = format!("workbench.template.{}.{part}", template.id);
    // One that is newer than this client says itself what it is.
    cx.language()
        .text_if(&id)
        .unwrap_or_else(|| own.to_owned().into())
}

impl Render for Looks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let scene = self.scene(cx);
        let failed = self.backdrop == OWN
            && self.picture().is_some_and(|own| {
                matches!(self.scenes.read(cx).get(&own), Some(Loaded::Failed(_)))
            });
        let problem = self.refusal.or(failed.then_some("unreadable"));
        let mine = self.present.is_none().then_some(None);
        let templates: Vec<_> = mine
            .into_iter()
            .chain((0..self.offers.len()).map(Some))
            .map(|at| self.draw_template(at, cx))
            .collect();
        let list = column()
            .id("templates")
            .role(Role::RadioGroup)
            .aria_label(cx.text("workbench.desk.templates"))
            .flex_none()
            .w(px(LIST))
            .h_full()
            .overflow_y_scrollbar()
            .child(
                column()
                    .pr(px(12.))
                    .gap(px(6.))
                    .child(legend(cx.text("workbench.desk.templates"), cx))
                    .children(templates),
            );
        let shown = self.draw_scene(scene.as_ref(), window, cx);
        let calm = self.draw_backdrop(CALM, cx);
        let own = self.own.is_some().then(|| self.draw_backdrop(OWN, cx));
        let pick = self.draw_pick(cx);
        let built: Vec<_> = (BUILT.iter())
            .map(|built| self.draw_backdrop(built.id, cx))
            .collect();
        let there = scene.is_some();
        let explains = if there { "glassText" } else { "glassNone" };
        let glass = row()
            .flex_none()
            .gap(px(12.))
            .child(
                div()
                    .relative()
                    .child(
                        switch("glass", cx)
                            .checked(self.glass && there)
                            .disabled(!there)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.glass = *on;
                                cx.notify();
                            })),
                    )
                    .named("glass"),
            )
            .child(
                column().child(cx.text("workbench.desk.glass")).child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(paint.on_surface_variant)
                        .child(cx.text(&format!("workbench.desk.{explains}"))),
                ),
            );
        row()
            .items_start()
            .gap(px(20.))
            .h(px(high(window)))
            .child(list)
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(px(12.))
                    .child(shown)
                    .child(
                        column()
                            .id("backdrops")
                            .role(Role::RadioGroup)
                            .aria_label(cx.text("workbench.desk.backdrop"))
                            .flex_none()
                            .gap(px(10.))
                            // The ring around the chosen one stands out of its place.
                            .px(px(4.))
                            .child(legend(cx.text("workbench.desk.backdrop"), cx))
                            .child(
                                row()
                                    .flex_wrap()
                                    .gap(px(10.))
                                    .child(calm)
                                    .children(own)
                                    .child(pick)
                                    .children(built),
                            ),
                    )
                    .children(problem.map(|problem| {
                        div()
                            .id("problem")
                            .role(Role::Alert)
                            .relative()
                            .flex_none()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(paint.error)
                            .child(cx.text(&format!("workbench.desk.{problem}")))
                            .named("picture-problem")
                    }))
                    .child(glass),
            )
    }
}

fn width(window: &Window) -> f32 {
    WIDTH.min(f32::from(window.viewport_size().width) - 32.)
}
fn high(window: &Window) -> f32 {
    HIGH.min(f32::from(window.viewport_size().height) - 220.)
        .max(320.)
}

impl Desk {
    /// Offers the templates and the backdrops, on a whole desk as it would look.
    pub(super) fn ask_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.state.ready() else {
            return;
        };
        ows_ui::said::done(window, cx);
        let now = Look {
            widgets: self.order(),
            ..state.look()
        };
        let known: Vec<_> = self.known().iter().map(|(_, widget)| widget.id).collect();
        let (desk, templates, scenes) = (cx.entity(), state.templates.clone(), self.scenes.clone());
        let looks = cx.new(|cx| Looks::new(desk.clone(), now, templates, &known, scenes, cx));
        let title = cx.text("workbench.desk.looks");
        window.open_dialog(cx, move |dialog, window, cx| {
            let shown = looks.read(cx);
            let (unchanged, may) = (shown.is_unchanged(), shown.may_take(cx));
            let says = if unchanged { "inUse" } else { "use" };
            let (taken, closed) = (looks.clone(), desk.clone());
            let agree = button("use")
                .primary()
                .label(cx.text(&format!("workbench.desk.{says}")))
                .disabled(!may)
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    let look = taken.read(cx);
                    let desk = look.desk.clone();
                    let look = Taken {
                        template: look.other().cloned(),
                        backdrop: look.backdrop.clone(),
                        own: look.own.clone(),
                        glass: look.glass,
                    };
                    window.defer(cx, move |window, cx| {
                        desk.update(cx, |desk, cx| desk.wear(look, window, cx));
                    });
                });
            framed(dialog, title.clone(), width(window))
                .child(looks.clone())
                .footer(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(px(12.))
                        .children(shown.other().map(|_| {
                            div()
                                .flex_1()
                                .text_color(cx.paint().on_surface_variant)
                                .child(cx.text("workbench.desk.replace"))
                                .named("replaces")
                        }))
                        .child(agree.named("use")),
                )
                // Only the one the desk stands on is still needed.
                .on_close(move |_, _, cx| closed.update(cx, |desk, cx| desk.keep_scene(cx)))
        });
    }
    fn keep_scene(&mut self, cx: &mut Context<Self>) {
        let state = self.state.ready();
        let picture = state.and_then(|state| Picture::of(&state.backdrop, state.own().as_ref()));
        self.scenes
            .update(cx, |scenes, _| scenes.only(picture.as_ref()));
    }

    /// A template takes the place of the whole arrangement. The first, on the clean ground, is what everyone starts with.
    /// A desk that only looks like it now may be without a widget the person removed, which its template leaves out while
    /// the app is off.
    pub(super) fn wear(&mut self, taken: Taken, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.state.ready() else {
            return;
        };
        let before = state.look();
        let widgets = taken.template.as_ref().map_or_else(
            || before.widgets.clone(),
            |template| puts(&template.widgets),
        );
        let first = state.templates.first().map(|first| puts(&first.widgets));
        let is_first = taken.template.is_some() && first.as_ref() == Some(&widgets);
        if is_first && taken.backdrop == CALM && taken.own.is_none() && taken.glass {
            self.reset(window, cx);
        } else {
            let look = Look {
                widgets,
                backdrop: taken.backdrop,
                own: taken.own,
                glass: taken.glass,
            };
            self.set(look, window, cx);
        }
        self.arrange_by_hand(false, window, cx);
        self.keep_scene(cx);
        let said = match &taken.template {
            Some(template) => {
                let name = template_text(template, "label", &template.label, cx);
                cx.text_with("workbench.desk.taken", &[("template", name.into())])
            }
            None => cx.text("workbench.desk.painted"),
        };
        self.done(said, before, None, window, cx);
    }
}

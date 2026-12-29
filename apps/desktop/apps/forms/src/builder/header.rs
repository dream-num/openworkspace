//! The picture over a form: `modules/forms/client/FormHeader.tsx` of the page. One of the page's illustrations, or a
//! copy of one's own, with the part of it that is seen.

use super::{
    Builder,
    media::{Source, Takes, busy_line, copy, sources},
};
use crate::{
    cover::{self, Asked, Cover},
    model::{Definition, Position, Theme},
    said,
    soft::{heading, pill, problem, soft},
    start::called,
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, Focusable, ImageSource, IntoElement,
    ObjectFit, Render, SharedString, Subscription, Window, div, img, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
    menu::DropdownMenu,
    slider::{Slider, SliderEvent, SliderState, SliderValue},
};
use ows_api::forms::TemplatesList;
use ows_client::Api;
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    fields::hint,
    look::over,
    parts::{
        Waits, button, column, framed, icon_button, input, large, menu_item, row, small_button,
        symbol,
    },
};

/// A template of the page, as far as the header and the colors go.
#[derive(Clone, Debug)]
pub(super) struct Look {
    pub id: String,
    pub name: SharedString,
    pub accent: String,
    pub ground: String,
}
impl Look {
    pub fn of(template: &serde_json::Value) -> Option<Self> {
        let text = |at: &str| template.pointer(at)?.as_str().map(str::to_owned);
        Some(Self {
            id: text("/id")?,
            name: text("/name").or_else(|| text("/title"))?.into(),
            accent: text("/theme/accentColor")?,
            ground: text("/theme/backgroundColor")?,
        })
    }
}

/// The theme without a picture.
pub(super) fn without(theme: &Theme) -> Theme {
    Theme {
        header_artwork: Some(None),
        header_image_data: Some(None),
        header_position: Some(None),
        header_image_url: Some(String::new()),
        ..theme.clone()
    }
}
/// Whether the form has a picture that can be shown.
pub(super) fn has_art(theme: &Theme) -> bool {
    let data = theme.header_image_data.as_ref().and_then(Option::as_deref);
    let built = theme.header_artwork.as_ref().and_then(Option::as_deref);
    theme.header_image_url.as_deref().is_some_and(said::safe)
        || data.is_some_and(said::carried)
        || built.is_some_and(|name| cover::picture(name).is_some())
}
/// The picture has an address outside, which only the page over the form shows.
fn is_outside(theme: &Theme) -> bool {
    theme
        .header_image_url
        .as_ref()
        .is_some_and(|url| !url.is_empty())
}

struct Header {
    /// The form with the theme as it would be.
    form: Definition,
    /// Whether there was a picture before.
    had: bool,
    /// Something else was chosen.
    is_new: bool,
    looks: Vec<Look>,
    /// The field for an address, while it is open.
    url: Option<(Entity<InputState>, Subscription)>,
    across: Entity<SliderState>,
    down: Entity<SliderState>,
    busy: bool,
    failed: bool,
    _heard: [Subscription; 2],
}
impl Header {
    fn new(form: Definition, cx: &mut Context<Self>) -> Self {
        // For the names of the illustrations, in the page's order.
        cx.call::<TemplatesList>(Default::default(), |this, answer, cx| {
            if let Ok(answer) = answer {
                this.looks = answer.templates.iter().filter_map(Look::of).collect();
                cx.notify();
            }
        });
        let place = form.theme.header_position.clone().flatten();
        let (x, y) = place.map_or((50., 50.), |place| (place.x as f32, place.y as f32));
        let mut slider = |at: f32| {
            cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(at)
            })
        };
        let (across, down) = (slider(x), slider(y));
        let moved = |this: &mut Self,
                     _: Entity<SliderState>,
                     event: &SliderEvent,
                     cx: &mut Context<Self>| {
            if let SliderEvent::Change(_) = event {
                this.place(cx);
            }
        };
        let heard = [cx.subscribe(&across, moved), cx.subscribe(&down, moved)];
        Self {
            had: has_art(&form.theme),
            form,
            is_new: false,
            looks: vec![],
            url: None,
            across,
            down,
            busy: false,
            failed: false,
            _heard: heard,
        }
    }
    fn place(&mut self, cx: &mut Context<Self>) {
        let at = |slider: &Entity<SliderState>| match slider.read(cx).value() {
            SliderValue::Single(at) => f64::from(at),
            SliderValue::Range(at, _) => f64::from(at),
        };
        let place = Position {
            x: at(&self.across),
            y: at(&self.down),
            ..Position::default()
        };
        self.form.theme.header_position = Some(Some(place));
        self.is_new = true;
        cx.notify();
    }
    fn center(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for slider in [&self.across, &self.down] {
            slider.update(cx, |slider, cx| slider.set_value(50., window, cx));
        }
        self.form.theme.header_position = Some(None);
        self.is_new = true;
        cx.notify();
    }
    fn choose(
        &mut self,
        built: Option<String>,
        data: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.center(window, cx);
        let theme = &mut self.form.theme;
        theme.header_artwork = Some(built);
        theme.header_image_data = Some(data);
        theme.header_image_url = Some(String::new());
        self.url = None;
        self.failed = false;
        cx.notify();
    }
    fn open_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.url.is_none() {
            let now = self.form.theme.header_image_url.clone().unwrap_or_default();
            let hint = cx.text("forms.builder.headerImagePlaceholder");
            let field = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(hint)
                    .default_value(now)
            });
            let heard = cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
                InputEvent::Change => {
                    this.failed = false;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.fetch(window, cx),
                _ => {}
            });
            self.url = Some((field, heard));
            self.failed = false;
        }
        // The menu gives the focus back as it closes.
        if let Some((field, _)) = &self.url {
            let field = field.focus_handle(cx);
            window.defer(cx, move |window, cx| field.focus(window, cx));
        }
        cx.notify();
    }
    fn address(&self, cx: &App) -> String {
        let field = self.url.as_ref().map(|(field, _)| field.read(cx).value());
        field.unwrap_or_default().trim().to_owned()
    }
    fn fetch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let address = self.address(cx);
        if !self.busy && said::safe(&address) {
            self.take(Source::Address(address), window, cx);
        }
    }
    fn is_ready(&self, cx: &App) -> bool {
        self.is_new && !self.busy && !self.failed && self.address(cx).is_empty()
    }

    fn draw_previews(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let theme = &self.form.theme;
        let heading = |text: &str| heading(cx.text(text), 14.).mb(px(8.));
        let empty = || {
            div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .aspect_ratio(3.)
                .rounded(px(12.))
                .bg(paint.surface)
                .text_color(paint.on_surface_variant)
                .child(large("image").size(px(24.)))
                .into_any_element()
        };
        let respondent = heading("forms.header.respondent");
        let thumbnail = heading("forms.header.thumbnail");
        let accent = said::accent(theme);
        let data = theme.header_image_data.as_ref().and_then(Option::as_deref);
        let built = theme.header_artwork.as_ref().and_then(Option::as_deref);
        let picture = data
            .and_then(|data| said::fetched(Some(data), None, window, cx))
            .or_else(|| built.and_then(cover::picture));
        let asks = self.form.questions.iter().take(2);
        let asks = asks.filter_map(|one| {
            let one = serde_json::to_value(one).ok()?;
            Asked::of(&one, |_, words| words.to_owned().into())
        });
        let cover = Cover {
            title: self.form.title.clone().into(),
            accent,
            ground: over(accent, 0.12, gpui::white()),
            picture,
            asks: asks.collect(),
        };
        let art = said::header(theme, window, cx).unwrap_or_else(empty);
        // Both are as high: one three times as wide as high, the other four thirds.
        const WIDE: f32 = 552. - 12.;
        row()
            .items_start()
            .gap(px(12.))
            .child(column().w(px(WIDE * 9. / 13.)).child(respondent).child(art))
            .child(
                column().w(px(WIDE * 4. / 13.)).child(thumbnail).child(
                    div()
                        .h(px(WIDE * 3. / 13.))
                        .rounded(px(12.))
                        .overflow_hidden()
                        .child(cover.draw(WIDE * 4. / 13.).rounded(px(12.))),
                ),
            )
    }
    /// What of a picture of one's own is seen, where it is not as wide as the place.
    fn draw_place(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let theme = &self.form.theme;
        let data = theme.header_image_data.as_ref().and_then(Option::as_deref);
        let data = data.filter(|_| !is_outside(theme))?;
        let image = said::fetched(Some(data), None, window, cx)?;
        let size = image.use_render_image(window, cx)?.size(0);
        let ratio = i32::from(size.width) as f32 / i32::from(size.height).max(1) as f32;
        let line =
            |slider: &Entity<SliderState>, name: &'static str, texts: [&str; 3], cx: &App| {
                let [label, least, most] =
                    texts.map(|text| cx.text(&format!("forms.header.{text}")));
                row()
                    .gap(px(8.))
                    .child(least)
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .child(Slider::new(slider).horizontal().accessibility_label(label))
                            .named(name),
                    )
                    .child(most)
            };
        let across =
            (ratio > 3.).then(|| line(&self.across, "across", ["horizontal", "left", "right"], cx));
        let down =
            (ratio < 3.2).then(|| line(&self.down, "down", ["vertical", "top", "bottom"], cx));
        let place = theme.header_position.clone().flatten();
        let centred = place.is_none_or(|place| place.x == 50. && place.y == 50.);
        let center = small_button("center")
            .ghost()
            .label(cx.text("forms.header.center"))
            .disabled(centred)
            .on_click(cx.listener(|this, _, window, cx| this.center(window, cx)));
        Some(
            row()
                .gap(px(12.))
                .child(
                    column()
                        .flex_1()
                        .gap(px(8.))
                        .children(across)
                        .children(down),
                )
                .child(div().relative().child(center).named("center")),
        )
    }
    fn draw_url(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (field, _) = self.url.as_ref()?;
        let address = self.address(cx);
        let wrong = !address.is_empty() && !said::safe(&address);
        let label = cx.text("forms.builder.headerImageLabel");
        let shows = soft(button("preview"), cx)
            .rounded_full()
            .label(cx.text("forms.action.preview"))
            .disabled(self.busy || wrong || address.is_empty())
            .on_click(cx.listener(|this, _, window, cx| this.fetch(window, cx)));
        let close = icon_button("close-url", "close", cx.text("forms.header.closeUrl"))
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.url = None;
                this.failed = false;
                cx.notify();
            }));
        let line = row()
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .child(
                        soft(input(field, cx), cx)
                            .aria_label(label)
                            .disabled(self.busy),
                    )
                    .named("header-url"),
            )
            .child(div().relative().child(shows).named("header-preview"))
            .child(close);
        let wrong = wrong.then(|| problem(cx.text("forms.builder.invalidUrl"), cx));
        Some(column().gap(px(8.)).child(line).children(wrong))
    }
    fn draw_gallery(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let theme = &self.form.theme;
        let own = theme.header_artwork.as_ref().and_then(Option::as_deref);
        let own = own.filter(|_| {
            !is_outside(theme) && theme.header_image_data.iter().flatten().next().is_none()
        });
        let known = self
            .looks
            .iter()
            .map(|look| (look.id.clone(), called(&look.id, &look.name, cx)));
        let mut all: Vec<_> = known.collect();
        if all.is_empty() {
            all.extend(cover::names().map(|name| (name.to_owned(), SharedString::default())));
        }
        let tiles = all.into_iter().filter_map(|(id, name)| {
            let picture = cover::picture(&id)?;
            let is_own = own == Some(id.as_str());
            let check = is_own.then(|| {
                div()
                    .absolute()
                    .ends_at(px(4.))
                    .bottom(px(4.))
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(paint.primary)
                    .text_color(paint.on_primary)
                    .child(symbol("check").size(px(16.)))
            });
            let of = id.clone();
            let tile = div()
                .id(SharedString::from(format!("art {id}")))
                .relative()
                .w_full()
                .aspect_ratio(3.)
                .rounded(px(8.))
                .overflow_hidden()
                .border_2()
                .border_color(if is_own {
                    paint.primary
                } else {
                    gpui::transparent_black()
                })
                .hover(|tile| tile.border_color(paint.primary))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(name)
                .tab_index(0)
                .focus_visible(|tile| tile.border_color(paint.focus_ring))
                .child(
                    img(ImageSource::Image(picture))
                        .size_full()
                        // What a box cuts off is square, so the picture has corners of its own.
                        .rounded(px(6.))
                        .object_fit(ObjectFit::Cover),
                )
                .children(check)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !this.busy {
                        this.choose(Some(of.clone()), None, window, cx);
                    }
                }))
                .named(format!("art {id}"));
            Some(div().relative().w(px(178.)).child(tile))
        });
        let tiles: Vec<_> = tiles.collect();
        let high = window.viewport_size().height * 0.3;
        div()
            .id("gallery")
            .max_h(high)
            .overflow_y_scroll()
            .child(row().flex_wrap().gap(px(8.)).children(tiles))
            .into_any_element()
    }
}
impl Takes for Header {
    fn take(&mut self, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        (self.busy, self.failed) = (true, false);
        let work = move |api: Api| copy(source, &api);
        cx.work_in(window, work, |this, copy, window, cx| {
            this.busy = false;
            this.failed = copy.is_none();
            if copy.is_some() {
                this.choose(None, copy, window, cx);
            }
            cx.notify();
        });
        cx.notify();
    }
}
impl Render for Header {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.form.theme;
        let own = theme.header_image_data.iter().flatten().next().is_some();
        let about = match (is_outside(theme), own) {
            (true, _) => "forms.header.external",
            (_, true) => "forms.header.crop",
            _ => "forms.header.hint",
        };
        let view = cx.entity();
        let busy = self.busy;
        let more = icon_button("more-sources", "more_vert", cx.text("forms.builder.more"))
            .dropdown_menu(move |menu, _, cx| {
                let view = view.clone();
                let item = menu_item("by-url", "link", cx.text("forms.header.byUrl"));
                menu.item(item.disabled(busy).on_click(move |_, window, cx| {
                    view.update(cx, |this, cx| this.open_url(window, cx));
                }))
            });
        let sources = sources("forms.header.title", self.busy, cx);
        let failed = self.failed.then(|| {
            cx.text(match self.address(cx).is_empty() {
                true => "forms.media.failed",
                false => "forms.header.urlFailed",
            })
        });
        column()
            .gap(px(10.))
            .child(self.draw_previews(window, cx))
            .children(self.draw_place(window, cx))
            .child(hint(cx.text(about), cx))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(sources)
                    .child(div().relative().child(more).named("more-sources")),
            )
            .children(self.draw_url(cx))
            .children(self.busy.then(|| busy_line(cx)))
            .children(failed.map(|words| problem(words, cx)))
            .child(heading(cx.text("forms.header.gallery"), 14.))
            .child(self.draw_gallery(window, cx))
    }
}

impl Builder {
    pub(super) fn ask_header(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut form = self.held.read(cx).form.clone();
        if !self.draft.title.trim().is_empty() {
            form.title = self.draft.title.clone();
        }
        form.theme = self.draft.theme.clone();
        form.questions = self.draft.questions.clone();
        let header = cx.new(|cx| Header::new(form, cx));
        let (view, title) = (cx.entity(), cx.text("forms.header.title"));
        window.open_dialog(cx, move |dialog, _, cx| {
            let of = header.read(cx);
            let (had, ready) = (of.had, of.is_ready(cx));
            let (takes, removes, header_of) = (view.clone(), view.clone(), header.clone());
            let remove = had.then(|| {
                let label = cx.text("forms.builder.removeArt");
                icon_button("remove-header", "delete", label)
                    .text_color(cx.paint().error)
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        removes.update(cx, |this, cx| this.remove_header(window, cx));
                    })
                    .named("remove-header")
            });
            let cancel = button("cancel")
                .ghost()
                .label(cx.text("forms.fields.cancel"))
                .on_click(|_, window, cx| window.close_dialog(cx))
                .named("cancel");
            let apply = pill(button("confirm").primary())
                .label(cx.text("forms.header.apply"))
                .waits(!ready, cx)
                .on_click(move |_, window, cx| {
                    let theme = header_of.read(cx).form.theme.clone();
                    window.close_dialog(cx);
                    takes.update(cx, |this, cx| this.set_theme(theme, window, cx));
                })
                .named("confirm");
            framed(dialog, title.clone(), 600.)
                .child(header.clone())
                .footer(
                    row()
                        .relative()
                        .w_full()
                        .gap(px(8.))
                        .children(remove)
                        .child(div().flex_1())
                        .child(cancel)
                        .child(apply),
                )
        });
    }
    pub(super) fn remove_header(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = without(&self.draft.theme);
        self.set_theme(theme, window, cx);
    }
    /// Takes the theme of a dialog or of the panel. The texts of the head stay as they are written now.
    pub(super) fn set_theme(&mut self, theme: Theme, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |draft| {
            let header = draft.theme.header.take();
            draft.theme = Theme { header, ..theme };
        });
    }
}

//! A picture or a text file as large as the window allows, with what can be done with it.

use crate::{
    capture::draw::{self, From, MOST_READ},
    card::route_of,
    composer::Latest,
    resource,
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, Image, ImageSource, Img,
    IntoElement, KeyDownEvent, ObjectFit, ParentElement, Pixels, Point, Render, ScrollHandle,
    SharedString, Size, Styled, Window, div, img, point, prelude::*, px, uniform_list,
};
use gpui_component::{ActiveTheme, Disableable, WindowExt};
use ows_client::transfer;
use ows_ui::{
    Answer, CallError, Calls, Loaded, Named, Sides, Words,
    capture::capture,
    open,
    parts::{empty, failed, icon_button, quiet, row, waiting},
    picture::{drawn, picture},
};
use std::{fs, io::Read, path::Path, sync::Arc};

const STEP: f32 = 0.5;
const LEAST: f32 = 0.5;
const MOST: f32 = 5.;
/// How far an arrow moves a picture that is larger than its place.
const PACE: f32 = 40.;
/// How much of a text file is shown.
const TEXT: u64 = 2 * 1024 * 1024;
/// What a line shows at the most. Nobody reads further, and drawing it would take long.
const LETTERS: usize = 2000;

/// Whether a file can be shown here.
pub fn shows(name: &str, media_type: Option<&str>) -> bool {
    let kind = media_type.or_else(|| transfer::media_type(name));
    kind.is_some_and(|kind| kind.starts_with("image/") || is_text(kind))
}
fn is_text(kind: &str) -> bool {
    kind.starts_with("text/") || matches!(kind, "application/json" | "application/xml")
}

/// Shows an uploaded file, or one of this computer that waits for its message, over everything else.
pub fn show(
    from: From,
    name: SharedString,
    media_type: Option<&str>,
    window: &mut Window,
    cx: &mut App,
) {
    let kind = media_type.or_else(|| transfer::media_type(&name));
    let text = kind.is_some_and(is_text);
    let view = cx.new(|cx| Viewer::new(from, name, text, window, cx));
    let size = ows_ui::frame::inner(window).size;
    let focus = view.read(cx).focus.clone();
    ows_ui::said::done(window, cx);
    window.open_dialog(cx, move |dialog, _, cx| {
        let head = view.update(cx, Viewer::head);
        dialog
            .w(size.width * 0.86)
            .on_ok(|_, _, _| false)
            .title(head)
            .child(view.clone())
    });
    window.focus(&focus, cx);
}

struct Lines {
    all: Vec<SharedString>,
    /// The file goes on behind them.
    cut: bool,
}

struct Viewer {
    from: From,
    name: SharedString,
    /// A picture of this computer, as soon as it was read. None where it is none.
    here: Loaded<Option<Arc<Image>>>,
    /// The lines of a text file. A picture has none.
    lines: Option<Loaded<Lines>>,
    zoom: f32,
    stage: Size<Pixels>,
    scroll: ScrollHandle,
    /// Where the picture was taken hold of, to move it.
    held: Option<Point<Pixels>>,
    focus: FocusHandle,
}
impl Viewer {
    fn new(
        from: From,
        name: SharedString,
        text: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let whole = ows_ui::frame::inner(window).size;
        let mut this = Self {
            from,
            name,
            here: Loaded::Waiting,
            lines: text.then_some(Loaded::Waiting),
            zoom: 1.,
            stage: Size {
                width: whole.width * 0.86 - px(48.),
                height: whole.height * 0.68,
            },
            scroll: ScrollHandle::new(),
            held: None,
            focus: cx.focus_handle(),
        };
        if text {
            this.read(cx);
        } else if let From::Computer(path) = &this.from {
            let (path, system) = (path.clone(), capture(cx));
            let read = move |_| {
                let kind = transfer::media_type(&path.to_string_lossy()).unwrap_or_default();
                let length = path.metadata().ok()?.len();
                let bytes = (length <= MOST_READ).then(|| fs::read(&path).ok())??;
                drawn(kind, bytes, system.as_deref()).map(Arc::new)
            };
            cx.work(read, |this: &mut Self, picture, cx| {
                this.here = Loaded::Ready(picture);
                cx.notify();
            });
        }
        this
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let from = self.from.clone();
        cx.work(
            move |api| match from {
                From::Workspace(id) => {
                    let (_, content) = api.open(&transfer::content_of(&id))?;
                    text_of(content, &id)
                }
                From::Computer(path) => text_here(&path),
            },
            |this, answer, cx| {
                this.lines = Some(match answer {
                    Ok(lines) => Loaded::Ready(lines),
                    Err(error) => Loaded::Failed(error),
                });
                cx.notify();
            },
        );
    }
    fn zoom(&mut self, to: f32, cx: &mut Context<Self>) {
        let to = to.clamp(LEAST, MOST);
        // What is in the middle stays there.
        let middle = point(self.stage.width * 0.5, self.stage.height * 0.5);
        let from = self.scroll.offset() - middle;
        let ratio = to / self.zoom;
        self.scroll
            .set_offset(point(from.x * ratio, from.y * ratio) + middle);
        self.zoom = to;
        cx.notify();
    }

    /// Moves a picture that is larger than its place, no further than its edges.
    fn move_to(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        let most = self.scroll.max_offset();
        let to = point(to.x.clamp(-most.x, px(0.)), to.y.clamp(-most.y, px(0.)));
        self.scroll.set_offset(to);
        cx.notify();
    }

    fn head(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let button = |name: &'static str,
                      icon: &str,
                      label: &str,
                      off: bool,
                      to: f32,
                      cx: &mut Context<Self>| {
            icon_button(name, icon, cx.text(label))
                .disabled(off)
                .on_click(cx.listener(move |this, _, _, cx| this.zoom(to, cx)))
                .named(name)
        };
        let now = self.zoom;
        let zoom = self.lines.is_none().then(|| {
            let percent = SharedString::from(format!("{}%", (now * 100.).round()));
            row()
                .child(button(
                    "zoom-out",
                    "zoom_out",
                    "chat.media.zoomOut",
                    now <= LEAST,
                    now - STEP,
                    cx,
                ))
                .child(
                    quiet(percent.clone(), cx)
                        .relative()
                        .named(format!("zoom {percent}")),
                )
                .child(button(
                    "zoom-in",
                    "zoom_in",
                    "chat.media.zoomIn",
                    now >= MOST,
                    now + STEP,
                    cx,
                ))
                .child(button(
                    "zoom-reset",
                    "fit_screen",
                    "chat.media.reset",
                    now == 1.,
                    1.,
                    cx,
                ))
        });
        let there = match &self.from {
            From::Workspace(id) => Some(self.in_drive(&id.clone(), cx)),
            From::Computer(_) => None,
        };
        row()
            .gap(px(4.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .me(px(8.))
                    .child(ows_ui::cut::cut(self.name.clone())),
            )
            .children(zoom)
            .children(there)
            .into_any_element()
    }
    /// What can be done with a file that Drive has: draw on a copy, save it, and open it there.
    fn in_drive(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let (own, name) = (id.to_owned(), self.name.clone());
        let save = icon_button("save-picture", "download", cx.text("chat.media.download"));
        let save = save.on_click(move |_, window, cx| crate::card::save(&own, &name, window, cx));
        let route = route_of(id, "upload");
        let there = icon_button(
            "picture-in-drive",
            "open_in_new",
            cx.text("chat.media.openInDrive"),
        );
        let there = there.on_click(move |_, window, cx| {
            window.close_dialog(cx);
            open(route.clone(), window, cx);
        });
        let draws = self.lines.is_none() && draw::is_picture(&self.name);
        let draw = Latest::of(cx).filter(|_| draws && capture(cx).is_some());
        let draw = draw.map(|composer| {
            let given = [("name", (&*self.name).into())];
            let words = cx.text_with("chat.capture.editPicture", &given);
            let (id, name) = (id.to_owned(), self.name.clone());
            let button = icon_button("draw-on-picture", "crop", words);
            let button = button.on_click(move |_, window, cx| {
                window.close_dialog(cx);
                draw::draw_on_copy(&id, &name, &composer, window, cx);
            });
            button.named("draw-on-picture")
        });
        row()
            .gap(px(4.))
            .children(draw)
            .child(save.named("save-picture"))
            .child(there.named("picture-in-drive"))
            .into_any_element()
    }
    fn picture(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let drawn = |window: &mut Window, cx: &mut App| -> Option<Img> {
            match (&self.from, &self.here) {
                (From::Workspace(id), _) => picture(&transfer::content_of(id), window, cx),
                (_, Loaded::Ready(Some(here))) => Some(img(ImageSource::Image(here.clone()))),
                _ => None,
            }
        };
        let Some(shown) = drawn(window, cx) else {
            if matches!(self.here, Loaded::Ready(None)) {
                let words = cx.text("chat.media.noPreview");
                return empty("image", words, None, cx).into_any_element();
            }
            return waiting(cx).into_any_element();
        };
        let stage = self.stage;
        // It is shown as large as it is, and made smaller where the window is smaller.
        let own = drawn(window, cx).and_then(|drawn| resource::size_of_drawn(drawn, window, cx));
        let (wide, high) = own.unwrap_or((f32::from(stage.width), f32::from(stage.height)));
        let fits = (stage.width / px(wide))
            .min(stage.height / px(high))
            .min(1.);
        let size = |own: f32| px(own * fits * self.zoom);
        let shown = shown.w(size(wide)).h(size(high)).flex_none();
        let place = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(size(wide).max(stage.width))
            .h(size(high).max(stage.height));
        div()
            .id("picture-stage")
            .size_full()
            .overflow_scroll()
            .track_scroll(&self.scroll)
            // The wheel makes a picture larger, as on the page. With Shift it moves it.
            .on_scroll(cx.listener(|this, event: &gpui::ScrollEvent, window, cx| {
                let by = event.delta.pixel_delta(window.line_height()).y;
                if event.modifiers.shift || by == px(0.) {
                    return;
                }
                cx.stop_propagation();
                let step = (f32::from(by) / 200.).clamp(-STEP / 2., STEP / 2.);
                this.zoom(this.zoom + step, cx);
            }))
            .on_pinch(cx.listener(|this, event: &gpui::PinchEvent, _, cx| {
                this.zoom(this.zoom * (1. + event.delta), cx);
            }))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, _| {
                    this.held = Some(event.position - this.scroll.offset());
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                let Some(held) = this.held.filter(|_| event.dragging()) else {
                    this.held = None;
                    return;
                };
                this.move_to(event.position - held, cx);
            }))
            .child(place.child(shown.object_fit(ObjectFit::Contain)))
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    this.zoom(if this.zoom == 1. { 2. } else { 1. }, cx);
                }
            }))
            .into_any_element()
    }
    fn text(&self, lines: &Loaded<Lines>, cx: &mut Context<Self>) -> AnyElement {
        match lines {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.lines = Some(Loaded::Waiting);
                    this.read(cx);
                    cx.notify();
                });
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(lines) if lines.all.is_empty() => {
                empty("description", cx.text("chat.media.empty"), None, cx).into_any_element()
            }
            Loaded::Ready(lines) => {
                let view: Entity<Self> = cx.entity();
                let count = lines.all.len();
                let list = uniform_list("text-lines", count, move |range, _, cx| {
                    let Some(Loaded::Ready(lines)) = &view.read(cx).lines else {
                        return vec![];
                    };
                    let shown = lines.all[range].iter();
                    let shown = shown.map(|line| div().whitespace_nowrap().says(line.clone()));
                    shown.collect()
                });
                let cut = lines
                    .cut
                    .then(|| quiet(cx.text("chat.media.truncated"), cx));
                ows_ui::parts::column()
                    .size_full()
                    .gap(px(8.))
                    .child(
                        list.flex_1()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(13.)),
                    )
                    .children(cut)
                    .into_any_element()
            }
        }
    }
}
impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = match &self.lines {
            None => self.picture(window, cx),
            Some(lines) => self.text(lines, cx),
        };
        let zooms = self.lines.is_none();
        div()
            .relative()
            .track_focus(&self.focus)
            .w_full()
            .h(self.stage.height)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                let pace = match event.keystroke.key.as_str() {
                    "left" => point(px(PACE), px(0.)),
                    "right" => point(px(-PACE), px(0.)),
                    "up" => point(px(0.), px(PACE)),
                    "down" => point(px(0.), px(-PACE)),
                    _ => Point::default(),
                };
                if zooms && pace != Point::default() {
                    cx.stop_propagation();
                    this.move_to(this.scroll.offset() + pace, cx);
                    return;
                }
                let to = match event.keystroke.key.as_str() {
                    "+" | "=" => this.zoom + STEP,
                    "-" => this.zoom - STEP,
                    "0" => 1.,
                    _ => return,
                };
                if zooms {
                    cx.stop_propagation();
                    this.zoom(to, cx);
                }
            }))
            .child(shown)
            .named("picture-viewer")
    }
}

fn text_here(path: &Path) -> Answer<Lines> {
    let name = path.to_string_lossy();
    let file = fs::File::open(path);
    text_of(
        file.map_err(|_| CallError::Unreadable(name.to_string()))?,
        &name,
    )
}
/// The beginning of a text file, by its lines.
fn text_of(content: impl Read, name: &str) -> Answer<Lines> {
    let mut bytes = vec![];
    let read = content.take(TEXT + 1).read_to_end(&mut bytes);
    read.map_err(|_| CallError::Unreadable(name.to_owned()))?;
    let cut = bytes.len() as u64 > TEXT;
    bytes.truncate(TEXT as usize);
    let text = String::from_utf8_lossy(&bytes);
    let line = |line: &str| {
        let shown: String = line.chars().take(LETTERS).collect();
        shown.replace('\t', "    ").into()
    };
    Ok(Lines {
        all: text.lines().map(line).collect(),
        cut,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn pictures_and_texts_are_shown_and_nothing_else() {
        assert!(super::shows("van.png", None));
        assert!(super::shows("list.txt", None));
        assert!(super::shows("anything", Some("text/csv")));
        assert!(!super::shows("plan.pdf", None));
        assert!(!super::shows("van.png", Some("application/zip")));
    }
}

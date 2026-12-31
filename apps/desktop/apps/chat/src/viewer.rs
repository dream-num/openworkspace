//! A picture or a text file as large as the window allows, with what can be done with it.

use crate::{
    capture::draw::{self, From, MOST_READ},
    card::route_of,
    composer::Latest,
    resource,
};
use gpui::{
    AnyElement, App, AppContext, ClipboardItem, Context, Entity, FocusHandle, Image, ImageSource,
    IntoElement, KeyDownEvent, ObjectFit, ParentElement, Pixels, Point, Render, ScrollHandle,
    SharedString, Size, Styled, Window, div, img, point, prelude::*, px, uniform_list,
};
use gpui_component::{ActiveTheme, Disableable, WindowExt};
use ows_client::transfer;
use ows_ui::{
    Answer, CallError, Calls, Loaded, Named, Paints, Sides, Words,
    capture::capture,
    open,
    parts::{
        Worded, empty, failed, glyph, icon_button, quiet, row, small_button, toast, toast_note,
        tonal, waiting,
    },
    picture::{drawn, known},
    route::encode,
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
    open_viewer(vec![Item { from, name }], 0, text, window, cx);
}

struct Item {
    from: From,
    name: SharedString,
}

/// Open the clicked occurrence, even if the same file appears in several messages.
pub fn pictures(
    pictures: impl Iterator<Item = (bool, From, SharedString)>,
    window: &mut Window,
    cx: &mut App,
) {
    let mut items = Vec::new();
    let mut start = None;
    for (selected, from, name) in pictures {
        if selected {
            start = Some(items.len());
        }
        items.push(Item { from, name });
    }
    if let Some(start) = start {
        open_viewer(items, start, false, window, cx);
    }
}

fn open_viewer(items: Vec<Item>, at: usize, text: bool, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| Viewer::new(items, at, text, window, cx));
    let size = ows_ui::frame::inner(window).size;
    let focus = view.read(cx).focus.clone();
    ows_ui::said::done(window, cx);
    window.open_dialog(cx, move |dialog, window, cx| {
        let head = view.update(cx, |view, cx| view.head(window, cx));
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
    items: Vec<Item>,
    at: usize,
    /// A picture of this computer, as soon as it was read. None where it is none.
    here: Loaded<Option<Arc<Image>>>,
    /// The lines of a text file. A picture has none.
    lines: Option<Loaded<Lines>>,
    zoom: f32,
    stage: Size<Pixels>,
    /// Displayed dimensions at 100%, before the first zoom.
    fitted: Size<Pixels>,
    scroll: ScrollHandle,
    /// Where the picture was taken hold of, to move it.
    held: Option<Point<Pixels>>,
    focus: FocusHandle,
}
impl Viewer {
    fn new(
        items: Vec<Item>,
        at: usize,
        text: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let whole = ows_ui::frame::inner(window).size;
        let mut this = Self {
            items,
            at,
            here: Loaded::Waiting,
            lines: text.then_some(Loaded::Waiting),
            zoom: 1.,
            stage: Size {
                width: whole.width * 0.86 - px(48.),
                height: whole.height * 0.68,
            },
            fitted: Size::default(),
            scroll: ScrollHandle::new(),
            held: None,
            focus: cx.focus_handle(),
        };
        if text {
            this.read(cx);
        } else {
            this.read_picture(cx);
        }
        this
    }

    fn current(&self) -> &Item {
        &self.items[self.at]
    }

    fn turn(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self
            .at
            .checked_add_signed(step)
            .filter(|&at| at < self.items.len())
        else {
            return;
        };
        self.at = at;
        self.zoom = 1.;
        self.scroll.set_offset(Point::default());
        self.held = None;
        self.here = Loaded::Waiting;
        self.read_picture(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn read_picture(&mut self, cx: &mut Context<Self>) {
        if let From::Computer(path) = &self.current().from {
            let at = self.at;
            let (path, system) = (path.clone(), capture(cx));
            let read = move |_| {
                let kind = transfer::media_type(&path.to_string_lossy()).unwrap_or_default();
                let length = path.metadata().ok()?.len();
                let bytes = (length <= MOST_READ).then(|| fs::read(&path).ok())??;
                drawn(kind, bytes, system.as_deref()).map(Arc::new)
            };
            cx.work(read, move |this: &mut Self, picture, cx| {
                if this.at != at {
                    return;
                }
                this.here = Loaded::Ready(picture);
                cx.notify();
            });
        }
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let from = self.current().from.clone();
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
        self.zoom_at(to, self.scroll.bounds().center(), cx);
    }

    fn zoom_at(&mut self, to: f32, position: Point<Pixels>, cx: &mut Context<Self>) {
        let to = to.clamp(LEAST, MOST);
        if to == self.zoom {
            return;
        }
        // Keep the point under the pointer fixed, including when only one axis overflows.
        let anchor = position - self.scroll.bounds().center();
        let offset = self.scroll.offset();
        let adjust = |at: Pixels, from: Pixels, fitted: Pixels, stage: Pixels| {
            let overflow = |zoom: f32| (fitted * zoom - stage).max(px(0.));
            let distance = from + overflow(self.zoom) * 0.5 - at;
            let next = at + distance * (to / self.zoom) - overflow(to) * 0.5;
            next.clamp(-overflow(to), px(0.))
        };
        self.scroll.set_offset(point(
            adjust(anchor.x, offset.x, self.fitted.width, self.stage.width),
            adjust(anchor.y, offset.y, self.fitted.height, self.stage.height),
        ));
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

    fn image(&self, window: &mut Window, cx: &mut App) -> Option<Option<Arc<Image>>> {
        match &self.current().from {
            From::Workspace(id) => known(&transfer::content_of(id), window, cx),
            From::Computer(_) => match &self.here {
                Loaded::Ready(image) => Some(image.clone()),
                _ => None,
            },
        }
    }

    fn copy(&self, image: Arc<Image>, window: &mut Window, cx: &mut Context<Self>) {
        let write = move |window: &mut Window, cx: &mut App| {
            cx.write_to_clipboard(ClipboardItem::new_image(&image));
            toast(cx.text("chat.media.imageCopied"), window, cx);
        };
        let From::Workspace(id) = &self.current().from else {
            return write(window, cx);
        };
        // Permission to copy can change independently of the download that filled the image cache.
        let path = format!("/workspace-api/files/{}", encode(id));
        let at = self.at;
        cx.work_in(
            window,
            move |api| api.fresh().get::<serde_json::Value>(&path),
            move |this, answer, window, cx| {
                if this.at != at {
                    return;
                }
                if answer.is_ok_and(|file| {
                    let rights = &file["capabilities"];
                    rights["canRead"] == true && rights["canCopy"] == true
                }) {
                    write(window, cx);
                } else {
                    toast_note(cx.text("chat.media.imageCopyFailed"), window, cx);
                }
            },
        );
    }

    fn head(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
                .flex_none()
                .rounded_full()
                .bg(cx.paint().surface_container)
                .px(px(4.))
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
                        .min_w(px(44.))
                        .text_center()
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
                .child(
                    div()
                        .mx(px(4.))
                        .w(px(1.))
                        .h(px(16.))
                        .bg(cx.paint().outline_variant),
                )
                .child(button(
                    "zoom-reset",
                    "fit_screen",
                    "chat.media.reset",
                    now == 1.,
                    1.,
                    cx,
                ))
        });
        let position = (self.items.len() > 1).then(|| {
            let text = format!("{} / {}", self.at + 1, self.items.len());
            quiet(text.clone(), cx)
                .relative()
                .named(format!("picture {text}"))
        });
        let copy = self.lines.is_none().then(|| {
            // Window assets can only be read during rendering. Reuse the picture on display.
            let image = self.image(window, cx).flatten();
            let ready = image.is_some();
            let at = self.at;
            tonal(small_button("copy-picture"), cx)
                .rounded_full()
                .icon(glyph("content_copy"))
                .worded(cx.text("chat.media.copyImage"))
                .disabled(!ready)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.at == at
                        && let Some(image) = &image
                    {
                        this.copy(image.clone(), window, cx);
                    }
                }))
                .named(if ready {
                    "copy-picture"
                } else {
                    "copy-picture-waiting"
                })
        });
        let there = match &self.current().from {
            From::Workspace(id) => Some(self.in_drive(id, cx)),
            From::Computer(_) => None,
        };
        row()
            .w_full()
            .min_w_0()
            .pe(px(28.))
            .gap(px(8.))
            .child(
                row()
                    .min_w_0()
                    .flex_1()
                    .gap(px(10.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(ows_ui::cut::cut(self.current().name.clone())),
                    )
                    .children(position),
            )
            .children(zoom)
            .children(copy)
            .children(there)
            .into_any_element()
    }
    /// What can be done with a file that Drive has: draw on a copy, save it, and open it there.
    fn in_drive(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let (own, name) = (id.to_owned(), self.current().name.clone());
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
        let draws = self.lines.is_none() && draw::is_picture(&self.current().name);
        let draw = Latest::of(cx).filter(|_| draws && capture(cx).is_some());
        let draw = draw.map(|composer| {
            let given = [("name", (&*self.current().name).into())];
            let words = cx.text_with("chat.capture.editPicture", &given);
            let (id, name) = (id.to_owned(), self.current().name.clone());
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
    fn picture(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let image = match self.image(window, cx) {
            Some(Some(image)) => image,
            Some(None) => {
                let words = cx.text("chat.media.noPreview");
                return empty("image", words, None, cx).into_any_element();
            }
            None => return waiting(cx).into_any_element(),
        };
        let shown = img(ImageSource::Image(image.clone()));
        let stage = self.stage;
        // It is shown as large as it is, and made smaller where the window is smaller.
        let own = resource::size_of_drawn(img(ImageSource::Image(image)), window, cx);
        let (wide, high) = own.unwrap_or((f32::from(stage.width), f32::from(stage.height)));
        let fits = (stage.width / px(wide))
            .min(stage.height / px(high))
            .min(1.);
        self.fitted = Size {
            width: px(wide * fits),
            height: px(high * fits),
        };
        let width = self.fitted.width * self.zoom;
        let height = self.fitted.height * self.zoom;
        let shown = shown.w(width).h(height).flex_none();
        let place = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(width.max(stage.width))
            .h(height.max(stage.height))
            // Handle both axes before the surrounding scroller can choose just one of them.
            .on_scroll(cx.listener(|this, event: &gpui::ScrollEvent, window, cx| {
                cx.stop_propagation();
                let by = event.delta.pixel_delta(window.line_height());
                let modified = event.modifiers.control || event.modifiers.secondary(cx);
                if event.modifiers.shift || by.y == px(0.) || (event.delta.precise() && !modified) {
                    this.move_to(this.scroll.offset() + by, cx);
                } else {
                    let step = (f32::from(by.y) / 200.).clamp(-STEP / 2., STEP / 2.);
                    this.zoom_at(this.zoom + step, event.position, cx);
                }
            }))
            .on_pinch(cx.listener(|this, event: &gpui::PinchEvent, _, cx| {
                cx.stop_propagation();
                this.zoom_at(this.zoom * (1. + event.delta), event.position, cx);
            }))
            .relative()
            .named(format!("picture-offset {:?}", self.scroll.offset()));
        div()
            .id("picture-stage")
            .size_full()
            .overflow_scroll()
            .track_scroll(&self.scroll)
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
    fn arrow(&self, next: bool, cx: &mut Context<Self>) -> AnyElement {
        let (id, icon, label, off, step) = if next {
            (
                "next-picture",
                "chevron_right",
                "chat.media.nextImage",
                self.at + 1 == self.items.len(),
                1,
            )
        } else {
            (
                "previous-picture",
                "chevron_left",
                "chat.media.previousImage",
                self.at == 0,
                -1,
            )
        };
        let button = icon_button(id, icon, cx.text(label))
            .disabled(off)
            .on_click(cx.listener(move |this, _, window, cx| this.turn(step, window, cx)));
        div()
            .absolute()
            .top(self.stage.height * 0.5 - px(18.))
            .map(|place| {
                if next {
                    place.right(px(8.))
                } else {
                    place.left(px(8.))
                }
            })
            .occlude()
            .p(px(4.))
            .rounded_full()
            .bg(cx.paint().surface)
            .shadow_sm()
            .child(button)
            .named(id)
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
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                if this.items.len() > 1
                    && this.zoom <= 1.
                    && key.modifiers == gpui::Modifiers::default()
                    && matches!(key.key.as_str(), "left" | "right")
                {
                    cx.stop_propagation();
                    this.turn(if key.key == "left" { -1 } else { 1 }, window, cx);
                    return;
                }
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
            .when(self.items.len() > 1, |stage| {
                stage
                    .child(self.arrow(false, cx))
                    .child(self.arrow(true, cx))
            })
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

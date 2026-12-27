//! Pictures and videos that are put into a form, and where a picture comes from: this computer, the Drive or an
//! address. The form carries its own copy, so that whoever fills it in needs no right to the file.

use super::{
    Builder,
    edit::{self, Card},
};
use crate::{
    model::{Block, BlockKind, Picture},
    said,
    soft::{problem, soft},
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, Focusable, IntoElement, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    button::ButtonVariants,
    input::{InputEvent, InputState},
};
use ows_client::{Api, transfer::media_type};
use ows_ui::{
    Calls, Named, Words,
    drive::Shelf,
    files,
    parts::{Ask, Waits, button, column, framed, input, row, waiting},
    picture::carry,
    route::encode,
};
use std::{path::PathBuf, rc::Rc};

/// The largest file that is looked at.
const MOST: u64 = 32 * 1024 * 1024;

fn is_picture(name: &str) -> bool {
    let kinds = ["image/png", "image/jpeg", "image/webp", "image/gif"];
    media_type(name).is_some_and(|kind| kinds.contains(&kind))
}
/// Where a picture comes from.
pub(super) enum Source {
    File(PathBuf),
    Drive(String),
    Address(String),
}
/// Fetches a picture, and makes the copy that the form carries. None where it cannot be had or is none.
pub(super) fn copy(source: Source, api: &Api) -> Option<String> {
    let bytes = match source {
        Source::File(path) => {
            let size = std::fs::metadata(&path).ok()?.len();
            (size <= MOST).then(|| std::fs::read(path).ok())??
        }
        Source::Drive(id) => {
            let path = format!("/workspace-api/files/{}/content", encode(&id));
            api.bytes(&path, MOST).ok()?.1
        }
        Source::Address(address) => api.outside(&address, MOST).ok()?.1,
    };
    carry(&bytes)
}

/// A dialog that takes a picture of this computer or of the Drive.
pub(super) trait Takes: Sized + 'static {
    fn take(&mut self, source: Source, window: &mut Window, cx: &mut Context<Self>);
}
/// The two buttons that ask for a picture.
pub(super) fn sources<V: Takes>(
    title: &'static str,
    busy: bool,
    cx: &mut Context<V>,
) -> [AnyElement; 2] {
    let here = soft(button("upload"), cx)
        .rounded_full()
        .label(cx.text("forms.media.upload"))
        .disabled(busy)
        .on_click(cx.listener(|_, _, window, cx| {
            files::choose(false, window, cx, |this: &mut V, mut paths, window, cx| {
                if let Some(path) = paths.pop() {
                    this.take(Source::File(path), window, cx);
                }
            });
        }))
        .named("upload");
    let drive = soft(button("from-drive"), cx)
        .rounded_full()
        .label(cx.text("forms.media.drive"))
        .disabled(busy)
        .on_click(cx.listener(move |_, _, window, cx| {
            let shelf = cx.new(|cx| {
                Shelf::new(false, &["upload"], vec![], window, cx).named_as("image", is_picture)
            });
            let (shown, asked, view) = (shelf.clone(), shelf.clone(), cx.entity());
            Ask::new(cx.text(title), cx.text("ui.choose"))
                .width(560.)
                .ready(move |cx| !asked.read(cx).chosen().is_empty())
                .open(
                    move |_, _| shown.clone().into_any_element(),
                    move |window, cx| {
                        let chosen = shelf.read(cx).chosen().first().map(|file| file.id.clone());
                        if let Some(id) = chosen {
                            view.update(cx, |this, cx| this.take(Source::Drive(id), window, cx));
                        }
                        true
                    },
                    window,
                    cx,
                );
        }))
        .named("from-drive");
    [here, drive].map(|button| div().relative().child(button).into_any_element())
}
/// A line that runs while something is fetched.
pub(crate) fn busy_line(cx: &App) -> Div {
    div().h(px(3.)).w_full().child(waiting(cx))
}

/// Asks for a picture or a video.
struct Media {
    block: Block,
    url: Entity<InputState>,
    alt: Entity<InputState>,
    data: Option<String>,
    busy: bool,
    failed: bool,
    _heard: Subscription,
}
impl Media {
    fn new(block: Block, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (url, alt) = (block.url.clone(), block.alt.clone());
        let line = |text: Option<String>, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).default_value(text.unwrap_or_default()))
        };
        let (url, alt) = (line(url, window, cx), line(alt, window, cx));
        let heard = cx.subscribe(&url, |this, url, event, cx| {
            if let InputEvent::Change = event {
                // It is empty as well once a picture was chosen in its place.
                if !url.read(cx).value().is_empty() || !this.busy && this.data.is_none() {
                    this.data = None;
                }
                this.failed = false;
                cx.notify();
            }
        });
        let field = url.focus_handle(cx);
        window.defer(cx, move |window, cx| field.focus(window, cx));
        Self {
            data: block.data.clone(),
            block,
            url,
            alt,
            busy: false,
            failed: false,
            _heard: heard,
        }
    }
    fn address(&self, cx: &App) -> String {
        self.url.read(cx).value().trim().to_owned()
    }
    fn is_ready(&self, cx: &App) -> bool {
        let address = self.address(cx);
        let there = said::safe(&address) || self.data.as_deref().is_some_and(said::carried);
        !self.busy && !self.failed && there
    }
    fn made(&self, cx: &App) -> Block {
        Block {
            url: Some(self.address(cx)).filter(|url| !url.is_empty()),
            data: self.data.clone(),
            alt: Some(self.alt.read(cx).value().trim().to_owned()),
            ..self.block.clone()
        }
    }
}
impl Takes for Media {
    fn take(&mut self, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        (self.busy, self.failed) = (true, false);
        let work = move |api: Api| copy(source, &api);
        cx.work_in(window, work, |this, copy, window, cx| {
            this.busy = false;
            this.failed = copy.is_none();
            if copy.is_some() {
                this.data = copy;
                this.url.update(cx, |url, cx| url.set_value("", window, cx));
            }
            cx.notify();
        });
        cx.notify();
    }
}
/// A field under its name, which is not quiet in these dialogs.
fn named(label: SharedString, control: impl IntoElement) -> Div {
    column().gap(px(4.)).child(label).child(control)
}
impl Render for Media {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_image = self.block.kind != BlockKind::Video;
        let label = cx.text(match is_image {
            true => "forms.builder.imageUrl",
            false => "forms.builder.videoUrl",
        });
        let address = self.address(cx);
        let wrong = !address.is_empty() && !said::safe(&address);
        let place = |name: &'static str, control: gpui_component::input::Input| {
            div().relative().child(control).named(name)
        };
        let url = place(
            "media-url",
            soft(input(&self.url, cx), cx)
                .aria_label(label.clone())
                .disabled(self.busy),
        );
        let url = named(label, url);
        let wrong =
            wrong.then(|| problem(cx.text("forms.builder.invalidUrl"), cx).into_any_element());
        let from = is_image.then(|| {
            let buttons = sources("forms.builder.addImage", self.busy, cx);
            column()
                .gap(px(8.))
                .child(row().flex_wrap().gap(px(8.)).children(buttons))
                .child(div().text_size(px(13.)).child(cx.text("forms.media.copy")))
                .children(self.busy.then(|| busy_line(cx)))
                .children(
                    self.failed
                        .then(|| problem(cx.text("forms.media.failed"), cx).into_any_element()),
                )
        });
        let alt = is_image.then(|| {
            let label = cx.text("forms.builder.imageAlt");
            let alt = place(
                "media-alt",
                soft(input(&self.alt, cx), cx).aria_label(label.clone()),
            );
            named(label, alt)
        });
        let shown = self
            .is_ready(cx)
            .then(|| said::media("preview", &self.made(cx), window, cx));
        let shown = shown.flatten().map(|shown| {
            div()
                .id("preview-place")
                .relative()
                .max_h(px(280.))
                .overflow_y_scroll()
                .child(shown)
                .named("media-preview")
        });
        column()
            .gap(px(12.))
            .child(url)
            .children(wrong)
            .children(from)
            .children(alt)
            .children(shown)
    }
}

impl Builder {
    fn ask_media(
        &mut self,
        block: Block,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl Fn(&mut Self, Block, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let title = match block.kind {
            BlockKind::Video => "forms.builder.addVideo",
            _ => "forms.builder.addImage",
        };
        let action = match block.url.is_some() || block.data.is_some() {
            true => "forms.action.save",
            false => "forms.builder.insert",
        };
        let media = cx.new(|cx| Media::new(block, window, cx));
        let (title, action, view) = (cx.text(title), cx.text(action), cx.entity());
        let then = Rc::new(then);
        window.open_dialog(cx, move |dialog, _, cx| {
            let (taken, view, then) = (media.clone(), view.clone(), then.clone());
            let insert = button("confirm")
                .primary()
                .rounded_full()
                .px(px(16.))
                .label(action.clone())
                .waits(!media.read(cx).is_ready(cx), cx)
                .on_click(move |_, window, cx| {
                    let block = taken.read(cx).made(cx);
                    window.close_dialog(cx);
                    view.update(cx, |this, cx| then(this, block, window, cx));
                });
            let insert = div().relative().child(insert).named("confirm");
            framed(dialog, title.clone(), 520.)
                .child(media.clone())
                .footer(row().w_full().justify_end().child(insert))
        });
    }
    /// Puts a picture or a video between the questions.
    pub(super) fn ask_new_block(
        &mut self,
        kind: BlockKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let block = Block {
            id: edit::new_id("blk"),
            kind,
            ..Block::default()
        };
        self.ask_media(block, window, cx, |this, block, window, cx| {
            let view = cx.entity();
            // The dialog gives the focus back as it closes, and the title of the block takes it after that.
            window.defer(cx, move |window, cx| {
                view.update(cx, |this, cx| {
                    this.insert(
                        this.active_section(),
                        vec![Card::Block(Box::new(block))],
                        window,
                        cx,
                    );
                });
            });
            let _ = this;
        });
    }
    pub(super) fn ask_block(&mut self, block: Block, window: &mut Window, cx: &mut Context<Self>) {
        let id = block.id.clone();
        self.ask_media(block, window, cx, move |this, new, window, cx| {
            this.change(window, cx, |draft| {
                if let Some(block) = draft.block_mut(&id) {
                    (block.url, block.data, block.alt) = (new.url, new.data, new.alt);
                }
            });
        });
    }
    /// Asks for the picture of a question, or of one of its choices.
    pub(super) fn ask_picture(
        &mut self,
        question: String,
        choice: Option<String>,
        now: Option<Picture>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = now.unwrap_or_default();
        let block = Block {
            kind: BlockKind::Image,
            url: now.url,
            data: now.data,
            alt: now.alt,
            ..Block::default()
        };
        self.ask_media(block, window, cx, move |this, new, window, cx| {
            let picture = Picture {
                url: new.url,
                data: new.data,
                alt: new.alt,
                ..Picture::default()
            };
            this.set_picture(&question, choice.as_deref(), Some(picture), window, cx);
        });
    }
    pub(super) fn set_picture(
        &mut self,
        question: &str,
        choice: Option<&str>,
        picture: Option<Picture>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_question(question, window, cx, |question| match choice {
            None => question.image = picture,
            Some(id) => {
                if let Some(option) = edit::option_mut(question, id) {
                    option.image = picture;
                }
            }
        });
    }

    /// Asks for files of the Drive that go with a card, or with the head of the form.
    pub(super) fn ask_attachments(
        &mut self,
        card: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let there = self.draft.files(card.as_deref()).unwrap_or_default();
        let there = there.iter().map(|file| file.id.clone()).collect();
        let title: SharedString = cx.text("forms.media.attach");
        ows_ui::drive::ask_files(
            title,
            true,
            &[],
            there,
            window,
            cx,
            move |this, files, window, cx| {
                let mut all = this
                    .draft
                    .files(card.as_deref())
                    .map(<[_]>::to_vec)
                    .unwrap_or_default();
                all.extend(files.into_iter().map(|file| crate::model::Attachment {
                    id: file.id,
                    name: file.name,
                    ..Default::default()
                }));
                this.change(window, cx, |draft| draft.set_files(card.as_deref(), all));
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_that_can_be_copied_are_offered() {
        for name in ["a.jpg", "b.JPEG", "c.png", "d.webp", "e.gif"] {
            assert!(is_picture(name), "{name}");
        }
        for name in ["b.svg", "c.heic", "d.pdf", "e"] {
            assert!(!is_picture(name), "{name}");
        }
    }
}

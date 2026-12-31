//! What a message says: its text as it was laid out, or as far as text can carry it, with the pictures that came with
//! it. Pictures from elsewhere stay there until the reader asks, for asking tells the sender that the mail was read.

use crate::body::{
    self, Body, Layout,
    draw::{self, Pictures, Shown},
    find::{self, Mark},
};
use crate::known::{Attachment, Message};
use crate::reading::paragraphs::{Paragraph, paragraphs};
use gpui::{
    App, Bounds, Context, Div, EventEmitter, IntoElement, Pixels, Render, SharedString, Window,
    div, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt};
use ows_api::mail::{AttachmentGet, AttachmentGetInput, RemoteGet, RemoteGetInput};
use ows_client::Api;
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    parts::{Worded, banner, column, quiet, small_button, toast_problem},
};
use ows_web::WebText;
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    rc::Rc,
};

/// Which message a letter is of, or which one attached to it.
#[derive(Clone, Default, PartialEq)]
pub struct Source {
    pub mailbox: String,
    pub message: String,
    pub attachment: Option<String>,
}

/// The link under the mouse, for whoever shows the letter to say where it leads.
pub struct Over(pub Option<SharedString>);

/// Where the paragraph that is marked was just drawn.
pub struct Stands(pub Bounds<Pixels>);

#[derive(Clone, Copy, PartialEq)]
enum Remote {
    /// So many were left out.
    Held(i64),
    Asked,
    Here {
        missing: usize,
    },
}

/// Pictures fetched at the reader's request stay in this Mail window only. A different
/// connection replaces the whole set, even when the address is the same.
#[derive(Clone, Default)]
pub(crate) struct Recent {
    pub scope: String,
    entries: Rc<RefCell<VecDeque<LoadedPictures>>>,
}

struct LoadedPictures {
    source: Source,
    html: String,
    images: HashMap<i64, draw::RemotePicture>,
    missing: usize,
    bytes: usize,
}

impl Recent {
    pub fn for_scope(&mut self, scope: String) -> Self {
        if self.scope != scope {
            *self = Self {
                scope,
                ..Default::default()
            };
        }
        self.clone()
    }

    fn restore(&self, letter: &mut Letter) {
        let mut entries = self.entries.borrow_mut();
        if let Some(index) = entries.iter().position(|entry| {
            entry.source == letter.source && Some(entry.html.as_str()) == letter.html.as_deref()
        }) && let Some(entry) = entries.remove(index)
        {
            letter.pictures.remote = entry.images.clone();
            letter.remote = Remote::Here {
                missing: entry.missing,
            };
            entries.push_back(entry);
        }
    }

    fn remember(&self, letter: &Letter, missing: usize) {
        const LIMIT: usize = 16 * 1024 * 1024;
        let Some(html) = &letter.html else { return };
        let images = &letter.pictures.remote;
        let bytes = html.len() + images.values().map(|one| one.address.len()).sum::<usize>();
        if images.is_empty() || bytes > LIMIT {
            return;
        }
        let mut entries = self.entries.borrow_mut();
        entries.retain(|entry| entry.source != letter.source);
        entries.push_back(LoadedPictures {
            source: letter.source.clone(),
            html: html.clone(),
            images: images.clone(),
            missing,
            bytes,
        });
        while entries.len() > 6 || entries.iter().map(|entry| entry.bytes).sum::<usize>() > LIMIT {
            entries.pop_front();
        }
    }
}

pub struct Letter {
    recent: Option<Recent>,
    source: Source,
    html: Option<String>,
    text: String,
    body: Body,
    layout: Layout,
    /// What of a message can be added to a project. An attached one has none.
    pub paragraphs: Rc<[Paragraph]>,
    pictures: Pictures,
    remote: Remote,
    quoted: bool,
    whole: bool,
    /// The paragraph an address led to.
    marks: Vec<Mark>,
}
impl EventEmitter<Over> for Letter {}
impl EventEmitter<Stands> for Letter {}

impl Letter {
    pub(crate) fn of(
        mailbox: &str,
        message: &Message,
        recent: Option<Recent>,
        cx: &mut Context<Self>,
    ) -> Self {
        let source = Source {
            mailbox: mailbox.into(),
            message: message.id.clone(),
            attachment: None,
        };
        let remote = message.remote.unwrap_or(0);
        let mut this = Self::new(source, message.html.clone(), message.text.clone(), remote);
        if remote > 0
            && let Some(recent) = recent
        {
            recent.restore(&mut this);
            this.recent = Some(recent);
        }
        this.paragraphs = paragraphs(&message.text, message.html.as_deref()).into();
        // The files of the workspace stand under the letter as cards: their links at its end say nothing more.
        let links: Vec<&str> = message
            .cards
            .iter()
            .flatten()
            .map(|card| card.link.as_str())
            .collect();
        if this.layout != Layout::Flattened && message.html.is_some() && !links.is_empty() {
            this.body = this.body.without_links(&links);
        }
        this.get_pictures(&message.attachments, cx);
        this
    }

    pub fn new(source: Source, html: Option<String>, text: String, remote: i64) -> Self {
        let written = html.as_deref().filter(|html| !html.trim().is_empty());
        let (body, layout) = match written {
            Some(html) => body::display(html),
            None => (body::plain(&text), Layout::Ordinary),
        };
        let body = if layout == Layout::Flattened && body.blocks.is_empty() {
            body::plain(&text)
        } else {
            body
        };
        Self {
            source,
            layout,
            body,
            paragraphs: Rc::default(),
            html,
            text,
            pictures: Pictures::default(),
            recent: None,
            remote: if remote > 0 {
                Remote::Held(remote)
            } else {
                Remote::Here { missing: 0 }
            },
            quoted: false,
            whole: false,
            marks: vec![],
        }
    }

    /// Whether it shows what a message says that was read again.
    pub fn is_of(&self, message: &Message) -> bool {
        self.html == message.html && self.text == message.text
    }
    /// Marks words that have the same ones `before` times ahead of them, and opens what they are folded under. False
    /// where the letter does not show them.
    pub fn mark(&mut self, words: &str, before: usize) -> bool {
        let marks = find::find(&self.body, words, before);
        let Some(first) = marks.first().map(|mark| mark.block) else {
            return false;
        };
        // Read again, the letter stays as folded as the reader left it.
        if marks != self.marks {
            let quoted = self.body.quoted_from();
            self.quoted |= quoted.is_some_and(|from| first >= from);
            self.whole |= first >= draw::FIRST;
            self.marks = marks;
        }
        true
    }
    /// Whether a file of the message is one of the pictures in it.
    pub fn draws(&self, file: &Attachment) -> bool {
        let cid = file.cid.as_deref().filter(|_| file.inline == Some(true));
        cid.is_some_and(|cid| self.body.carried().contains(&cid))
    }

    /// The pictures that came with the message itself.
    fn get_pictures(&mut self, files: &[Attachment], cx: &mut Context<Self>) {
        let carried = self.body.carried();
        for file in files {
            let Some(cid) = file
                .cid
                .clone()
                .filter(|cid| carried.contains(&cid.as_str()))
            else {
                continue;
            };
            let input = AttachmentGetInput {
                mailbox: self.source.mailbox.clone(),
                message: self.source.message.clone(),
                attachment: file.blob_id.clone(),
                part: None,
                offset: None,
                length: None,
            };
            cx.call::<AttachmentGet>(input, move |this, answer, _| {
                if let Ok(file) = answer
                    && let Some(address) = draw::address(&file.r#type, &file.content)
                {
                    this.pictures.carried.insert(cid, address);
                }
            });
        }
    }

    /// Gets the pictures from elsewhere, through the workspace: the sender sees its address, not the reader's.
    fn get_remote(&mut self, window: &Window, cx: &mut Context<Self>) {
        let held = self.remote;
        self.remote = Remote::Asked;
        let input = RemoteGetInput {
            mailbox: self.source.mailbox.clone(),
            message: self.source.message.clone(),
            attachment: self.source.attachment.clone(),
        };
        cx.call_in::<RemoteGet>(
            window,
            input,
            move |this, answer, window, cx| match answer {
                Ok(answer) => {
                    let mut missing = 0;
                    for image in answer.images {
                        let given = image.r#type.zip(image.content);
                        let address =
                            given.and_then(|(kind, content)| draw::address(&kind, &content));
                        match address {
                            Some(address) => {
                                _ = this.pictures.remote.insert(image.index, address.into());
                            }
                            None => missing += 1,
                        }
                    }
                    this.remote = Remote::Here { missing };
                    if let Some(recent) = &this.recent {
                        recent.remember(this, missing);
                    }
                }
                Err(error) => {
                    this.remote = held;
                    toast_problem(&error, window, cx);
                }
            },
        );
        cx.notify();
    }

    fn draw_remote(&self, cx: &mut Context<Self>) -> Option<Div> {
        let asked = match self.remote {
            Remote::Here { missing: 0 } => return None,
            Remote::Here { missing } => {
                let given = [("count", missing.into())];
                let text = cx.text_with("mail.read.someImagesFailed", &given);
                return Some(quiet(text, cx).named("images-missing"));
            }
            Remote::Held(_) => false,
            Remote::Asked => true,
        };
        let text = if asked {
            "mail.read.imagesLoading"
        } else {
            "mail.read.showImages"
        };
        let show = small_button("show-images")
            .worded(cx.text(text))
            .disabled(asked)
            .on_click(cx.listener(|this, _, window, cx| this.get_remote(window, cx)))
            .named("show-images");
        Some(
            banner("image", cx.text("mail.read.imagesBlocked"), cx)
                .rounded(px(8.))
                .child(show),
        )
    }

    fn layout_control(&self, cx: &mut Context<Self>) -> Option<Div> {
        let remote = self.draw_remote(cx);
        if self.layout == Layout::Ordinary {
            return remote;
        }
        let open = small_button("show-layout")
            .worded(cx.text("mail.body.showLayout"))
            .on_click(cx.listener(|this, _, window, cx| this.show_layout(window, cx)))
            .named("show-layout");
        if self.layout == Layout::Flattened {
            let line = banner("web", cx.text("mail.body.complex"), cx)
                .rounded(px(8.))
                .flex_wrap()
                .child(open);
            return Some(column().gap(px(12.)).children(remote).child(line));
        }
        let line = match remote {
            Some(banner) if matches!(self.remote, Remote::Held(_) | Remote::Asked) => {
                banner.flex_wrap().child(div().flex_1()).child(open)
            }
            other => div()
                .along()
                .items_center()
                .flex_wrap()
                .gap(px(8.))
                .children(other)
                .child(div().flex_1())
                .child(open),
        };
        Some(line.named("native-layout"))
    }

    /// Shows the letter as its sender laid it out, over the window: a web view in the midst of the conversation would
    /// keep the wheel to itself. What it shows is what the server made harmless, with the pictures that are here.
    fn show_layout(&self, window: &mut Window, cx: &mut Context<Self>) {
        let html = body::with_pictures(self.html.as_deref().unwrap_or_default(), &self.pictures);
        let text = cx.new(|cx| {
            let held = ows_web::Pictures::Blocked;
            WebText::new(html, held, follow, window, cx)
        });
        ows_ui::said::done(window, cx);
        window.open_dialog(cx, move |dialog, window, cx| {
            let text = text.clone();
            crate::framed(dialog, cx.text("mail.body.layout"), 860.)
                .h(ows_ui::frame::inner(window).size.height - px(64.))
                .pt(px(12.))
                .pb(px(8.))
                // The document owns its margins and scrollbar. Only the heading needs the dialog's padding.
                .content(move |body, _, cx| {
                    body.px_0()
                        .rounded_none()
                        .min_h_0()
                        .border_t_1()
                        .border_color(cx.paint().outline_variant)
                        .child(
                            div()
                                .relative()
                                .size_full()
                                .child(text.clone())
                                .named("layout"),
                        )
                })
        });
    }
}

/// The pictures that came with a message, by their Content-ID, as far as they can be had.
pub fn carried(
    api: &Api,
    mailbox: &str,
    message: &str,
    files: &[Attachment],
) -> HashMap<String, SharedString> {
    let read = files.iter().filter_map(|file| {
        let input = AttachmentGetInput {
            mailbox: mailbox.into(),
            message: message.into(),
            attachment: file.blob_id.clone(),
            part: None,
            offset: None,
            length: None,
        };
        let read = api.call::<AttachmentGet>(&input).ok()?;
        Some((
            file.cid.clone()?,
            draw::address(&read.r#type, &read.content)?,
        ))
    });
    read.collect()
}

/// What a link in a letter's layout does. A place of the client lies under the dialog that shows it, which goes.
fn follow(link: &str, window: &mut Window, cx: &mut App) {
    if draw::leads_here(link, cx) {
        window.close_dialog(cx);
    }
    draw::follow(link, window, cx);
}

impl Render for Letter {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let turn = |change: fn(&mut Self)| -> draw::Turn {
            let this = this.clone();
            Rc::new(move |_, cx| {
                this.update(cx, |this, cx| {
                    change(this);
                    cx.notify();
                });
            })
        };
        let (over, stands) = (this.downgrade(), this.downgrade());
        let shown = Shown {
            id: &self.source.message,
            pictures: &self.pictures,
            quoted: self.quoted,
            turn_quoted: turn(|this| this.quoted = !this.quoted),
            whole: self.whole,
            show_whole: turn(|this| this.whole = true),
            over: Rc::new(move |link, _, cx| {
                let link = link.cloned();
                let _ = over.update(cx, |_, cx| cx.emit(Over(link)));
            }),
            marks: &self.marks,
            stands: Rc::new(move |bounds, cx| {
                let _ = stands.update(cx, |_, cx| cx.emit(Stands(bounds)));
            }),
        };
        let body = draw::body(&self.body, &shown, window, cx);
        column()
            .w_full()
            .min_w_0()
            .gap(px(12.))
            .text_color(cx.paint().on_surface)
            .children(self.layout_control(cx))
            .child(div().w_full().min_w_0().child(body))
    }
}

/// Where a link leads, at the foot of what shows it, as in a browser: it is read before it is clicked.
pub fn draw_over(link: &SharedString, cx: &App) -> Div {
    let paint = cx.paint();
    div()
        .absolute()
        .at_start()
        .bottom_0()
        .max_w_full()
        .px(px(10.))
        .py(px(4.))
        .rounded_te(px(6.))
        .bg(paint.surface_container_high)
        .text_color(paint.on_surface)
        .text_size(px(12.))
        .truncate()
        .child(ows_ui::cut::cut(link.clone()))
        .named("link-over")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_holds_back_what_lies_elsewhere() {
        let source = Source {
            mailbox: "a@example.com".into(),
            message: "1".into(),
            attachment: None,
        };
        let html = "<p>Hello <img data-remote=\"0\"> <img data-cid=\"logo\"></p>";
        let letter = Letter::new(source, Some(html.into()), String::new(), 1);
        assert!(letter.remote == Remote::Held(1));
        assert_eq!(letter.body.carried(), ["logo"]);
        let mut logo = Attachment {
            cid: Some("logo".into()),
            inline: Some(true),
            ..Default::default()
        };
        assert!(letter.draws(&logo));
        logo.cid = Some("other".into());
        assert!(!letter.draws(&logo));
    }
}

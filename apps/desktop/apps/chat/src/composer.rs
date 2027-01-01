//! The field a message is written in, with what stands around it: what it answers, the names and emoji it offers while
//! one types, what is attached, and the buttons.

use crate::{
    arrange::arranges,
    attach::Attached,
    book::Book,
    draft::{Draft, File, Quoted},
    format::{
        self, Bold, Bullets, Code, Dictate, Italic, Link, Numbers, Quote, Screenshot, Strike,
        Underline,
    },
    looks::Line,
    mention::Offers,
    picker::{Picked, Picker},
    resource,
    text::{self, LIMIT, Mark, units},
    wire::{Post, Room, again},
};
use gpui::{
    Anchor, AnyElement, App, AppContext, ClipboardEntry, ClipboardItem, Context, DismissEvent,
    Entity, EventEmitter, ExternalPaths, Focusable, IntoElement, ParentElement, Pixels, Render,
    SharedString, Styled, Subscription, Task, Window, canvas, div, prelude::*, px,
};
use gpui_component::{
    ActiveTheme, Disableable, Selectable, Sizable,
    button::ButtonVariants,
    input::{
        Backspace, Copy, Cut, Delete, Enter, Escape, IndentInline, InputEvent, MoveDown, MoveUp,
        Paste, Redo, Textarea, TextareaState, Undo,
    },
    menu::DropdownMenu,
    popover::Popover,
};
use ows_api::chat;
use ows_ui::{
    Calls, Named, Paints, Sides, Words, Workspace, drafts,
    origin::{self, Origin},
    parts::{column, hinted_button, icon_button, menu_item, quiet, row, signed, symbol},
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Duration,
};

mod capture;
mod clipboard;
mod closed;
mod pen;
mod voice;

pub use capture::{Latest, disc};
pub use clipboard::HtmlClipboard;
use pen::{PasteAs, Pen};
use voice::Speech;
pub use voice::Spoken;

/// How long the person pauses before what they wrote is kept and its links are looked up.
const PAUSE: Duration = Duration::from_millis(400);

/// What is to be sent, or how the message `edits` is to read from now on.
pub struct Written {
    pub draft: Draft,
    pub edits: Option<String>,
}
/// Something in the plus menu that opens a dialog of its own.
#[derive(Clone, Copy, PartialEq)]
pub enum Extra {
    EditLast,
    Task,
    Poll,
    Survey,
    Meeting,
}

/// What stands in the field until something is written.
fn hint(room: &Room, in_thread: bool, cx: &App) -> SharedString {
    if in_thread {
        return cx.text("chat.replyPlaceholder");
    }
    let name = room.name(cx);
    cx.text_with("chat.messagePlaceholder", &[("name", (&*name).into())])
}

pub struct Composer {
    pub book: Entity<Book>,
    pub room: Room,
    pub thread: Option<String>,
    pub field: Entity<TextareaState>,
    pen: Pen,
    block_focus: gpui::FocusHandle,
    hint: SharedString,
    quote: Option<Quoted>,
    /// The answer of the assistant that was put into the empty field.
    origin: Option<Origin>,
    /// The message that is written anew, and what was being written before.
    editing: Option<(String, Draft)>,
    pub files: Vec<Attached>,
    pub meeting: bool,
    pub offers: Option<Offers>,
    formats: bool,
    /// The colors are offered.
    pub inks: bool,
    emoji: Option<(Entity<Picker>, Vec<Subscription>)>,
    /// The cards of links to things of the workspace, and the preview of the first address outside.
    pub cards: HashMap<String, chat::message_get::Card>,
    preview: Option<chat::message_get::LinkPreview>,
    /// Addresses whose card or preview the person took away.
    dismissed: Vec<String>,
    /// The draft as the client keeps it, as far as this field knows. What differs from it was written here since.
    known: RefCell<Draft>,
    /// The message waits for an answer about who can open its files.
    pub busy: bool,
    looking: Option<Task<()>>,
    speech: Option<Speech>,
    /// What a recording of the screen is to have, while that is chosen.
    recording: Option<capture::Options>,
    /// How high all of this was when it was drawn last, for what stands above it.
    height: Rc<Cell<Pixels>>,
    _subscriptions: Vec<Subscription>,
}
impl EventEmitter<Written> for Composer {}
impl EventEmitter<Extra> for Composer {}

impl Composer {
    pub fn new(
        book: Entity<Book>,
        room: Room,
        thread: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = hint(&room, thread.is_some(), cx);
        let placeholder = hint.clone();
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 10)
                .submit_on_enter(true)
                .placeholder(placeholder)
        });
        let typed = cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
            InputEvent::Change => this.changed(window, cx),
            InputEvent::Blur => {
                this.offers = None;
                cx.notify();
            }
            InputEvent::Focus => cx.set_global(Latest(cx.weak_entity())),
            _ => {}
        });
        let moved = cx.observe(&field, |this, _, cx| this.moved(cx));
        let block_focus = cx.focus_handle();
        let deselect = cx.on_blur(&block_focus, window, |this, _, cx| {
            this.pen.selected = None;
            cx.notify();
        });
        let rolls = ows_ui::capture::roll::rolls(cx);
        let recorded = cx.observe(&rolls, |_, _, cx| cx.notify());
        cx.set_global(Latest(cx.weak_entity()));
        let speech =
            (room.kind() != "ephemeral").then(|| Speech::new(field.focus_handle(cx), window, cx));
        let left = cx.on_release(|this: &mut Self, cx| {
            // Another window may have sent it meanwhile: only what was written here is kept.
            if this.is_ahead(cx) {
                this.keep(cx);
            }
        });
        let mut this = Self {
            book,
            room,
            thread,
            field,
            pen: Pen::default(),
            block_focus,
            hint,
            quote: None,
            origin: None,
            editing: None,
            files: vec![],
            meeting: false,
            offers: None,
            formats: false,
            inks: false,
            emoji: None,
            cards: HashMap::new(),
            preview: None,
            dismissed: vec![],
            known: RefCell::default(),
            busy: false,
            looking: None,
            speech,
            recording: None,
            height: Rc::default(),
            _subscriptions: vec![typed, moved, left, recorded, deselect],
        };
        drafts::settle(&this.place(), cx);
        let kept: Option<Draft> = Workspace::of(cx).own(&this.place());
        if let Some(kept) = kept {
            this.show(kept, window, cx);
            this.origin = origin::take(&this.place(), cx);
            this.known.replace(this.kept(cx));
        }
        this.follow_draft(window, cx);
        this.field.update(cx, |field, cx| field.focus(window, cx));
        this
    }

    /// What is added to the draft from elsewhere, such as a reply the assistant wrote, shows here at once.
    fn follow_draft(&self, window: &Window, cx: &mut Context<Self>) {
        let (this, held) = (cx.weak_entity(), window.window_handle());
        let follow = move |what, cx: &mut App| {
            let Some(this) = this.upgrade() else {
                return false;
            };
            match what {
                drafts::Do::Keep => this.update(cx, |this, cx| this.keep(cx)),
                drafts::Do::Show => cx.defer(move |cx| {
                    let shown = held.update(cx, |_, window, cx| {
                        this.update(cx, |this, cx| this.show_kept(window, cx));
                    });
                    drop(shown);
                }),
            }
            true
        };
        drafts::shown(self.place(), follow, cx);
    }
    /// Shows the draft as it is kept now, unless something was written here since.
    fn show_kept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kept: Option<Draft> = Workspace::of(cx).own(&self.place());
        let mut kept = kept.unwrap_or_default();
        if kept.reads_as(&self.known.borrow()) || self.is_ahead(cx) {
            return;
        }
        // A file on its way is in the window that sends it, and in no other until it has arrived.
        kept.files.retain(|file| !file.id.is_empty());
        let here = self.files.iter().filter(|file| !file.is_ready());
        let here = here.map(Attached::kept);
        let here = here.filter(|file| !kept.files.iter().any(|kept| kept.name == file.name));
        let here: Vec<_> = here.collect();
        kept.files.extend(here);
        // What was added to something else is no answer any more.
        kept.origin = origin::take(&self.place(), cx);
        if let Some((_, before)) = &mut self.editing {
            // A message is being written anew: the draft waits behind it.
            *before = kept.clone();
            self.hold(kept.files, cx);
            cx.notify();
        } else if window.is_window_active() {
            self.start(kept, window, cx);
        } else {
            self.show(kept, window, cx);
        }
        self.known.replace(self.kept(cx));
    }

    /// Under which name the client keeps what is written here.
    fn place(&self) -> String {
        let thread = self.thread.as_deref().unwrap_or_default();
        format!("chat.draft/{}/{thread}", self.room.id)
    }
    /// The draft that is written here, also while a message is written anew in its place.
    fn kept(&self, cx: &App) -> Draft {
        match &self.editing {
            // Its files are on their way meanwhile.
            Some((_, before)) => Draft {
                files: self.files.iter().map(Attached::kept).collect(),
                ..before.clone()
            },
            None => self.draft(cx),
        }
    }
    /// Whether something was written here that is not kept yet.
    fn is_ahead(&self, cx: &App) -> bool {
        !self.kept(cx).reads_as(&self.known.borrow())
    }
    /// Keeps the draft, and shows it in the other windows that have this conversation. What an ephemeral conversation
    /// says is never kept.
    pub fn keep(&self, cx: &mut App) {
        let draft = self.kept(cx);
        let known = self.known.replace(draft.clone());
        if self.room.kind() == "ephemeral" || known == draft {
            return;
        }
        if draft.is_empty() && draft.quote.is_none() {
            Workspace::of(cx).drop_own(&self.place());
        } else {
            Workspace::of(cx).keep_own(&self.place(), &draft);
        }
        if !known.reads_as(&draft) {
            drafts::gave(&self.place(), cx);
        }
    }

    /// What is written now.
    pub fn draft(&self, cx: &gpui::App) -> Draft {
        let (text, picks) = self.written(cx);
        let away = |url: &str| self.dismissed.iter().any(|gone| gone == url);
        let links = self.cards.iter().filter(|(url, _)| text.contains(*url));
        let links: Vec<_> = links.collect();
        let keeps = links.iter().any(|(url, _)| away(url)).then(|| {
            let kept = links.iter().filter(|(url, _)| !away(url));
            let kept = kept.map(|(url, card)| chat::message_edit::Link {
                url: (*url).clone(),
                r#ref: again(&card.r#ref),
                target: card.target.as_ref().map(again),
            });
            kept.collect()
        });
        let outside = text::first_outside(&text, &Workspace::of(cx).api.address().to_string());
        Draft {
            picks,
            quote: self.quote.clone(),
            files: self.files.iter().map(Attached::kept).collect(),
            meeting: self.meeting,
            links: keeps,
            preview: match (&self.preview, outside) {
                (_, Some(url)) if away(&url) => Some(None),
                (Some(preview), Some(url)) if preview.url == url => Some(Some(again(preview))),
                _ => None,
            },
            clip: None,
            picture_viewers: None,
            alone: false,
            origin: self.origin.clone(),
            text,
        }
    }

    /// Puts a draft into the field.
    pub fn show(&mut self, draft: Draft, window: &mut Window, cx: &mut Context<Self>) {
        self.show_text(&draft.text, &draft.picks, window, cx);
        self.quote = draft.quote;
        self.origin = draft.origin;
        self.hold(draft.files, cx);
        self.meeting = draft.meeting;
        self.offers = None;
        self.look_up(window, cx);
        cx.notify();
    }

    /// What is here already stays: it may be on its way, or lie on this computer.
    fn hold(&mut self, files: Vec<File>, cx: &App) {
        let mut here = std::mem::take(&mut self.files);
        let now = crate::actions::now(cx);
        let files = files.into_iter().map(|file| {
            let at = here.iter().position(|here| here.kept() == file);
            match at {
                Some(at) => here.remove(at),
                None => Attached::there(file, now),
            }
        });
        self.files = files.collect();
    }

    /// Begins a message with what is already written.
    pub fn start(&mut self, draft: Draft, window: &mut Window, cx: &mut Context<Self>) {
        self.show(draft, window, cx);
        self.field.update(cx, |field, cx| field.focus(window, cx));
    }
    pub fn quote(&mut self, quoted: Quoted, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_editing(window, cx);
        self.quote = Some(quoted);
        self.field.update(cx, |field, cx| field.focus(window, cx));
        self.keep(cx);
        cx.notify();
    }
    /// Has the message bring a new meeting with it.
    pub fn add_meeting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_editing(window, cx);
        self.meeting = true;
        self.field.update(cx, |field, cx| field.focus(window, cx));
        cx.notify();
    }
    pub fn edit(&mut self, post: &Post, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_editing(window, cx);
        let before = self.draft(cx);
        let anew = Draft {
            files: before.files.clone(),
            ..Draft::of(post)
        };
        self.show(anew, window, cx);
        self.editing = Some((post.id.clone(), before));
        self.field.update(cx, |field, cx| field.focus(window, cx));
    }
    /// Goes back to what was being written before a message was written anew.
    pub fn stop_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((_, before)) = self.editing.take() else {
            return false;
        };
        let before = Draft {
            files: self.files.iter().map(Attached::kept).collect(),
            ..before
        };
        self.show(before, window, cx);
        true
    }
    fn give_up(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let quoted = self.quote.is_some() && self.editing.is_none();
        if quoted {
            self.quote = None;
            self.keep(cx);
            cx.notify();
        }
        quoted || self.stop_editing(window, cx)
    }

    pub fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        if self.source().is_empty() {
            self.origin = None;
        }
        self.offer(cx);
        self.look_up(window, cx);
        cx.notify();
    }

    /// After a pause: keeps the draft, and asks what the links in it lead to.
    fn look_up(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.looking = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            this.update(cx, |this, cx| {
                this.keep(cx);
                this.resolve(cx);
            })
            .ok();
        }));
    }
    pub fn unresolved(&self, text: &str, cx: &App) -> Vec<String> {
        let address = Workspace::of(cx).api.address().to_string();
        text::addresses(text)
            .into_iter()
            .map(|place| &text[place])
            .filter(|url| url.starts_with(&address) && !self.cards.contains_key(*url))
            .take(5)
            .map(str::to_owned)
            .collect()
    }

    fn resolve(&mut self, cx: &mut Context<Self>) {
        if self.room.kind() == "ephemeral" {
            return;
        }
        let text = self.source().to_owned();
        let address = Workspace::of(cx).api.address().to_string();
        let urls = self.unresolved(&text, cx);
        if !urls.is_empty() {
            let input = chat::LinkResolveInput {
                urls: urls.clone(),
                conversation: Some(self.room.id.clone()),
            };
            cx.call::<chat::LinkResolve>(input, |this, answer, _| {
                for card in answer.map(|answer| answer.cards).unwrap_or_default() {
                    if let Some(url) = card.url.clone() {
                        this.cards.insert(url, card);
                    }
                }
            });
        }
        let outside = text::first_outside(&text, &address);
        let shows = self.book.read(cx).settings.outside_link_previews != Some(false);
        let Some(url) = outside.filter(|url| shows && !self.dismissed.contains(url)) else {
            self.preview = None;
            return cx.notify();
        };
        if self
            .preview
            .as_ref()
            .is_some_and(|preview| preview.url == url)
        {
            return;
        }
        let input = chat::LinkPreviewInput {
            url,
            conversation: Some(self.room.id.clone()),
        };
        cx.call::<chat::LinkPreview>(input, |this, answer, _| {
            this.preview = answer.ok().and_then(|answer| answer.preview);
        });
    }

    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }
    pub fn is_over(&self) -> bool {
        units(self.source()) > LIMIT
    }
    fn can_send(&self, cx: &gpui::App) -> bool {
        // The first letters of a word that is being put together are something already.
        let nothing =
            self.source().trim().is_empty() && self.field.read(cx).value().trim().is_empty();
        let more = self.editing.is_none() && (!self.files.is_empty() || self.meeting);
        let settled = self.editing.is_some() || self.files.iter().all(Attached::is_ready);
        !self.busy && settled && (!nothing || more) && !self.is_over() && self.room.allows("post")
    }

    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        if !self.can_send(cx) {
            return;
        }
        let mut draft = self.draft(cx);
        if let Some((message, _)) = &self.editing {
            let edits = Some(message.clone());
            draft.files.clear();
            return cx.emit(Written { draft, edits });
        }
        let viewers = self.picture_viewers(cx);
        self.save(None, window, cx, move |this, window, cx| {
            for file in &mut draft.files {
                file.held = None;
            }
            this.check(draft, viewers, window, cx);
        });
    }
    /// Lets a message go, once nothing speaks against it, and begins the next.
    pub fn let_go(&mut self, draft: Draft, window: &mut Window, cx: &mut Context<Self>) {
        if draft.clip.is_some() || draft.alone {
            // It goes by itself. What is written here stays, but for the message that was answered.
            if self.quote == draft.quote {
                self.quote = None;
            }
            self.keep(cx);
            return cx.emit(Written { draft, edits: None });
        }
        self.show(Draft::default(), window, cx);
        self.dismissed.clear();
        self.preview = None;
        self.keep(cx);
        cx.emit(Written { draft, edits: None });
    }

    /// Writes something where the cursor is.
    pub fn insert(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| {
            field.replace(words.to_owned(), window, cx);
            field.focus(window, cx);
        });
        self.changed(window, cx);
    }

    /// Whether the keys go into the field, and not into something that stands over it.
    fn writes(&self, window: &Window, cx: &App) -> bool {
        self.field.focus_handle(cx).is_focused(window)
    }

    fn open_emoji(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.new(|cx| Picker::new(None, window, cx));
        let picked = cx.subscribe_in(&picker, window, |this, _, picked: &Picked, window, cx| {
            this.emoji = None;
            this.insert(&picked.0, window, cx);
        });
        let gone = cx.subscribe_in(&picker, window, |this, _, _: &DismissEvent, _, cx| {
            this.emoji = None;
            cx.notify();
        });
        self.emoji = Some((picker, vec![picked, gone]));
        cx.notify();
    }

    fn paste(&mut self, plain: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.writes(window, cx) {
            return;
        }
        cx.stop_propagation();
        // A clipboard with only HTML has no GPUI item, so handle the action before the field reads it.
        let item = cx
            .read_from_clipboard()
            .unwrap_or_else(|| ClipboardItem { entries: vec![] });
        let files = item.entries.iter().find_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
            _ => None,
        });
        if !plain && let Some(files) = files {
            return self.attach(files, window, cx);
        }
        // Words that were copied with a picture of them are pasted as words.
        self.paste_words(item, plain, window, cx);
    }

    fn paste_options(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paste = self.pen.paste.as_ref()?;
        let plain = paste.plain.is_some();
        let picture = paste.picture.is_some();
        let writer = cx.entity();
        let button = icon_button("paste-options", "assignment", cx.text("chat.paste.options"));
        let menu = button.dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, cx| {
            let option = |name, icon, label, mode| {
                let writer = writer.clone();
                menu_item(name, icon, label).on_click(move |_, window, cx| {
                    writer.update(cx, |this, cx| this.paste_as(mode, window, cx));
                })
            };
            let keep = option(
                "paste-keep",
                "check",
                cx.text("chat.paste.keep"),
                PasteAs::Original,
            );
            let mut menu = menu.item(keep);
            if plain {
                menu = menu.item(option(
                    "paste-plain",
                    "format_clear",
                    cx.text("chat.paste.plain"),
                    PasteAs::Plain,
                ));
            }
            if picture {
                menu = menu.item(option(
                    "paste-picture",
                    "image",
                    cx.text("chat.paste.picture"),
                    PasteAs::Picture,
                ));
            }
            menu
        });
        Some(
            div()
                .relative()
                .named("paste-options")
                .child(menu)
                .into_any_element(),
        )
    }

    /// The message that is answered, or the word that one is written anew.
    fn above(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (icon, words, cancel) = match (&self.editing, &self.quote) {
            (Some(_), _) => ("edit", cx.text("chat.editingMessage"), "chat.cancel"),
            (None, Some(quote)) => {
                let words = format!("{}: {}", quote.name, quote.words);
                ("reply", words.into(), "chat.quote.cancel")
            }
            _ => return None,
        };
        let cancel = icon_button("give-up", "close", cx.text(cancel))
            .on_click(cx.listener(|this, _, window, cx| _ = this.give_up(window, cx)));
        let strip = row()
            .relative()
            .gap(px(8.))
            .ps(px(8.))
            .pb(px(4.))
            .child(
                symbol(icon)
                    .size(px(16.))
                    .text_color(cx.paint().on_surface_variant),
            )
            .child(quiet(words, cx).flex_1().min_w_0().truncate())
            .child(cancel.named("give-up"));
        Some(strip.named("above-field").into_any_element())
    }

    /// The cards the message will carry, each with a way to leave it out.
    fn cards(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let text = self.source();
        let paint = cx.paint();
        let there =
            |url: &str| text.contains(url) && !self.dismissed.iter().any(|gone| gone == url);
        let cards = self.cards.values().filter_map(|card| {
            let url = card.url.clone().filter(|url| there(url))?;
            let name = card.name.clone().unwrap_or_else(|| url.clone());
            Some((url, resource::icon(card, 16., cx), name))
        });
        let preview = self.preview.iter().filter(|preview| there(&preview.url));
        let preview = preview.map(|one| {
            let sign = symbol("language").size(px(16.)).into_any_element();
            (one.url.clone(), sign, one.title.clone())
        });
        let all: Vec<_> = cards.chain(preview).collect();
        let shown = all.into_iter().map(|(url, icon, name)| {
            let away = icon_button(
                ("away", text.len()),
                "close",
                cx.text("chat.linkPreview.remove"),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.dismissed.push(url.clone());
                this.look_up(window, cx);
                cx.notify();
            }));
            row()
                .relative()
                .max_w(px(320.))
                .gap(px(6.))
                .ps(px(8.))
                .border_1()
                .border_color(paint.outline_variant)
                .rounded(px(6.))
                .child(icon)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(name.clone())),
                )
                .child(away.named(format!("away {name}")))
                .named(format!("card {name}"))
        });
        let shown: Vec<_> = shown.collect();
        let strip = row().flex_wrap().gap(px(6.)).p(px(4.)).children(shown);
        (!self.cards.is_empty() || self.preview.is_some()).then(|| strip.into_any_element())
    }

    fn plus(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        let shares = self.room.may("shareFiles", cx).err();
        let makes = self.thread.is_none() && self.editing.is_none() && self.room.is_group();
        let arranges = self.editing.is_none() && arranges(&self.room);
        let label = cx.text("chat.add");
        let meets = Workspace::of(cx).has("meet") && self.editing.is_none();
        let tasks = self.room.is_space() && Workspace::of(cx).has("todos");
        let button = icon_button("add", "add", label);
        let above = Anchor::BottomLeft;
        div()
            .relative()
            .named("add")
            .child(button.dropdown_menu_with_anchor(above, move |menu, _, cx| {
                let closed = shares.is_some();
                let (upload, drive) = (view.clone(), view.clone());
                let menu = menu
                    .item(
                        menu_item("add-file", "attach_file", cx.text("chat.uploadFromDevice"))
                            .disabled(closed)
                            .on_click(move |_, window, cx| {
                                upload.update(cx, |this, cx| this.ask_files(window, cx));
                            }),
                    )
                    .item(
                        menu_item("add-drive", "folder_open", cx.text("chat.addFromDrive"))
                            .disabled(closed)
                            .on_click(move |_, window, cx| {
                                drive.update(cx, |this, cx| this.ask_drive(window, cx));
                            }),
                    );
                let menu = if meets {
                    let view = view.clone();
                    let item = menu_item("add-meeting", "videocam", cx.text("chat.meeting"));
                    menu.item(item.on_click(move |_, window, cx| {
                        view.update(cx, |this, cx| this.add_meeting(window, cx));
                    }))
                } else {
                    menu
                };
                let extras = [
                    (
                        tasks,
                        "add-task",
                        "check_circle",
                        "chat.tasks.new",
                        Extra::Task,
                    ),
                    (
                        makes,
                        "add-poll",
                        "checklist",
                        "chat.poll.create",
                        Extra::Poll,
                    ),
                    (
                        makes,
                        "add-survey",
                        "description",
                        "chat.survey.create",
                        Extra::Survey,
                    ),
                    (
                        arranges,
                        "add-times",
                        "calendar_month",
                        "chat.meeting.arrange",
                        Extra::Meeting,
                    ),
                ];
                let extras = extras.into_iter().filter(|extra| extra.0);
                extras.fold(menu, |menu, (_, name, icon, label, extra)| {
                    let view = view.clone();
                    let item = menu_item(name, icon, cx.text(label));
                    menu.item(
                        item.on_click(move |_, _, cx| view.update(cx, |_, cx| cx.emit(extra))),
                    )
                })
            }))
    }

    fn buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        let speech = self.speech(cx);
        if self
            .speech
            .as_ref()
            .is_some_and(|speech| speech.is_busy(cx))
        {
            return row().w_full().children(speech).into_any_element();
        }
        let plain = self.room.kind() == "ephemeral";
        let editing = self.editing.is_some();
        let format = icon_button("format", "text_fields", cx.text("chat.formatting"))
            .selected(self.formats)
            .when(self.formats, |button| button.bg(cx.theme().button_active))
            .on_click(cx.listener(|this, _, window, cx| {
                this.switch_format(window, cx);
                this.field.update(cx, |field, cx| field.focus(window, cx));
                cx.notify();
            }));
        let emoji = icon_button("emoji", "mood", cx.text("chat.addEmoji"));
        let emoji = Popover::new("emoji-picker")
            .anchor(Anchor::BottomLeft)
            .appearance(false)
            .trigger(emoji.named("emoji"))
            .open(self.emoji.is_some())
            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                if *open {
                    this.open_emoji(window, cx);
                } else {
                    this.emoji = None;
                    cx.notify();
                }
            }))
            .children(self.emoji.as_ref().map(|(picker, _)| picker.clone()));
        let can_send = self.can_send(cx);
        let (icon, label) = match (editing, can_send) {
            (true, _) => ("check", "chat.saveEdit"),
            (_, true) => ("send-fill", "chat.send"),
            _ => ("send", "chat.send"),
        };
        let left = LIMIT as i64 - units(self.source()) as i64;
        let paint = cx.paint();
        let left = (left < 200).then(|| {
            let count = div().text_size(px(12.)).says(left.to_string());
            count.when(left < 0, |count| count.text_color(paint.error))
        });
        // It takes its color only once there is something to send.
        let label = cx.text(label);
        let hint = match self.goes_on() {
            true => format!("{label} ({})", ows_ui::shortcuts::Key::SendFormatted.hint()).into(),
            false => label.clone(),
        };
        let send = hinted_button("send", icon, label, hint)
            .when(can_send, |send| send.primary())
            .disabled(!can_send)
            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)));
        row()
            .w_full()
            .gap(px(2.))
            .children((!plain && !editing).then(|| self.plus(cx)))
            .children((!plain).then(|| format.named("format")))
            .child(emoji)
            .children(self.capture_buttons(cx))
            .children(speech)
            .children(self.paste_options(cx))
            .child(div().flex_1())
            .children(left)
            .child(send.named(if self.thread.is_some() {
                "thread-send"
            } else {
                "send"
            }))
            .into_any_element()
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The conversation may have another name by now.
        let words = if self.formats && !self.source().is_empty() {
            SharedString::default()
        } else {
            hint(&self.room, self.thread.is_some(), cx)
        };
        if words != self.hint {
            self.hint = words.clone();
            self.field
                .update(cx, |field, cx| field.set_placeholder(words, window, cx));
        }
        let paint = cx.paint();
        let height = self.height.clone();
        let measure = canvas(
            move |bounds, _, _| height.set(bounds.size.height),
            |_, _, _, _| {},
        );
        let frame = column()
            .relative()
            .flex_none()
            .pb(px(16.))
            .pt(px(4.))
            .child(measure.absolute().top_0().at_start().size_full());
        if let Some(closed) = self.closed(cx) {
            return frame.child(closed);
        }
        // The colors of the palette may be others by now.
        self.dress(cx);
        let writer = cx.weak_entity();
        let field = Textarea::new(&self.field)
            .appearance(false)
            .bordered(false)
            .aria_label(cx.text("chat.messageField"))
            .token(move |token, window, cx| match writer.upgrade() {
                Some(writer) => writer.update(cx, |this, cx| this.piece(token, window, cx)),
                None => div().into_any_element(),
            });
        let name = if self.thread.is_some() {
            "thread-field"
        } else {
            "field"
        };
        let takes = self.room.allows("shareFiles") && self.editing.is_none();
        let ground = paint.primary_container;
        let boxed = column()
            .relative()
            .p(px(6.))
            .gap(px(2.))
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(12.))
            .bg(paint.surface)
            .when(takes, |frame| {
                frame
                    .drag_over::<ExternalPaths>(move |frame, _, _, _| frame.bg(ground))
                    .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                        this.attach(dropped.paths().to_vec(), window, cx);
                    }))
            })
            .children(self.formats.then(|| self.formats(cx)))
            .children(self.attached(window, cx))
            .child(
                self.editor(
                    div()
                        .relative()
                        .w_full()
                        .line_height(px(20.))
                        .child(self.grounds(cx))
                        .child(field)
                        .named(name)
                        .into_any_element(),
                    cx,
                ),
            )
            .children(self.cards(cx))
            .children(self.recording_panel(cx))
            .child(self.buttons(cx))
            .children(self.offered(window, cx))
            .child(ows_ui::clear::composer())
            .named("composer");
        frame
            .key_context(format::CONTEXT)
            .track_focus(&self.block_focus)
            .capture_key_down(cx.listener(Self::block_key))
            .capture_action(cx.listener(|this, _: &Backspace, window, cx| {
                this.delete_selected_code(window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Delete, window, cx| {
                this.delete_selected_code(window, cx);
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                if this.offers.is_some() {
                    this.walk(-1, cx);
                } else if this.vertical(false, window, cx) {
                    cx.stop_propagation();
                } else if this.writes(window, cx)
                    && !this.is_editing()
                    && this.quote.is_none()
                    && this.files.is_empty()
                    && !this.meeting
                    && this.source().is_empty()
                    && this.field.read(cx).value().is_empty()
                {
                    cx.emit(Extra::EditLast);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.offers.is_some() {
                    this.walk(1, cx);
                } else if this.vertical(true, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, enter: &Enter, window, cx| {
                // Enter goes no further: the field would hand it on, and the system write a line break of its own.
                // In the search of the emoji it is not the message's.
                if !this.writes(window, cx) {
                    return;
                }
                this.settle(window, cx);
                let goes_on = this.goes_on() && !enter.secondary;
                if enter.shift && !goes_on {
                    return;
                }
                let taken = !enter.shift
                    && (this.ends_dictation(true, window, cx) || this.take(window, cx));
                match goes_on {
                    _ if taken => {}
                    // A message with a look has lines: it is sent by the button, or with the main modifier.
                    true => this.break_line(enter.shift, window, cx),
                    false => this.submit(window, cx),
                }
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &Undo, window, cx| {
                if this.writes(window, cx) {
                    this.step(true, window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Redo, window, cx| {
                if this.writes(window, cx) {
                    this.step(false, window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(
                cx.listener(|this, _: &Paste, window, cx| this.paste(false, window, cx)),
            )
            .capture_action(
                cx.listener(|this, _: &format::PastePlain, window, cx| {
                    this.paste(true, window, cx)
                }),
            )
            .capture_action(cx.listener(|this, _: &Copy, window, cx| {
                if this.writes(window, cx) && this.copy(false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Cut, window, cx| {
                if this.writes(window, cx) && this.copy(true, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                // Tab goes on to the buttons, as everywhere else.
                if !this.take(window, cx) && !this.move_cell(false, window, cx) {
                    window.focus_next(cx);
                }
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.offers.take().is_some()
                    || this.ends_dictation(false, window, cx)
                    || this.give_up(window, cx)
                {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Bold, window, cx| {
                this.formats = true;
                this.mark(Mark::Bold, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Italic, window, cx| {
                this.formats = true;
                this.mark(Mark::Italic, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Strike, window, cx| {
                this.formats = true;
                this.mark(Mark::Strike, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Underline, window, cx| {
                this.formats = true;
                this.mark(Mark::Underline, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Bullets, window, cx| {
                this.formats = true;
                this.turn_lines(Line::Bullet, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Numbers, window, cx| {
                this.formats = true;
                this.turn_lines(Line::Number, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Quote, window, cx| {
                this.formats = true;
                this.turn_lines(Line::Quote, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Code, window, cx| {
                this.formats = true;
                this.mark(Mark::Code, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Link, window, cx| {
                this.settle(window, cx);
                this.moved(cx);
                if this.chosen().1.is_empty() {
                    return window.dispatch_action(Box::new(ows_ui::shortcuts::Key::Search), cx);
                }
                this.formats = true;
                this.ask_link(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Dictate, window, cx| this.dictate(window, cx)))
            .on_action(cx.listener(|this, _: &Screenshot, window, cx| this.screenshot(window, cx)))
            .children(self.above(cx))
            .child(boxed)
            .children(self.meeting.then(|| {
                let words = crate::marks::state(cx.text("chat.meeting"), cx);
                let leave = icon_button("no-meeting", "close", cx.text("chat.removeMeeting"));
                let leave = leave.small().on_click(cx.listener(|this, _, _, cx| {
                    this.meeting = false;
                    this.keep(cx);
                    cx.notify();
                }));
                row()
                    .gap(px(4.))
                    .pt(px(6.))
                    .child(signed(words, "video_call"))
                    .child(leave.named("no-meeting"))
            }))
    }
}

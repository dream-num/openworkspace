//! Files on their way into a message: chosen, pasted, dropped, or taken from Drive. They are sent to the workspace at
//! once, and the message waits for them. Before it goes, whoever could not open them is named.

use crate::{
    access,
    capture::draw::{From, MOST_READ, drawn_name, edit, is_picture},
    card::route_of,
    composer::Composer,
    draft::{Draft, File},
    enclose, viewer,
};
use gpui::{
    AnyElement, App, ClipboardItem, Context, Image, IntoElement, ObjectFit, ParentElement,
    RenderImage, Role, Styled, Task, Window, div, img, prelude::*, px, rgb, rgba,
};
use ows_api::chat;
use ows_client::{
    CallError,
    transfer::{self, Destination, media_type},
};
use ows_ui::{
    Answer, Calls, Named, Paints, When, Words, Workspace,
    capture::{Made, Picture, Scrap, capture as computer},
    files, kind,
    parts::{column, icon_button, quiet, row, symbol, toast, toast_note, toast_problem},
    when, work,
};
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

/// As many as one message carries.
const MOST: usize = 20;
/// How large the small picture beside a file's name is, and how many points wide it is kept.
const LOOK: f32 = 28.;
const LOOK_WIDE: u32 = 160;
/// How long a file says that something of it was copied.
const SAYS: Duration = Duration::from_secs(4);

#[derive(Default)]
struct Progress {
    done: AtomicU64,
    total: AtomicU64,
    stop: AtomicBool,
}
enum Step {
    Going(Arc<Progress>),
    There(String),
    Failed(CallError),
}
pub struct Attached {
    key: u64,
    name: String,
    /// What it is in Drive, where it comes from there.
    kind: String,
    /// Where it lies on this computer. One from Drive has none.
    path: Option<PathBuf>,
    size: u64,
    step: Step,
    /// Holds on to a file that was made for the message, which is gone from the computer with it.
    made: Option<Arc<Scrap>>,
    /// What a recording of the screen shows. Its link is given to the person as soon as there is one.
    recorded: Option<Picture>,
    /// What the file shows, small, as soon as it was read.
    look: Option<Arc<RenderImage>>,
    /// What the file says of itself for a moment, and what ends that.
    said: Option<(&'static str, Task<()>)>,
}
/// A file of this computer on its way into the message.
struct New {
    name: String,
    path: PathBuf,
    made: Option<Arc<Scrap>>,
    recorded: Option<Picture>,
}
impl New {
    fn of(name: String, path: PathBuf) -> Self {
        Self {
            name,
            path,
            made: None,
            recorded: None,
        }
    }
    fn made(name: String, made: Arc<Scrap>, recorded: Option<Picture>) -> Self {
        Self {
            name,
            path: made.path().to_owned(),
            made: Some(made),
            recorded,
        }
    }
}
impl Attached {
    /// One that is in the workspace already.
    pub fn there(file: File) -> Self {
        Self {
            key: key(),
            name: file.name,
            kind: file.kind,
            path: None,
            size: 0,
            step: Step::There(file.id),
            made: None,
            recorded: None,
            look: None,
            said: None,
        }
    }
    pub fn ready(&self) -> Option<File> {
        let Step::There(id) = &self.step else {
            return None;
        };
        Some(File {
            id: id.clone(),
            name: self.name.clone(),
            kind: self.kind.clone(),
        })
    }
}
impl Drop for Attached {
    fn drop(&mut self) {
        if let Step::Going(progress) = &self.step {
            progress.stop.store(true, Relaxed);
        }
    }
}
fn key() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Relaxed)
}

impl Composer {
    pub fn ask_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        files::choose(true, window, cx, Self::attach);
    }

    pub fn attach(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let named = paths.into_iter().filter(|path| path.is_file()).map(|path| {
            let name = path.file_name().unwrap_or_default();
            New::of(name.to_string_lossy().into_owned(), path)
        });
        let named = named.collect();
        self.add(named, window, cx);
    }

    /// Pictures from the clipboard have no file yet. Answers how many there were.
    pub fn attach_pictures(
        &mut self,
        pictures: &[Image],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        let folder = std::env::temp_dir().join("open-workspace-pasted");
        let label = cx.text("chat.pastedImage");
        let stamp = cx.clock().now().strftime("%Y-%m-%d %H.%M.%S").to_string();
        let named = pictures.iter().enumerate().filter_map(|(at, picture)| {
            let end = picture.format().extension();
            let more = if at > 0 {
                format!(" ({})", at + 1)
            } else {
                String::new()
            };
            let name = format!("{label} {stamp}{more}.{end}");
            let path = folder.join(format!("{}-{name}", key()));
            std::fs::create_dir_all(&folder).ok()?;
            std::fs::write(&path, picture.bytes()).ok()?;
            Some(New::of(name, path))
        });
        let named: Vec<_> = named.collect();
        let count = named.len();
        self.add(named, window, cx);
        count
    }

    /// A picture that was made here. Answers whether the message takes it.
    pub fn attach_bytes(
        &mut self,
        name: String,
        bytes: &[u8],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let made = Scrap::new("png").and_then(|made| {
            std::fs::write(made.path(), bytes)?;
            Ok(Arc::new(made))
        });
        match made {
            Ok(made) => self.add(vec![New::made(name, made, None)], window, cx),
            Err(error) => {
                eprintln!("a picture cannot be kept: {error}");
                toast_note(cx.text("chat.capture.problem.failed"), window, cx);
                false
            }
        }
    }
    /// A recording of the screen that was made here.
    pub fn attach_recording(
        &mut self,
        name: String,
        made: Made,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add(
            vec![New::made(name, made.file, Some(made.poster))],
            window,
            cx,
        );
    }

    /// Draws on a picture of the message. The new one takes its place, and the file it was made of stays as it is.
    fn edit_picture(&mut self, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.files.iter().find(|file| file.key == key) else {
            return;
        };
        let from = match (&file.path, &file.step) {
            (Some(path), _) => From::Computer(path.clone()),
            (None, Step::There(id)) => From::Workspace(id.clone()),
            _ => return,
        };
        let name = drawn_name(&file.name);
        let view = cx.weak_entity();
        let done = move |picture: Picture, window: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |this, cx| this.replace(key, name, picture, window, cx));
        };
        edit(from, cx.text("chat.capture.done"), done, window, cx);
    }
    fn replace(
        &mut self,
        key: u64,
        name: String,
        picture: Picture,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let written = work::apart(move || picture.png());
        cx.spawn_in(window, async move |this, cx| {
            let bytes = written.await.ok().flatten();
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(bytes) = bytes else {
                    return toast_note(cx.text("chat.capture.problem.failed"), window, cx);
                };
                let at = this.files.iter().position(|file| file.key == key);
                // It may have been taken out, or sent, while somebody drew on it.
                if let Some(at) = at {
                    this.take_out(key, window, cx);
                    if this.attach_bytes(name, &bytes, window, cx) {
                        let last = this.files.len() - 1;
                        this.files[at..=last].rotate_right(1);
                    }
                }
            });
        })
        .detach();
    }

    fn add(&mut self, files: Vec<New>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if files.is_empty() || self.is_editing() {
            return false;
        }
        if let Err(why) = self.room.may("shareFiles", cx) {
            toast(why, window, cx);
            return false;
        }
        if self.files.len() + files.len() > MOST {
            let most = [("max", (MOST as i64).into())];
            toast(cx.text_with("chat.upload.tooMany", &most), window, cx);
            return false;
        }
        for new in files {
            let size = new.path.metadata().map_or(0, |about| about.len());
            let look = new.recorded.as_ref();
            let look = look.map(|poster| poster.small(LOOK_WIDE).image());
            let key = key();
            if look.is_none() && is_picture(&new.name) && size <= MOST_READ {
                self.look_at(key, new.path.clone(), cx);
            }
            let mut file = Attached {
                key,
                name: new.name,
                kind: String::new(),
                path: Some(new.path),
                size,
                step: Step::Going(Arc::default()),
                made: new.made,
                recorded: new.recorded,
                look,
                said: None,
            };
            self.upload(&mut file, window, cx);
            self.files.push(file);
        }
        self.field.update(cx, |field, cx| field.focus(window, cx));
        cx.notify();
        true
    }

    /// Reads a picture of the message to show it beside its name.
    fn look_at(&self, key: u64, path: PathBuf, cx: &mut Context<Self>) {
        let read = work::apart(move || {
            let picture = Picture::read(&std::fs::read(path).ok()?)?;
            Some(picture.small(LOOK_WIDE).image())
        });
        cx.spawn(async move |this, cx| {
            let look = read.await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                if let Some(file) = this.files.iter_mut().find(|file| file.key == key) {
                    file.look = look;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn upload(&self, file: &mut Attached, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = file.path.clone() else {
            return;
        };
        let progress: Arc<Progress> = Arc::default();
        file.step = Step::Going(progress.clone());
        let api = Workspace::of(cx).api.clone();
        let input = chat::UploadPrepareInput {
            conversation: self.room.id.clone(),
        };
        let (name, poster) = (file.name.clone(), file.recorded.clone());
        let job = work::apart(move || -> Answer<Option<String>> {
            let folder = api.call::<chat::UploadPrepare>(&input)?.folder;
            let to = Destination {
                media_type: media_type(&name).map(str::to_owned),
                name: Some(name),
                folder: Some(folder),
                ..Destination::default()
            };
            let poster = poster.and_then(|poster| poster.address(crate::capture::POSTER));
            transfer::upload_shown(&api, &path, &to, poster.as_deref(), |done, total| {
                progress.done.store(done, Relaxed);
                progress.total.store(total, Relaxed);
                !progress.stop.load(Relaxed)
            })
        });
        // What was made for the message stays for as long as it is read.
        let (key, made) = (file.key, file.made.clone());
        cx.spawn_in(window, async move |this, cx| {
            let answer = job.await;
            drop(made);
            this.update_in(cx, |this, _, cx| {
                let file = this.files.iter_mut().find(|file| file.key == key);
                match (file, answer) {
                    (Some(file), Ok(Ok(Some(id)))) => {
                        let recorded = file.recorded.is_some();
                        if recorded {
                            copy_link(&id, cx);
                        }
                        file.step = Step::There(id);
                        if recorded {
                            this.say(key, "chat.capture.linkCopied", cx);
                        }
                    }
                    (Some(file), Ok(Err(error))) => file.step = Step::Failed(error),
                    (Some(file), _) => {
                        file.step = Step::Failed(CallError::Unreadable(String::new()))
                    }
                    // It was taken out of the message just as it arrived.
                    (None, Ok(Ok(Some(id)))) => discard(id, cx),
                    (None, _) => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        // How far it is changes on another thread.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let goes = this.update(cx, |this, cx| {
                    let mut files = this.files.iter();
                    cx.notify();
                    files.any(|file| file.key == key && matches!(file.step, Step::Going(_)))
                });
                if !matches!(goes, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Lets a file say for a moment that something of it was copied. A notice would lie over the buttons of the field,
    /// which are what one needs next.
    fn say(&mut self, key: u64, words: &'static str, cx: &mut Context<Self>) {
        let ends = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAYS).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(file) = this.files.iter_mut().find(|file| file.key == key) {
                    file.said = None;
                    cx.notify();
                }
            });
        });
        if let Some(file) = self.files.iter_mut().find(|file| file.key == key) {
            file.said = Some((words, ends));
            cx.notify();
        }
    }
    /// The same for the file that was attached last.
    pub fn say_of_last(&mut self, words: &'static str, cx: &mut Context<Self>) {
        if let Some(key) = self.files.last().map(|file| file.key) {
            self.say(key, words, cx);
        }
    }

    fn retry(&mut self, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.files.iter().position(|file| file.key == key) else {
            return;
        };
        let mut file = self.files.remove(at);
        self.upload(&mut file, window, cx);
        self.files.insert(at, file);
        cx.notify();
    }

    fn take_out(&mut self, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.files.iter().position(|file| file.key == key) else {
            return;
        };
        let file = self.files.remove(at);
        // What was sent for this message alone goes to Trash. What was taken from Drive stays as it is.
        if let (Some(_), Step::There(id)) = (&file.path, &file.step) {
            discard(id.clone(), cx);
        }
        self.changed(window, cx);
    }

    /// The files of the message, with how far each one is.
    pub fn attached(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.files.is_empty() || self.is_editing() {
            return None;
        }
        let paint = cx.paint();
        let shown = self.files.iter().map(|file| {
            let (key, name) = (file.key, file.name.clone());
            let named = [("name", (&name).into())];
            let away = icon_button(
                ("take-out", key),
                "close",
                cx.text_with("chat.removeAttachment", &named),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.take_out(key, window, cx)))
            .named(format!("take-out {name}"));
            let (lead, share, again) = match &file.step {
                Step::Going(progress) => {
                    let total = progress.total.load(Relaxed).max(1);
                    let share = progress.done.load(Relaxed) as f32 / total as f32;
                    (cx.text("chat.uploading"), Some(share), None)
                }
                Step::There(_) if file.size > 0 => {
                    (when::size(file.size as i64).into(), None, None)
                }
                Step::There(_) => (cx.text("chat.upload.ready"), None, None),
                Step::Failed(error) => {
                    let words = cx.text_with("chat.upload.retryAttachment", &named);
                    let again = icon_button(("again", key), "refresh", words).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.retry(key, window, cx);
                        }),
                    );
                    let problem = cx.problem(error);
                    (problem, None, Some(again.named(format!("again {name}"))))
                }
            };
            let failed = again.is_some();
            let said = file.said.as_ref().filter(|_| !failed);
            let lead = said.map_or(lead, |(words, _)| cx.text(words));
            let draws = file.path.is_some() || file.ready().is_some();
            let draws = draws && computer(cx).is_some() && is_picture(&name);
            let draw = draws.then(|| {
                let words = cx.text_with("chat.capture.editPicture", &named);
                icon_button(("draw", key), "crop", words)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_picture(key, window, cx);
                    }))
                    .named(format!("draw {name}"))
            });
            let link = file
                .ready()
                .filter(|_| file.recorded.is_some())
                .map(|file| {
                    let words = cx.text_with("chat.capture.copyLink", &named);
                    icon_button(("link", key), "content_copy", words)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            copy_link(&file.id, cx);
                            this.say(key, "chat.capture.linkCopied", cx);
                        }))
                        .named(format!("link {name}"))
                });
            let shown = file.ready().filter(|file| viewer::shows(&file.name, None));
            let words = column()
                .id(("look", key))
                .relative()
                .flex_1()
                .min_w_0()
                .when_some(shown, |words, file| {
                    words.cursor_pointer().on_click(move |_, window, cx| {
                        viewer::show(&file.id, file.name.clone().into(), None, window, cx);
                    })
                })
                .child(div().truncate().child(ows_ui::cut::cut(name.clone())))
                .child(
                    quiet(lead.clone(), cx)
                        .id(("lead", key))
                        .role(Role::Status)
                        .aria_label(lead)
                        .truncate()
                        .text_size(px(12.))
                        .when(failed, |lead| lead.text_color(paint.error)),
                );
            let bar = share.map(|share| {
                let whole = div().absolute().left_0().right_0().bottom_0().h(px(2.));
                whole.child(div().h_full().w(gpui::relative(share)).bg(paint.primary))
            });
            row()
                .relative()
                .overflow_hidden()
                .w(px(230.))
                .gap(px(8.))
                .pl(px(8.))
                .py(px(4.))
                .border_1()
                .border_color(if failed {
                    paint.error
                } else {
                    paint.outline_variant
                })
                .rounded(px(8.))
                .child(look_of(file, cx))
                .child(words.named(format!("look {name}")))
                .children(again)
                .children(draw)
                .children(link)
                .child(away)
                .children(bar)
                .named(match &file.step {
                    Step::There(_) => format!("attached {name}"),
                    Step::Going(_) => format!("sending {name}"),
                    Step::Failed(_) => format!("failed {name}"),
                })
        });
        let shown: Vec<_> = shown.collect();
        Some(
            row()
                .flex_wrap()
                .gap(px(6.))
                .p(px(4.))
                .children(shown)
                .into_any_element(),
        )
    }

    /// Asks who could not open what the message shares, and lets it go where nobody is left out.
    pub fn check(&mut self, draft: Draft, window: &mut Window, cx: &mut Context<Self>) {
        let of_drive = |card: &&chat::message_get::Card| {
            matches!(card.r#ref.r#type.as_str(), "drive.file" | "office.link")
        };
        let text = &draft.text;
        let linked = self.cards.iter().filter(|(url, _)| text.contains(*url));
        let linked = linked
            .map(|(_, card)| card)
            .filter(of_drive)
            .map(|card| card.r#ref.id.clone());
        let files = draft.files.iter().map(|file| file.id.clone()).chain(linked);
        let files: Vec<_> = files.collect();
        if files.is_empty() {
            return self.let_go(draft, window, cx);
        }
        self.busy = true;
        let input = chat::FileCheckInput {
            conversation: self.room.id.clone(),
            files,
        };
        cx.call_in::<chat::FileCheck>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(found) => {
                    let room = this.room.clone();
                    access::settle(
                        found,
                        &room,
                        move |this: &mut Self, window, cx| this.let_go(draft.clone(), window, cx),
                        this,
                        window,
                        cx,
                    );
                }
                Err(error) => toast_problem(&error, window, cx),
            }
        });
    }

    /// Asks for files of Drive. They join what is written, or go by themselves.
    pub fn ask_drive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ready = self.files.iter().filter_map(|file| file.ready());
        let there = ready.map(|file| file.id.clone()).collect();
        let room = MOST.saturating_sub(self.files.len());
        // The dialog gives the focus back to where it was, and the menu that asks for it is gone by then.
        self.field.update(cx, |field, cx| field.focus(window, cx));
        enclose::ask(there, room, window, cx, |this, taken, window, cx| {
            let files = taken.files.into_iter().map(|file| File {
                id: file.id,
                name: file.name,
                kind: file.kind,
            });
            if taken.now {
                let draft = Draft {
                    files: files.collect(),
                    alone: true,
                    ..Default::default()
                };
                return this.check(draft, window, cx);
            }
            let left = MOST.saturating_sub(this.files.len());
            this.files.extend(files.take(left).map(Attached::there));
            this.changed(window, cx);
        });
    }
}

/// What a file shows, or the sign of its kind.
fn look_of(file: &Attached, cx: &App) -> AnyElement {
    let Some(look) = &file.look else {
        return kind::mark(kind::of(&file.kind, &file.name), 20., cx).into_any_element();
    };
    // Over a picture, so in the same colours in a light and a dark look.
    let plays = file.recorded.is_some().then(|| {
        let whole = div()
            .absolute()
            .inset_0()
            .rounded(px(6.))
            .bg(rgba(0x00000066));
        whole.flex().items_center().justify_center().child(
            symbol("play_arrow-fill")
                .size(px(18.))
                .text_color(rgb(0xffffff)),
        )
    });
    let picture = img(look.clone()).size_full().rounded(px(6.));
    div()
        .flex_none()
        .relative()
        .size(px(LOOK))
        .child(picture.object_fit(ObjectFit::Cover))
        .children(plays)
        .into_any_element()
}

fn copy_link(id: &str, cx: &App) {
    let link = format!(
        "{}/{}",
        Workspace::of(cx).api.address(),
        route_of(id, "upload")
    );
    cx.write_to_clipboard(ClipboardItem::new_string(link));
}

/// What was uploaded for a message that does not carry it goes to Trash.
fn discard(id: String, cx: &mut Context<Composer>) {
    cx.work(
        move |api| api.call_value("drive.file.trash", &json!({ "id": id })),
        |_, _, _| {},
    );
}

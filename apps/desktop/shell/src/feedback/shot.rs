//! The picture that may go along with what a person tells: one of the client's window or of another part of the screen,
//! a file, or one they paste. The page draws one of itself; a computer asks before anybody sees its screen, so here
//! none goes along that the person did not add, and what is shown is what is sent.

use super::{Feedback, open};
use base64::{Engine, engine::general_purpose::STANDARD};
use gpui::{
    App, ClipboardEntry, ClipboardItem, Context, Div, Image, ObjectFit, RenderImage, SharedString,
    Window, div, img, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt};
use ows_ui::{
    Named, Paints, Sides, Words,
    annotator::annotate,
    capture::{Picture, Trouble, capture, region},
    files,
    parts::{button, column, quiet, row, small_button},
    work,
};
use std::{io::Read, path::Path, sync::Arc, time::Duration};

/// The largest picture the workspace takes, as a file: `PRODUCT_FEEDBACK_MAX_SCREENSHOT_BYTES`.
const MOST: usize = 2 * 1024 * 1024;
/// The largest file that is read for it. It is made smaller then.
const MOST_READ: u64 = 64 * 1024 * 1024;
/// The dialog needs this long until it is gone from the window, which is to be on the picture without it.
const GOES: Duration = Duration::from_millis(350);
const HEIGHT: f32 = 168.;

pub(super) struct Shot {
    picture: Picture,
    shown: Arc<RenderImage>,
    /// The PNG file that is sent.
    file: Vec<u8>,
    pub edited: bool,
}
impl Shot {
    pub fn address(&self) -> String {
        format!("data:image/png;base64,{}", STANDARD.encode(&self.file))
    }
}

/// The picture and its file, made smaller until the workspace takes it. What a camera wrote into a photograph, such as
/// where it was taken, is not in the new file.
fn fitting(mut picture: Picture, most: usize) -> Option<(Picture, Vec<u8>)> {
    loop {
        let file = picture.png()?;
        if file.len() <= most {
            return Some((picture, file));
        }
        let part = (most as f32 / file.len() as f32).sqrt().min(0.95) * 0.95;
        let width = (picture.width as f32 * part) as u32;
        if width == 0 {
            return None;
        }
        picture = picture.small(width);
    }
}

fn read(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = vec![];
    let file = std::fs::File::open(path).ok()?;
    let length = file.take(MOST_READ + 1).read_to_end(&mut bytes).ok()?;
    (length as u64 <= MOST_READ).then_some(bytes)
}

impl Feedback {
    /// Takes the picture that `make` answers, in the background: a large one takes a moment.
    fn add(
        &mut self,
        edited: bool,
        make: impl FnOnce() -> Option<Picture> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.sending || self.reading {
            return;
        }
        (self.reading, self.trouble) = (true, None);
        let made = work::apart(move || {
            let (picture, file) = fitting(make()?, MOST)?;
            Some((picture.clone(), picture.image(), file))
        });
        cx.spawn(async move |this, cx| {
            let made = made.await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                this.reading = false;
                match made {
                    Some((picture, shown, file)) => {
                        this.remove(cx);
                        this.shot = Some(Shot {
                            picture,
                            shown,
                            file,
                            edited,
                        });
                    }
                    None => this.trouble = Some((cx.text("shell.feedback.unread"), None)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn remove(&mut self, cx: &mut App) {
        if let Some(shot) = self.shot.take() {
            cx.drop_image(shot.shown, None);
        }
    }

    /// A picture that was copied. Words are the field's own.
    pub(super) fn paste(&mut self, item: &ClipboardItem, cx: &mut Context<Self>) -> bool {
        let words = |entry: &ClipboardEntry| match entry {
            ClipboardEntry::String(words) => !words.text.trim().is_empty(),
            _ => false,
        };
        let pasted = item.entries.iter().find_map(|entry| match entry {
            ClipboardEntry::Image(image) => Some(Ok(image.clone())),
            ClipboardEntry::ExternalPaths(paths) => paths.paths().first().cloned().map(Err),
            _ => None,
        });
        match pasted {
            Some(_) if item.entries.iter().any(words) => return false,
            Some(Ok(Image { bytes, .. })) => self.add(false, move || Picture::read(&bytes), cx),
            Some(Err(path)) => self.add(false, move || Picture::read(&read(&path)?), cx),
            None => return false,
        }
        true
    }

    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        files::choose(false, window, cx, |this, mut paths, _, cx| {
            if let Some(path) = paths.pop() {
                this.add(false, move || Picture::read(&read(&path)?), cx);
            }
        });
    }

    /// Lets the person choose a window or a part of the screen. The dialog goes for as long: what it covers is mostly
    /// what the picture is to show.
    fn shoot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        window.close_dialog(cx);
        window
            .spawn(cx, async move |cx| {
                cx.background_executor().timer(GOES).await;
                let _ = cx.update(|window, cx| {
                    let done = move |chosen, window: &mut Window, cx: &mut App| {
                        view.update(cx, |this, cx| this.shown_by(chosen, cx));
                        open(view, window, cx);
                    };
                    region::choose(false, done, window, cx);
                });
            })
            .detach();
    }
    fn shown_by(&mut self, chosen: Result<Picture, Trouble>, cx: &mut Context<Self>) {
        let trouble = match chosen {
            Ok(picture) => return self.add(false, move || Some(picture), cx),
            Err(Trouble::Dismissed) => return,
            Err(trouble) => trouble,
        };
        self.trouble = Some(match trouble {
            Trouble::Denied(of) => {
                let settings = capture(cx).and_then(|capture| capture.settings(of));
                (cx.text("shell.feedback.screenDenied"), settings)
            }
            Trouble::Unsupported => (cx.text("shell.feedback.screenNotHere"), None),
            other => {
                eprintln!("no picture of the screen: {other:?}");
                (cx.text("shell.feedback.screenFailed"), None)
            }
        });
    }

    fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shot) = &self.shot else {
            return;
        };
        let view = cx.weak_entity();
        let done = move |picture: Picture, _: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |this, cx| this.add(true, move || Some(picture), cx));
        };
        let action = cx.text("shell.feedback.useEdited");
        annotate(shot.picture.clone(), action, done, window, cx);
    }

    /// What is said of it in the list of what goes along.
    pub(super) fn picture_goes(&self) -> &'static str {
        match &self.shot {
            None => "shell.feedback.screenshotOff",
            Some(shot) if shot.edited => "shell.feedback.screenshotEdited",
            Some(_) => "shell.feedback.screenshotOn",
        }
    }

    pub(super) fn draw_shot(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let waits = self.sending || self.reading;
        let label = div()
            .font_weight(ows_ui::MEDIUM)
            .says(cx.text("shell.feedback.screenshot"));
        let part = column().gap(px(8.)).child(label);
        let trouble = self.trouble.clone().map(|(words, settings)| {
            let leads = settings.map(|address| {
                small_button("screen-settings")
                    .label(cx.text("shell.feedback.screenSettings"))
                    .on_click(move |_, _, cx| cx.open_url(address))
                    .named("screen-settings")
            });
            row()
                .gap(px(8.))
                .child(div().min_w_0().child(ows_ui::fields::problem(words, cx)))
                .children(leads)
        });
        let Some(shot) = &self.shot else {
            let take = capture(cx).map(|_| {
                button("take")
                    .label(cx.text("shell.feedback.take"))
                    .disabled(waits)
                    .on_click(cx.listener(|this, _, window, cx| this.shoot(window, cx)))
                    .named("feedback-take")
            });
            let choose = button("choose")
                .label(cx.text("shell.feedback.choosePicture"))
                .loading(self.reading)
                .disabled(waits)
                .on_click(cx.listener(|this, _, window, cx| this.choose(window, cx)))
                .named("feedback-choose");
            let ways = row().gap(px(8.)).children(take).child(choose);
            return part
                .child(ways)
                .child(quiet(cx.text("shell.feedback.pictureHint"), cx))
                .children(trouble);
        };
        let edited = shot.edited.then(|| {
            div()
                .relative()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(4.))
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container)
                .text_size(px(12.))
                .line_height(px(16.))
                .says(cx.text("shell.feedback.edited"))
                .named("feedback-edited")
        });
        let edit = small_button("edit-picture")
            .label(cx.text("shell.feedback.editPicture"))
            .loading(self.reading)
            .disabled(waits)
            .on_click(cx.listener(|this, _, window, cx| this.edit(window, cx)))
            .named("feedback-edit");
        let remove = small_button("remove-picture")
            .label(cx.text("shell.feedback.removePicture"))
            .disabled(waits)
            .on_click(cx.listener(|this, _, _, cx| {
                this.remove(cx);
                cx.notify();
            }))
            .named("feedback-remove");
        let picture = div()
            .relative()
            .flex()
            .justify_center()
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface_container)
            .child(
                img(shot.shown.clone())
                    .h(px(HEIGHT))
                    .max_w_full()
                    .object_fit(ObjectFit::Contain),
            )
            .named("feedback-picture");
        let below = row()
            .gap(px(8.))
            .child(edit)
            .child(remove)
            .children(edited)
            .child(
                quiet(cx.text("shell.feedback.editHint"), cx)
                    .flex_1()
                    .min_w_0(),
            );
        part.child(picture).child(below).children(trouble)
    }
}

/// Why there is no picture, and where in the system's settings that is changed.
pub(super) type Told = Option<(SharedString, Option<&'static str>)>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_made_as_small_as_the_workspace_takes_it() {
        // Nothing in it repeats, so that its file is as large as it can be.
        let mut seed = 7_u32;
        let mut point = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        let points: Vec<_> = (0..200 * 100 * 4).map(|_| point()).collect();
        let picture = Picture::new(200, 100, points);
        let (same, file) = fitting(picture.clone(), usize::MAX).unwrap();
        assert_eq!(same, picture);
        let most = file.len() / 3;
        let (smaller, file) = fitting(picture, most).unwrap();
        assert!(
            file.len() <= most && file.len() > most / 3,
            "{}",
            file.len()
        );
        assert!(smaller.width.abs_diff(smaller.height * 2) <= 1);
        assert_eq!(Picture::read(&file).unwrap(), smaller);
    }
}

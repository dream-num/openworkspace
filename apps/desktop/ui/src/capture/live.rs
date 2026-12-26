//! Moving pictures as they come: what a camera or a screen shows while it is recorded, and a film that is played.

use super::{Held, Picture, Tell};
use futures_channel::mpsc::{Receiver, channel};
use futures_util::StreamExt;
use gpui::{
    Context, IntoElement, ObjectFit, ParentElement, Render, RenderImage, Styled, Task, Window, div,
    img, prelude::*, px,
};
use std::sync::{Arc, Mutex};

/// How round the corners of a moving picture are. What holds it only cuts straight, so the picture rounds itself.
pub const ROUND: f32 = 12.;

/// The newest picture, drawn.
pub struct Live {
    newest: Arc<Mutex<Option<Picture>>>,
    shown: Option<Arc<RenderImage>>,
    /// As in a mirror: that is how people know themselves.
    mirrored: bool,
    /// Ends the pictures when nobody looks any more.
    held: Option<Held>,
    _wakes: Task<()>,
}

/// Where the pictures go, and what draws them. Whoever sends them is only told where once it is opened.
pub struct Way {
    newest: Arc<Mutex<Option<Picture>>>,
    wakes: Receiver<()>,
}
impl Way {
    pub fn new() -> (Tell<Picture>, Self) {
        let newest = Arc::<Mutex<Option<Picture>>>::default();
        // One wake is enough for any number of pictures: the newest is the one that is drawn.
        let (wake, wakes) = channel::<()>(0);
        let (kept, wake) = (newest.clone(), Mutex::new(wake));
        let sink = Box::new(move |picture| {
            *kept.lock().unwrap() = Some(picture);
            let _ = wake.lock().unwrap().try_send(());
        });
        (sink, Self { newest, wakes })
    }
}

impl Live {
    pub fn new(mut way: Way, mirrored: bool, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            if let Some(shown) = this.shown.take() {
                cx.drop_image(shown, None);
            }
        })
        .detach();
        Self {
            newest: way.newest,
            shown: None,
            mirrored,
            held: None,
            _wakes: cx.spawn(async move |this, cx| {
                while way.wakes.next().await.is_some() {
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }),
        }
    }
    /// Keeps the pictures coming for as long as this is kept.
    pub fn hold(&mut self, held: Held) {
        self.held = Some(held);
    }
    pub fn shows(&self) -> bool {
        self.shown.is_some() || self.newest.lock().unwrap().is_some()
    }
}

fn turned(mut picture: Picture) -> Picture {
    let points = Arc::make_mut(&mut picture.points);
    for row in points.chunks_exact_mut(picture.width as usize * 4) {
        let (dots, _) = row.as_chunks_mut::<4>();
        dots.reverse();
    }
    picture
}

impl Render for Live {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let newest = self.newest.lock().unwrap().take();
        if let Some(newest) = newest {
            let newest = if self.mirrored {
                turned(newest)
            } else {
                newest
            };
            // What was drawn before leaves the memory of the screen with it.
            if let Some(before) = self.shown.replace(newest.image()) {
                cx.drop_image(before, Some(window));
            }
        }
        let shown = self.shown.clone();
        div().size_full().children(shown.map(|shown| {
            img(shown)
                .size_full()
                .rounded(px(ROUND))
                .object_fit(ObjectFit::Contain)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mirror_turns_each_row_around() {
        let row = [[1; 4], [2; 4], [3; 4]];
        let picture = Picture::new(3, 2, [row, row].as_flattened().concat());
        let back = [[3; 4], [2; 4], [1; 4]];
        assert_eq!(
            *turned(picture).points,
            [back, back].as_flattened().concat()
        );
    }
}

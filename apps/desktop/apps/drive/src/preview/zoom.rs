//! A file within a review: a picture as large as the person wants to see it, and what is said where the version that
//! was submitted cannot be read. The page's are in `ReviewFiles.tsx` and `ReviewPreview.tsx`.

use super::*;
use ows_ui::parts::measured;

/// The space around a picture.
const EDGE: f32 = 16.;

/// How large a picture is, where its format says so. A drawing has no size.
pub fn natural(bytes: &[u8]) -> Option<(f32, f32)> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes));
    let (wide, high) = reader.with_guessed_format().ok()?.into_dimensions().ok()?;
    Some((wide as f32, high as f32))
}
/// How large it is drawn: at 100 percent as large as it fits, and never larger than it is.
fn drawn(natural: Option<(f32, f32)>, room: (f32, f32), zoom: u32) -> (f32, f32) {
    let room = ((room.0 - 2. * EDGE).max(1.), (room.1 - 2. * EDGE).max(1.));
    let (wide, high) = natural.unwrap_or(room);
    let fits = (room.0 / wide).min(room.1 / high).min(1.) * zoom as f32 / 100.;
    (wide * fits, high * fits)
}

impl Preview {
    /// Stands in a review, with its pictures at this percentage.
    pub fn zoom_to(&mut self, zoom: u32, cx: &mut Context<Self>) {
        self.zoom = Some(zoom);
        cx.notify();
    }

    pub(super) fn draw_zoomed(&self, picture: &Arc<Image>, cx: &mut Context<Self>) -> AnyElement {
        let room = (self.room.width.into(), self.room.height.into());
        let (wide, high) = drawn(self.natural, room, self.zoom.unwrap_or(100));
        let measured = measured(
            |this: &mut Self, room, cx| {
                if std::mem::replace(&mut this.room, room) != room {
                    cx.notify();
                }
            },
            cx,
        );
        let picture = img(picture.clone())
            .flex_none()
            .w(px(wide))
            .h(px(high))
            .object_fit(ObjectFit::Contain);
        div()
            .relative()
            .size_full()
            .child(measured)
            .child(
                div()
                    .id("picture")
                    .size_full()
                    .overflow_scroll()
                    .bg(cx.paint().surface_container)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .min_w_full()
                            .min_h_full()
                            .w(px(wide + 2. * EDGE))
                            .h(px(high + 2. * EDGE))
                            .child(picture),
                    ),
            )
            .named("picture")
            .into_any_element()
    }

    /// The version could not be read. It is not shown as it is now instead.
    pub(super) fn draw_unread(&self, cx: &mut Context<Self>) -> AnyElement {
        let again = small_button("again")
            .worded(cx.text("drive.preview.retry"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.shown = Loaded::Waiting;
                this.read(cx);
                cx.notify();
            }))
            .named("again");
        let title = match self.seen.version {
            Some(_) => "drive.review.versionMissing",
            None => "drive.noPreviewAvailable",
        };
        self.draw_card(title, Some(again.into_any_element()), cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_fits_first_and_grows_from_there() {
        let large = Some((900., 600.));
        assert_eq!(drawn(large, (482., 1000.), 100), (450., 300.));
        assert_eq!(drawn(large, (482., 1000.), 200), (900., 600.));
        // A small one is not drawn larger than it is until somebody asks for it.
        let small = Some((40., 20.));
        assert_eq!(drawn(small, (482., 1000.), 100), (40., 20.));
        assert_eq!(drawn(small, (482., 1000.), 150), (60., 30.));
        assert_eq!(drawn(None, (132., 82.), 50), (50., 25.));
    }
}

//! The pages of a PDF, one under the other. Each is painted when it comes into view, at the size it is seen in, and
//! forgotten again when it is far away: a book of a thousand pages opens as fast as a letter. Its words can be chosen,
//! copied and found, and its links followed.

mod find;
mod select;
mod text;

use gpui::{
    AnyElement, Bounds, Context, FocusHandle, IntoElement, Pixels, Render, RenderImage,
    SharedString, Size, Task, Window, div, img, point, prelude::*, px, size,
};
use gpui_component::{
    Disableable, VirtualListScrollHandle,
    scroll::{ScrollableElement, ScrollbarAxis},
    v_virtual_list,
};
use hayro::{
    PixmapSettings, RenderCache, RenderSettings, hayro_interpret::InterpreterSettings,
    hayro_syntax::Pdf, vello_cpu::color::palette::css::WHITE,
};
use image::{Frame, RgbaImage};
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    parts::{column, icon_button, measured, quiet, row},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
    sync::Arc,
};
use text::{Reader, Spot};

/// The space around a page, and between two.
const GAP: f32 = 16.;
/// How many pages beyond those in view stay painted.
const NEAR: usize = 4;
const ZOOMS: [f32; 9] = [0.25, 0.5, 0.75, 1., 1.25, 1.5, 2., 3., 4.];
/// The longest side of a painted page, whatever the zoom: about 200 MB of memory at most for one.
const LONGEST: f32 = 7000.;

/// Pages by their number, and where each is in the window.
type Places = Vec<(usize, Bounds<Pixels>)>;

pub struct Pages {
    pdf: Arc<Pdf>,
    /// In points, 72 to an inch, as the file has them.
    sizes: Vec<(f32, f32)>,
    /// The zoom a person chose, or none while a page is as wide as there is room.
    zoom: Option<f32>,
    width: Pixels,
    heights: Rc<Vec<Size<Pixels>>>,
    painted: HashMap<usize, Painted>,
    scroll: VirtualListScrollHandle,
    /// The page to begin with, until it was scrolled to.
    first: Option<usize>,
    /// Hears the keys of whoever shows the pages.
    focus: FocusHandle,
    /// The words of the pages that were read, and what reads the rest.
    words: HashMap<usize, Arc<text::Words>>,
    reads: Option<Task<()>>,
    /// Where the pages are that were drawn last.
    places: Rc<RefCell<Places>>,
    choice: select::Choice,
    find: Option<find::Find>,
}
/// A page as it was painted for a zoom; empty while it is being painted, and where it cannot be.
struct Painted {
    zoom: f32,
    picture: Option<Arc<RenderImage>>,
}

/// Opens a file as a PDF, or tells that it is none that can be read.
pub fn open(bytes: Vec<u8>) -> Option<Arc<Pdf>> {
    // A damaged file must not take the client with it.
    let pdf = catch_unwind(AssertUnwindSafe(|| Pdf::new(bytes)))
        .ok()?
        .ok()?;
    (!pdf.pages().is_empty()).then(|| Arc::new(pdf))
}

fn paint(pdf: &Pdf, page: usize, scale: f32) -> Option<Arc<RenderImage>> {
    let pixmap = catch_unwind(AssertUnwindSafe(|| {
        let page = &pdf.pages()[page];
        let (width, height) = page.render_dimensions();
        let scale = scale.min(LONGEST / width.max(height).max(1.));
        hayro::render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        )
    }))
    .ok()?;
    let (width, height) = (pixmap.width().into(), pixmap.height().into());
    let mut bytes = pixmap.data_as_u8_slice().to_vec();
    // The window takes blue first.
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let picture = RgbaImage::from_raw(width, height, bytes)?;
    Some(Arc::new(RenderImage::new(vec![Frame::new(picture)])))
}

impl Pages {
    pub fn new(pdf: Arc<Pdf>, first: Option<usize>, focus: FocusHandle) -> Self {
        let sizes = pdf
            .pages()
            .iter()
            .map(|page| page.render_dimensions())
            .collect();
        Self {
            pdf,
            sizes,
            zoom: None,
            width: px(0.),
            heights: Rc::default(),
            painted: HashMap::new(),
            scroll: VirtualListScrollHandle::new(),
            first,
            focus,
            words: HashMap::new(),
            reads: None,
            places: Rc::default(),
            choice: select::Choice::default(),
            find: None,
        }
    }

    fn zoom(&self) -> f32 {
        self.zoom.unwrap_or_else(|| {
            let room = f32::from(self.width) - 2. * GAP;
            (room / self.widest()).clamp(0.1, 1.6)
        })
    }
    fn widest(&self) -> f32 {
        self.sizes.iter().map(|size| size.0).fold(1., f32::max)
    }
    /// How wide everything is: the window, or more where a page is wider than it.
    fn breadth(&self) -> Pixels {
        px(self.widest() * self.zoom() + 2. * GAP).max(self.width)
    }
    fn lay_out(&mut self) {
        let zoom = self.zoom();
        self.heights = Rc::new(
            self.sizes
                .iter()
                .map(|(width, height)| size(px(width * zoom), px(height * zoom + GAP)))
                .collect(),
        );
    }
    fn set_zoom(&mut self, zoom: Option<f32>, cx: &mut Context<Self>) {
        let page = self.page();
        self.zoom = zoom;
        self.lay_out();
        // What is wider than the window is seen from its middle.
        let across = (self.width - self.breadth()) / 2.;
        self.scroll.set_offset(point(across, px(0.)));
        self.to_head(page);
        cx.notify();
    }
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let now = self.zoom();
        let next = if by > 0 {
            ZOOMS.iter().find(|zoom| **zoom > now + 0.01)
        } else {
            ZOOMS.iter().rev().find(|zoom| **zoom < now - 0.01)
        };
        if let Some(next) = next {
            self.set_zoom(Some(*next), cx);
        }
    }

    /// The page at the top of what is seen.
    fn page(&self) -> usize {
        let top = -f32::from(self.scroll.offset().y);
        let mut over = 0.;
        for (at, page) in self.heights.iter().enumerate() {
            over += f32::from(page.height);
            // The one that fills most of the upper part.
            if over > top + 0.3 * f32::from(page.height) {
                return at;
            }
        }
        self.heights.len().saturating_sub(1)
    }
    fn turn(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.sizes.len().saturating_sub(1);
        let page = self.page().saturating_add_signed(by).min(last);
        self.go_to(page, cx);
    }
    fn go_to(&mut self, page: usize, cx: &mut Context<Self>) {
        self.to_head(page);
        cx.notify();
    }
    /// Shows a page from its head. The list itself only brings an item into view: of a page taller than the window that
    /// may be its foot.
    fn to_head(&self, page: usize) {
        let before: Pixels = self.heights.iter().take(page).map(|page| page.height).sum();
        let across = self.scroll.offset().x;
        self.scroll.set_offset(point(across, -before));
    }
    fn scroll_by(&mut self, step: f32) {
        let mut at = self.scroll.offset();
        at.y = (at.y - px(step)).clamp(-self.scroll.max_offset().y, px(0.));
        self.scroll.set_offset(at);
    }
    /// Brings a place of a page into view, this far from the top, unless it is there.
    fn show(&mut self, page: usize, spot: Spot, top: f32, cx: &mut Context<Self>) {
        let before: Pixels = self.heights.iter().take(page).map(|page| page.height).sum();
        let at = px(GAP) + before + px(spot.top * self.zoom());
        let seen = -self.scroll.offset().y;
        let room = self.scroll.bounds().size.height;
        if at < seen + px(top / 2.) || at > seen + room - px(top) {
            self.scroll_by(f32::from(at - px(top) - seen));
        }
        // Where the page is wider than the window, across it as well.
        let before = (self.breadth() - px(self.sizes[page].0 * self.zoom())) / 2.;
        let begins = before + px(spot.left * self.zoom());
        let ends = before + px(spot.right * self.zoom());
        let mut offset = self.scroll.offset();
        if begins < -offset.x || ends > self.width - offset.x {
            let most = self.breadth() - self.width;
            offset.x = -(begins - self.width / 2.).clamp(px(0.), most);
            self.scroll.set_offset(offset);
        }
        cx.notify();
    }

    fn draw_page(&mut self, at: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let zoom = self.zoom();
        let scale = zoom * window.scale_factor();
        if self
            .painted
            .get(&at)
            .is_none_or(|painted| painted.zoom != scale)
        {
            // The old picture stays, stretched, until the new one is there.
            let picture = self.painted.remove(&at).and_then(|painted| painted.picture);
            self.painted.insert(
                at,
                Painted {
                    zoom: scale,
                    picture,
                },
            );
            let pdf = self.pdf.clone();
            let is_read = self.words.contains_key(&at);
            cx.work(
                move |_| {
                    let words = (!is_read).then(|| Reader::new(&pdf).read(at));
                    (paint(&pdf, at, scale), words)
                },
                move |this, (picture, words), cx| {
                    if let Some(words) = words {
                        this.take_words(at, Arc::new(words), cx);
                    }
                    if let Some(painted) = this.painted.get_mut(&at)
                        && painted.zoom == scale
                    {
                        painted.picture = picture.or(painted.picture.take());
                        cx.notify();
                    }
                },
            );
        }
        let (width, height) = self.sizes[at];
        let picture = self
            .painted
            .get(&at)
            .and_then(|painted| painted.picture.clone());
        // Another name than the empty paper's, for whoever has to know whether it can be read already.
        let name = if picture.is_some() { "painted" } else { "page" };
        let outline = cx.paint().outline_variant;
        row()
            .w(self.breadth())
            .justify_center()
            .pb(px(GAP))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(width * zoom))
                    .h(px(height * zoom))
                    .border_1()
                    .border_color(outline)
                    // Paper is white, in the dark as well.
                    .bg(gpui::white())
                    .shadow_sm()
                    .children(picture.map(|picture| img(picture).size_full()))
                    .children(self.draw_over(at, cx))
                    .named(format!("{name} {}", at + 1)),
            )
            .into_any_element()
    }
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(first) = self.first.filter(|_| !self.heights.is_empty()) {
            self.first = None;
            let last = self.sizes.len() - 1;
            self.to_head(first.min(last));
        }
        // They say anew where they are as they are drawn.
        self.places.borrow_mut().clear();
        let paint = cx.paint();
        let view = cx.entity();
        let measured = measured(
            |this: &mut Self, room, cx| {
                if (this.width - room.width).abs() > px(1.) {
                    this.width = room.width;
                    this.lay_out();
                    cx.notify();
                }
            },
            cx,
        );
        let (page, count) = (self.page() + 1, self.sizes.len());
        let percent = SharedString::from(format!("{:.0}%", self.zoom() * 100.));
        let button = |id: &'static str, icon: &str, text: &str, cx: &gpui::App| {
            icon_button(id, icon, cx.text(text))
        };
        let bar = row()
            .absolute()
            .bottom(px(16.))
            .w_full()
            .justify_center()
            .child(
                row()
                    .gap(px(4.))
                    .px(px(8.))
                    .h(px(36.))
                    .rounded_full()
                    .occlude()
                    .bg(paint.surface)
                    .border_1()
                    .border_color(paint.outline_variant)
                    .shadow_md()
                    .child(
                        button("page-before", "keyboard_arrow_up", "drive.pages.before", cx)
                            .disabled(page == 1)
                            .on_click(cx.listener(|this, _, _, cx| this.turn(-1, cx)))
                            .named("page-before"),
                    )
                    .child(
                        div()
                            .relative()
                            .says(format!("{page} / {count}"))
                            .named("page"),
                    )
                    .child(
                        button("page-after", "keyboard_arrow_down", "drive.pages.after", cx)
                            .disabled(page == count)
                            .on_click(cx.listener(|this, _, _, cx| this.turn(1, cx)))
                            .named("page-after"),
                    )
                    .child(
                        button("find-open", "search", "drive.pages.find", cx)
                            .on_click(cx.listener(|this, _, window, cx| this.open_find(window, cx)))
                            .named("find-open"),
                    )
                    .child(
                        button("smaller", "zoom_out", "drive.pages.smaller", cx)
                            .on_click(cx.listener(|this, _, _, cx| this.step(-1, cx)))
                            .named("smaller"),
                    )
                    .child(quiet(percent, cx))
                    .child(
                        button("larger", "zoom_in", "drive.pages.larger", cx)
                            .on_click(cx.listener(|this, _, _, cx| this.step(1, cx)))
                            .named("larger"),
                    )
                    .child(
                        button("fit", "fit_screen", "drive.pages.fit", cx)
                            .on_click(cx.listener(|this, _, _, cx| this.set_zoom(None, cx)))
                            .named("fit"),
                    ),
            );
        column()
            .size_full()
            .relative()
            .bg(paint.surface_container)
            .child(measured)
            .child(
                v_virtual_list(
                    view,
                    "pages",
                    self.heights.clone(),
                    |this, range, window, cx| {
                        let near = range.start.saturating_sub(NEAR)..range.end + NEAR;
                        this.painted.retain(|at, _| near.contains(at));
                        range
                            .map(|at| this.draw_page(at, window, cx))
                            .collect::<Vec<_>>()
                    },
                )
                .track_scroll(&self.scroll)
                .pt(px(GAP)),
            )
            .scrollbar(&self.scroll, ScrollbarAxis::Both)
            .child(bar)
            .children(self.draw_find(cx))
            .children(self.draw_hold(cx))
            .named("pages")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page of 200 by 100 points with a red square in its lower left corner.
    pub const LETTER: &str = "%PDF-1.4
1 0 obj <</Type/Catalog/Pages 2 0 R>> endobj
2 0 obj <</Type/Pages/Kids[3 0 R]/Count 1>> endobj
3 0 obj <</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Contents 4 0 R>> endobj
4 0 obj <</Length 23>> stream
1 0 0 rg 0 0 50 50 re f
endstream endobj
trailer <</Root 1 0 R>>
%%EOF";

    #[test]
    fn a_page_is_painted_with_its_colors_the_right_way_up() {
        let pdf = open(LETTER.into()).expect("the letter is a PDF");
        let picture = paint(&pdf, 0, 1.).expect("it has a page");
        let size = picture.size(0);
        assert_eq!((size.width.0, size.height.0), (200, 100));
        let bytes = picture.as_bytes(0).unwrap();
        let pixel = |x: usize, y: usize| &bytes[(y * 200 + x) * 4..][..3];
        assert_eq!(pixel(10, 90), [0, 0, 255], "red, with blue first");
        assert_eq!(pixel(150, 10), [255, 255, 255]);
    }

    /// Two lines, the second in two pieces, with a link to a page and one out of the file.
    const WRITTEN: &str = "%PDF-1.4
1 0 obj <</Type/Catalog/Pages 2 0 R/Dests<</start[3 0 R/Fit]>>>> endobj
2 0 obj <</Type/Pages/Kids[3 0 R]/Count 1>> endobj
3 0 obj <</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Contents 4 0 R/Resources<</Font<</F 5 0 R>>>>
/Annots[<</Type/Annot/Subtype/Link/Rect[10 60 60 80]/A<</S/URI/URI(https://example.com/a)>>>>
<</Type/Annot/Subtype/Link/Rect[10 20 60 40]/Dest[3 0 R/Fit]>>
<</Type/Annot/Subtype/Link/Rect[60 20 90 40]/Dest/start>>]>> endobj
4 0 obj <</Length 95>> stream
BT /F 12 Tf 10 64 Td (Quarterly plan) Tj 0 -40 Td [(Our) -600 (budget)] TJ 0 -14 Td (grows) Tj ET
endstream endobj
5 0 obj <</Type/Font/Subtype/Type1/BaseFont/Helvetica>> endobj
trailer <</Root 1 0 R>>
%%EOF";
    pub fn words() -> text::Words {
        let pdf = open(WRITTEN.into()).expect("it is a PDF");
        Reader::new(&pdf).read(0)
    }

    #[test]
    fn the_words_of_a_page_stand_where_they_are_drawn() {
        let words = words();
        assert_eq!(
            words.said(0..words.len()),
            "Quarterly plan\nOur budget\ngrows"
        );
        // The first line is near the top, from the left edge of its first letter.
        let [line] = words.spots(0..14)[..] else {
            panic!("one line is one place");
        };
        assert!(
            (line.left - 10.).abs() < 0.1 && line.top > 20. && line.bottom < 40.,
            "{line:?}"
        );
        assert!((line.right - 84.).abs() < 6., "{line:?}");
        // A point before a letter's middle is before the letter.
        assert_eq!((words.caret(0., 33.), words.caret(199., 33.)), (0, 14));
        let word = words.around(12., 33., false);
        assert_eq!(words.said(word), "Quarterly");
        let line = words.around(30., 73., true);
        assert_eq!(words.said(line), "Our budget");
    }

    #[test]
    fn words_are_found_whatever_their_case_and_lines() {
        let words = words();
        let said = |asked: &str| {
            let found = words.find(asked).into_iter();
            found
                .map(|of| words.said(of).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(said("PLAN"), ["plan"]);
        assert_eq!(said("budget grows"), ["budget\ngrows"]);
        assert_eq!(said("u").len(), 3);
        assert!(said("nothing").is_empty() && said("  ").is_empty());
    }

    #[test]
    fn links_lead_out_of_the_file_and_within_it() {
        use text::To;
        let links = words().links;
        let to: Vec<_> = links.iter().map(|link| link.to.clone()).collect();
        let named = To::Named(b"start".to_vec());
        assert_eq!(
            to,
            [
                To::Address("https://example.com/a".into()),
                To::Page(0),
                named
            ]
        );
        let spot = links[0].spot;
        assert_eq!(
            (spot.left, spot.top, spot.right, spot.bottom),
            (10., 20., 60., 40.)
        );
        let pdf = open(WRITTEN.into()).unwrap();
        assert_eq!(text::named(&pdf, b"start"), Some(0));
        assert_eq!(text::named(&pdf, b"nowhere"), None);
    }

    #[test]
    fn what_is_no_pdf_is_none() {
        assert!(open(b"not a PDF at all".to_vec()).is_none());
        assert!(open(vec![]).is_none());
    }
}

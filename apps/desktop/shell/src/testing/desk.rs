//! Widgets of the Workbench's desk by themselves, for the tours of the apps that draw them: `OWS_SAMPLE=1` shows them
//! with the made-up content of the dialogs.

use super::{
    shell,
    system::{Allowed, with_system},
};
use gpui::{App, Context, IntoElement, Render, Window, div, prelude::*, px};
use ows_ui::{
    Entry, Language, Named, Page, Paints, Route,
    desk::{Frame, Grid, Laid, Put, Size, Spot, card, ground, place_all, widget},
    page,
    tour::Tour,
};
use std::cell::RefCell;

/// How far the cards are from the edge of the page.
const EDGE: f32 = 24.;

thread_local! {
    static SHOWN: RefCell<(Vec<Put>, f32)> = const { RefCell::new((vec![], 0.)) };
}

/// Opens a window with these widgets, each on its card and as large as on a desk of this width: 1160 is six columns, 800
/// four, and 366 the small square places. Each is named `<id> <size>` for the tour, as `calendar.agenda small`.
/// `entries` are the apps that draw them, and those whose places they lead to.
pub fn desk(
    name: &str,
    look: &str,
    language: Language,
    width: f32,
    entries: Vec<Entry>,
    widgets: &[(&str, Size)],
) -> Option<Tour> {
    let puts: Vec<Put> = (widgets.iter())
        .map(|(id, size)| ((*id).to_owned(), *size))
        .collect();
    let grid = Grid::of(width);
    // Every size of one widget is there at once: a desk itself holds each only once.
    let high = grid.high(place_all(&puts, grid.columns).1);
    SHOWN.with_borrow_mut(|shown| *shown = (puts, width));
    let bench = Entry {
        id: "bench",
        name: "ui.retry",
        module: "workbench",
        routes: &["bench"],
        pinned: true,
        page: page!(Bench),
    };
    let entries = std::iter::once(bench).chain(entries).collect();
    let size = (width + 2. * EDGE + 120., high + 2. * EDGE + 110.);
    // The system tells what is new: a card of the window would lie over the widgets.
    let (shell, _) = with_system(Allowed::Yes, shell(look, language, entries)?);
    let mut tour = Tour::open(name, look, language, size, shell);
    tour.update(|window, cx| ows_ui::open(Route::of(["bench"]), window, cx));
    tour.wait("bench");
    Some(tour)
}

struct Bench {
    grid: Grid,
    tiles: Vec<(String, Frame, Spot, Box<dyn Laid>)>,
}
impl Bench {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (puts, width) = SHOWN.with_borrow(Clone::clone);
        let grid = Grid::of(width);
        let (spots, _) = place_all(&puts, grid.columns);
        let sample = std::env::var("OWS_SAMPLE").is_ok();
        let tiles = puts.into_iter().zip(spots).map(|((id, size), spot)| {
            let widget = widget(&id).unwrap_or_else(|| panic!("no app draws {id}"));
            let frame = grid.frame(&widget, size, sample);
            let tile = (widget.view)(frame, window, cx);
            (format!("{id} {}", size.name()), frame, spot, tile)
        });
        let tiles = tiles.collect();
        Self { grid, tiles }
    }
}
impl Page for Bench {
    fn go(&mut self, _: &Route, _: &mut Window, _: &mut Context<Self>) {}
}
impl Render for Bench {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app: &App = cx;
        let tiles = self.tiles.iter().map(|(name, frame, spot, tile)| {
            let [x, y, _, _] = self.grid.bounds(*spot);
            card(frame, app)
                .absolute()
                .left(px(x + EDGE))
                .top(px(y + EDGE))
                .child(tile.view())
                .named(name.clone())
        });
        div()
            .id("bench")
            .relative()
            .size_full()
            .bg(ground(app))
            .text_color(app.paint().on_surface)
            .children(tiles)
            .named("bench")
    }
}

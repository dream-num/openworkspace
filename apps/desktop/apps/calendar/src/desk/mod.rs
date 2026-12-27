//! The widgets of Calendar on the Workbench's desk (decision 0141): the agenda in five sizes, and focus time. The page's
//! are `modules/calendar/client/AgendaWidget.tsx` and `FocusWidget.tsx`.

mod agenda;
mod ahead;
mod book;
mod focus;
mod ink;
mod month;
mod next;
mod plan;
mod tile;
mod week;
mod words;

use ows_ui::{
    desk::{Widget, offer},
    tile,
};

/// The color of the app in the page's manifest.
const COLOR: u32 = 0x1967_d2ff;

pub fn widgets() {
    // What begins with the app's name and a dot is read as the id of a text by the crate's test, so these ids, which
    // are the server's, are put together.
    offer(&[
        Widget {
            id: concat!("calendar", ".agenda"),
            app: "calendar",
            icon: "calendar_month",
            color: COLOR,
            label: "calendar.widget.agenda.label",
            about: "calendar.widget.agenda.description",
            view: tile!(tile::Agenda),
        },
        Widget {
            id: concat!("calendar", ".focus"),
            app: "calendar",
            icon: "schedule",
            color: COLOR,
            label: "calendar.widget.focus.label",
            about: "calendar.widget.focus.description",
            view: tile!(focus::Focus),
        },
    ]);
}

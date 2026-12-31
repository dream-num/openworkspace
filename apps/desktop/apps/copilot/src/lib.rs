//! The person's secretary: Copilot, the assistant one asks, and the Agent, which works for the person on its own.
//! They share a crate because they share their conversations, their decisions and their skills. The page's apps are
//! `modules/copilot/client`.

mod acted;
mod answer;
mod approvals;
mod ask;
mod asked;
mod at_work;
mod attach;
mod background;
mod beside;
mod bounds;
mod calls;
mod change;
mod change_details;
mod composer;
mod computer;
mod connected;
mod desk;
mod diagram;
mod dictate;
mod drawn;
mod drive;
mod editors;
mod evidence;
mod followup;
mod forward;
mod frame;
mod highlight;
mod instructions;
mod lines;
mod mailbox;
mod material;
mod math;
mod memory;
mod mention;
mod mode;
mod notices;
mod office;
mod on_call;
mod on_screen;
mod order;
mod organize;
mod output;
mod own_model;
mod panel;
mod past;
mod pdf;
mod places;
mod plan;
mod plus;
mod private;
mod profile;
mod proposal;
mod proposed;
mod prose;
mod rating;
mod reader;
mod recovery;
mod references;
mod review;
mod reviewed;
mod rules;
mod said;
mod scheduled;
mod setting;
mod shown;
mod skill_form;
mod skill_text;
mod skills;
mod sources;
mod spoken;
mod steps;
mod summon;
mod talk;
mod tasks;
mod turn;
mod visual;
mod voice;
mod wanted;
mod ways;
mod welcome;
mod who;
mod written;
mod wrong;

mod copilot;
mod own;

/// The programs that the client's own ones are on this computer, for a walk through it.
pub use computer::Means;

use ows_ui::{
    Entry, Route,
    beside::Beside,
    desk::Widget,
    inside::Inside,
    page,
    setup::{Place, SetupPart, Stands},
    tile,
};

fn texts() {
    // The page's own words, and those only this client says.
    ows_ui::texts::add(
        include_str!(concat!(env!("OUT_DIR"), "/en.json")),
        include_str!(concat!(env!("OUT_DIR"), "/zh-CN.json")),
    );
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
}

pub fn copilot() -> Entry {
    texts();
    // The page's skills stand in Studio, which is an app of its own.
    ows_ui::inside::add(Inside {
        app: "flows",
        id: "skills",
        page: frame::board!(skills::Skills::default()),
    });
    // The conversation with the person's own agent is one of Chat's.
    ows_ui::inside::add(Inside {
        app: "chat",
        id: "agent",
        page: page!(private::Private),
    });
    // What it follows up is looked at in the notification that tells of it.
    ows_ui::inside::add(Inside {
        app: "notifications",
        id: "follow-ups",
        page: page!(notices::followups::FollowUps),
    });
    ows_ui::beside::add(Beside {
        id: "copilot",
        name: who::called,
        face: who::face,
        // Its own page, and the conversation with it in Chat.
        whole: |place| {
            let first = place.part(0).unwrap_or_default();
            first == "copilot" || (first, place.part(1)) == ("chat", Some("agent"))
        },
        module: "copilot",
        page: page!(beside::Panel),
    });
    ows_ui::desk::offer(&[Widget {
        id: "copilot.secretary",
        app: "copilot",
        icon: "smart_toy",
        color: 0x0b57_d0ff,
        label: "copilot.widget.secretary.label",
        about: "copilot.widget.secretary.description",
        view: tile!(desk::Secretary),
    }]);
    // Chat shows what the person's own program does for them, where they asked for it.
    ows_ui::program::draws(at_work::draws);
    ows_ui::program::draws_control(drawn::control);
    Entry {
        id: "copilot",
        name: "copilot.name",
        module: "copilot",
        routes: &["copilot"],
        pinned: false,
        page: page!(copilot::Copilot),
    }
}

/// Offers the person's own agent on a new computer, and does the turns of the programs they connected on this one. The
/// client calls it once, when it starts.
pub fn begin(cx: &mut gpui::App) {
    computer::begin(cx);
    SetupPart {
        id: "agent",
        name: "copilot.own.name",
        lead: "copilot.own.setup.lead",
        icon: "app-agent",
        module: "copilot",
        // Everyone but a guest has one, and what it may do can always be said again.
        stands: |cx| match frame::is_member(cx) {
            true => Stands::Waiting,
            false => Stands::Away,
        },
        place: Place::App(|| Route::of(["agent", "profile"])),
    }
    .add(cx);
}

/// The person's own agent. Guests have none: the page says so.
pub fn agent() -> Entry {
    texts();
    ows_ui::workspace::over(calls::ringing);
    ows_ui::voice::summon::shows(summon::capsule);
    Entry {
        id: "agent",
        name: "copilot.own.name",
        module: "copilot",
        routes: &["agent"],
        pinned: false,
        page: page!(own::Own),
    }
}

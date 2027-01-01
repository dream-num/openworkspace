//! An offline visit uses the same shell, entries, capabilities and controls as a connected one.
//! Only the answers and their lifetime differ. No real address, login, store or live connection.

use crate::{Begin, Shell};
use flate2::read::GzDecoder;
use gpui::{Context, Entity, SharedString, Window, div, prelude::*, px};
use gpui_component::button::ButtonVariants;
use ows_client::{Api, Client, Store, api::Answer};
use ows_ui::{
    Entry, Language, Named, Paints, Route, Sides,
    parts::{self, Worded, row, symbol},
};
use serde::Deserialize;
use std::collections::HashMap;

mod files;
mod guidance;
mod visit;

type Header = fn(&str) -> Option<&'static [u8]>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Words {
    follow_ups: [String; 4],
    typing: String,
    today: String,
    progress: String,
    actions: String,
    sample: String,
    test_sound: String,
    assigned: String,
    brand: String,
    materials: String,
    records: String,
    timeline: String,
    media: String,
    design: String,
    declined: String,
    company: String,
    elena: String,
    marcus: String,
    priya: String,
    launch: String,
    budget: String,
    brief: String,
    brief_body: String,
    ask: String,
    reply: String,
    posted: String,
    review: String,
    confirm: String,
    publish: String,
    venue: String,
    stream: String,
    minutes: String,
    rehearsal: String,
    invitation: String,
    agenda: String,
    next: String,
    question: String,
    answer: String,
    summary: String,
    #[serde(default)]
    labels: HashMap<String, String>,
    guidance: guidance::Guidance,
    banner: SharedString,
    reset: SharedString,
    exit: SharedString,
}

fn packed(tag: &str) -> &'static [u8] {
    include!(concat!(env!("OUT_DIR"), "/demo.rs"))
}

pub struct Story {
    visit: visit::Visit,
    guidance: guidance::Guidance,
    api: Api,
    store: Store,
    begin: Begin,
    banner: SharedString,
    reset: SharedString,
    exit: SharedString,
}

impl Story {
    pub fn load(client: &Client, language: Language, cover: Header) -> Answer<Self> {
        let mut words: Words = serde_json::from_reader(GzDecoder::new(packed(language.tag())))
            .map_err(|error| ows_client::CallError::Unreadable(error.to_string()))?;
        let (banner, reset, exit) = (
            words.banner.clone(),
            words.reset.clone(),
            words.exit.clone(),
        );
        ows_ui::texts::add_fallbacks(language, std::mem::take(&mut words.labels));
        let guidance = words.guidance.clone();
        let visit = visit::Visit::start(words, cover);
        let api = Api::offline(client, language.tag(), visit.clone());
        let store = Store::in_memory();
        let begin = Begin::read(&api, &store, false)?;
        Ok(Self {
            visit,
            guidance,
            api,
            store,
            begin,
            banner,
            reset,
            exit,
        })
    }
}

#[derive(Clone, Copy)]
pub enum Finish {
    Reset,
    Exit,
}

pub(crate) struct Banner {
    _arrival: gpui::Task<()>,
    _guidance: gpui::Task<()>,
    banner: SharedString,
    reset: SharedString,
    exit: SharedString,
}

impl gpui::EventEmitter<Finish> for Shell {}

impl Story {
    pub fn open(
        self,
        mut entries: Vec<Entry>,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> Entity<Shell> {
        let Story {
            visit,
            guidance,
            api,
            store,
            begin,
            banner,
            reset,
            exit,
        } = self;
        entries.retain(|entry| {
            matches!(
                entry.id,
                "chat"
                    | "tasks"
                    | "approvals"
                    | "meet"
                    | "drive"
                    | "calendar"
                    | "projects"
                    | "mail"
                    | "copilot"
                    | "workbench"
            )
        });
        for entry in &mut entries {
            entry.pinned = true;
        }
        let shell = cx.new(|cx| Shell::new(api, store, begin, entries, window, cx));
        shell.update(cx, |shell, cx| {
            // Dropping the banner cancels an unfinished arrival on reset or exit.
            let arrival = cx.spawn(async move |_, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(2100))
                    .await;
                visit.deliver();
            });
            shell.demo = Some(Banner {
                _arrival: arrival,
                _guidance: guidance.listen(window, cx),
                banner,
                reset,
                exit,
            });
            shell.go(Route::of(["chat", "c", "launch"]), window, cx);
        });
        shell
    }
}

impl Banner {
    pub(crate) fn draw(&self, cx: &Context<Shell>) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let reset = parts::small_button("demo-reset")
            .ghost()
            .icon(parts::glyph("restart_alt"))
            .worded(self.reset.clone())
            .debug_selector(|| "demo-reset".into())
            .named("demo-reset")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Finish::Reset)));
        let exit = parts::small_button("demo-exit")
            .icon(parts::glyph("logout"))
            .worded(self.exit.clone())
            .debug_selector(|| "demo-exit".into())
            .named("demo-exit")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Finish::Exit)));
        row()
            .flex_none()
            .px(px(18.))
            .py(px(8.))
            .gap(px(10.))
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .child(symbol("info").size(px(18.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(ows_ui::MEDIUM)
                    .says(self.banner.clone()),
            )
            .child(reset)
            .child(exit)
    }
}

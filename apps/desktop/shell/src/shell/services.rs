//! An open workspace keeps the full catalog. Only the entries the server currently offers have a place in the shell.

use super::{At, Shell, menu};
use gpui::{Context, Window};
use ows_api::{
    Capability,
    workspace::{ModuleList, module_list::Module},
};
use ows_client::Api;
use ows_ui::{
    Entry, Workspace,
    apart::alone_at,
    beside,
    offer::{Offer, asking},
    work,
    workspace::ModulesChanged,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

pub(super) fn enabled(modules: Vec<Module>) -> HashSet<String> {
    modules
        .into_iter()
        .filter(|module| module.state == "running" && module.on != Some(false))
        .map(|module| module.id)
        .collect()
}

pub(super) struct Services {
    all: Vec<Entry>,
    pub(super) offers: HashMap<&'static str, Offer>,
    checking: bool,
    again: bool,
}

impl Services {
    pub(super) fn new(all: Vec<Entry>, offers: HashMap<&'static str, Offer>) -> Self {
        Self {
            all,
            offers,
            checking: false,
            again: false,
        }
    }

    pub(super) fn entries(&self, workspace: &Workspace) -> Rc<Vec<Entry>> {
        Rc::new(
            self.all
                .iter()
                .filter(|entry| {
                    (entry.module.is_empty() || workspace.has(entry.module))
                        && self.offers.get(entry.id).is_none_or(|offer| offer.there)
                })
                .cloned()
                .map(|mut entry| {
                    // The shared inbox still handles identity requests without the notification service.
                    if entry.id == "notifications" && !workspace.has("notifications") {
                        entry.name = "notices.request.heading";
                    }
                    entry
                })
                .collect(),
        )
    }
}

struct Answer {
    raw: Value,
    modules: HashSet<String>,
    offers: HashMap<&'static str, Offer>,
}

fn read(api: Api, before: HashSet<String>) -> Option<Answer> {
    let raw = api.call_value(ModuleList::ID, &json!({})).ok()?;
    let modules = enabled(serde_json::from_value(raw.clone()).ok()?);
    let mut offers = HashMap::new();
    if before != modules {
        for one in asking() {
            if let Ok(value) = api.call_value(one.capability, &json!({})) {
                offers.insert(one.app, (one.read)(value));
            }
        }
    }
    Some(Answer {
        raw,
        modules,
        offers,
    })
}

impl Shell {
    /// Only one read at a time. A switch during a read invalidates its answer and requests one more.
    pub(super) fn check_services(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.services.checking {
            self.services.again = true;
            return;
        }
        let workspace = Workspace::of(cx);
        if workspace.api.is_offline() {
            return;
        }
        self.services.checking = true;
        let api = workspace.api.fresh();
        let before = workspace.modules.clone();
        let hub = Workspace::hub(cx);
        cx.spawn_in(window, async move |this, cx| {
            let mut answer = None;
            for delay in [120, 1000] {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let (api, before) = (api.clone(), before.clone());
                answer = work::aside(move || read(api, before)).await.ok().flatten();
                if answer.is_some() {
                    break;
                }
            }
            let _ = this.update_in(cx, |this, window, cx| {
                this.services.checking = false;
                if Workspace::try_of(cx).is_none() || Workspace::hub(cx) != hub {
                    return;
                }
                if std::mem::take(&mut this.services.again) {
                    return this.check_services(window, cx);
                }
                if let Some(answer) = answer {
                    this.apply_services(answer, window, cx);
                }
            });
        })
        .detach();
    }

    fn apply_services(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.global_mut::<Workspace>();
        if workspace.modules == answer.modules {
            return;
        }
        workspace
            .store
            .keep(&workspace.api.address().to_string(), "modules", &answer.raw);
        let changed = ModulesChanged(
            workspace
                .modules
                .symmetric_difference(&answer.modules)
                .cloned()
                .collect(),
        );
        let bell = changed.0.contains("notifications");
        workspace.modules = answer.modules;
        self.services.offers.extend(answer.offers);
        let entries = self.services.entries(workspace);

        // Positions change when a service earlier on the rail comes or goes. Keep existing pages and
        // their drafts by app id. A removed destination in history leads to All apps.
        let old = std::mem::replace(&mut self.entries, entries.clone());
        let index = |at: usize| {
            let id = old[at].id;
            entries.iter().position(|entry| entry.id == id)
        };
        let remap = |at: &At| match at {
            At::App(i) => index(*i).map(At::App),
            At::Alone(place) if alone_at(place, cx).is_none() => None,
            _ => Some(at.clone()),
        };
        let current = remap(&self.at);
        for (at, route) in &mut self.trail {
            if let Some(next) = remap(at) {
                *at = next;
            } else {
                *at = At::All;
                *route = None;
            }
        }
        if current.is_none() {
            self.leave(window, cx);
        }
        self.at = current.clone().unwrap_or(At::All);
        self.with = self.with.and_then(index);
        self.prepared = self
            .prepared
            .take()
            .and_then(|(at, page)| Some((index(at)?, page)));
        self.pages = self
            .pages
            .drain()
            .filter_map(|(at, page)| Some((index(at)?, page)))
            .collect();
        self.places = self
            .places
            .drain()
            .filter_map(|(at, route)| Some((index(at)?, route)))
            .collect();
        menu::invalidate(cx);
        self.counts.update(cx, |counts, cx| {
            counts.services(|id| self.pages.keys().any(|&at| entries[at].id == id), cx);
        });
        if current.is_none() {
            self.show(At::All, None, window, cx);
        }
        if bell {
            self.notices_open = false;
            self.notices
                .update(cx, |notices, cx| notices.services(window, cx));
            if let At::App(at) = self.at
                && entries[at].id == "notifications"
            {
                self.show(self.at.clone(), self.places.get(&at).cloned(), window, cx);
            }
        }
        self.besides = beside::all(cx);
        if self
            .beside
            .is_some_and(|id| !self.besides.iter().any(|one| one.id == id))
        {
            self.put_beside(None, window, cx);
            Workspace::now(cx).update(cx, |now, cx| {
                now.beside = None;
                cx.notify();
            });
        }
        self.panels
            .retain(|id, _| self.besides.iter().any(|one| one.id == *id));
        self.settings
            .update(cx, |settings, cx| settings.services(entries.clone(), cx));
        self.search
            .update(cx, |search, cx| search.services(entries.clone(), cx));
        if let Some(help) = &self.guides.help {
            help.update(cx, |help, cx| {
                help.entries = entries;
                cx.notify();
            });
        }
        Workspace::hub(cx).update(cx, |_, cx| cx.emit(changed));
        cx.refresh_windows();
        cx.notify();
    }
}

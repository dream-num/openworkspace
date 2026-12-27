//! What every part of the app asks for: the categories and rights of the person, the templates, the departments, the
//! names of people, and how many requests wait.

use crate::model::{
    Catalog, Category, CategoryList, Department, Departments, HubItem, HubList, Members, Starter,
    Template, TemplateList, TemplateStarters, Templates,
};
use gpui::{App, AppContext, Context, Entity, EventEmitter, Global, Subscription, WeakEntity};
use ows_api::approvals as api;
use ows_ui::{Calls, Loaded, News, Route, Workspace};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

pub struct About {
    pub catalog: Loaded<Catalog>,
    pub templates: Loaded<Templates>,
    pub starters: Loaded<Vec<Starter>>,
    pub departments: Vec<Department>,
    /// What waits for the person's decision.
    waiting: Vec<HubItem>,
    /// Whether more wait than were asked for.
    more: bool,
    people: BTreeMap<String, String>,
    asked: BTreeSet<String>,
    _heard: [Subscription; 2],
}
/// Something was done that the lists show.
pub struct Moved;
impl EventEmitter<Moved> for About {}

/// The one that is open, and the workspace and the person it is of.
struct Shared(String, WeakEntity<About>);
impl Global for Shared {}

impl About {
    /// The lists and each request that is open have the same one.
    pub fn shared(cx: &mut App) -> Entity<Self> {
        let of = Workspace::of(cx);
        let of = format!("{:?} {}", of.api, of.me.user.id);
        let known = cx.try_global::<Shared>().filter(|shared| shared.0 == of);
        if let Some(known) = known.and_then(|shared| shared.1.upgrade()) {
            return known;
        }
        let new = cx.new(Self::new);
        cx.set_global(Shared(of, new.downgrade()));
        new
    }
    fn new(cx: &mut Context<Self>) -> Self {
        let heard = [
            cx.follow(
                &[
                    "approvals.",
                    "drive.approval",
                    "automation.decision",
                    "workspace.request",
                ],
                Self::read,
            ),
            // Who opened the app without a connection has none of it yet.
            cx.subscribe(&Workspace::hub(cx), |this, _, news, cx| {
                if matches!(news, News::Online(true)) && this.starters.ready().is_none() {
                    this.begin(cx);
                }
            }),
        ];
        let mut this = Self {
            catalog: Loaded::Waiting,
            templates: Loaded::Waiting,
            starters: Loaded::Waiting,
            departments: vec![],
            waiting: vec![],
            more: false,
            people: BTreeMap::new(),
            asked: BTreeSet::new(),
            _heard: heard,
        };
        this.begin(cx);
        this
    }
    fn begin(&mut self, cx: &mut Context<Self>) {
        self.read(cx);
        cx.read::<TemplateStarters>("", api::TemplateStartersInput {}, |this, answer, _| {
            this.starters.take(answer.map(|answer| answer.starters));
        });
        cx.read::<Departments>("", json!({}), |this, answer, _| {
            if let Ok(answer) = answer {
                this.departments = answer.departments;
            }
        });
    }

    /// Reads it again after something was done, and so do the lists.
    pub fn renew(&mut self, cx: &mut Context<Self>) {
        self.read(cx);
        cx.emit(Moved);
    }
    /// How many requests wait for the person, as far as they were counted.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }
    /// The same as it is written where there is room for it: `7`, or `100+` where more wait.
    pub fn waiting_words(&self) -> Option<String> {
        let more = if self.more { "+" } else { "" };
        (!self.waiting.is_empty()).then(|| format!("{}{more}", self.waiting.len()))
    }
    /// What waits after a request that was just decided, and where it is decided.
    pub fn next_after(&self, id: &str) -> Option<(String, Route)> {
        let waits = |item: &HubItem| {
            let file = item.ap3_request_id.as_deref();
            let other = item.id != id && item.subject_ref_id != id && file != Some(id);
            let route = match (item.kind.as_str(), file) {
                ("template", _) => Route::of(["approvals", &item.id]),
                ("file", Some(file)) => Route::of(["requests", file]),
                _ => return None,
            };
            (other && item.can_decide).then(|| (item.title.clone(), route))
        };
        self.waiting.iter().find_map(waits)
    }

    pub fn read(&mut self, cx: &mut Context<Self>) {
        cx.read::<CategoryList>("", api::CategoryListInput {}, |this, answer, _| {
            this.catalog.take(answer);
        });
        let input = api::TemplateListInput {
            include_all: Some(true),
            ..Default::default()
        };
        cx.read::<TemplateList>("", input, |this, answer, _| this.templates.take(answer));
        let input = api::HubListInput {
            view: Some("awaiting_me".into()),
            state: Some("pending".into()),
            limit: Some(100),
            ..Default::default()
        };
        cx.read::<HubList>("waiting", input, |this, answer, _| {
            if let Ok(answer) = answer {
                (this.waiting, this.more) = (answer.items, answer.has_more);
            }
        });
    }

    /// Whether this person manages templates: administrators do, and those a template or its scope names.
    pub fn manages(&self, cx: &App) -> bool {
        let named = self
            .templates
            .ready()
            .is_some_and(|templates| templates.can_manage_templates);
        named || Workspace::of(cx).me.administers()
    }
    pub fn can_order(&self) -> bool {
        self.catalog
            .ready()
            .is_some_and(|catalog| catalog.can_manage)
    }
    pub fn can_analyze(&self) -> bool {
        self.catalog
            .ready()
            .is_some_and(|catalog| catalog.can_analyze)
    }
    /// The templates a request can be made from, as they were published.
    pub fn published(&self) -> Vec<Template> {
        let all = self
            .templates
            .ready()
            .into_iter()
            .flat_map(|all| &all.templates);
        all.filter(|template| template.status == "published")
            .map(Template::as_published)
            .collect()
    }
    pub fn categories(&self) -> &[Category] {
        self.catalog
            .ready()
            .map_or(&[], |catalog| &catalog.categories)
    }
    /// A category's name; one that was removed has only its id.
    pub fn category(&self, id: &str) -> String {
        let known = self.categories().iter().find(|category| category.id == id);
        known.map_or(id, |category| &category.name).to_owned()
    }
    pub fn department(&self, id: &str) -> Option<String> {
        let known = self
            .departments
            .iter()
            .find(|department| department.id == id)?;
        Some(known.name.clone())
    }
    pub fn person(&self, id: &str) -> Option<&String> {
        self.people.get(id)
    }
    /// Asks for the names of people that are known by their ids alone, once each.
    pub fn learn(&mut self, ids: impl IntoIterator<Item = String>, cx: &mut Context<Self>) {
        let ids: Vec<_> = ids
            .into_iter()
            .filter(|id| !id.is_empty() && self.asked.insert(id.clone()))
            .collect();
        if ids.is_empty() {
            return;
        }
        cx.call::<Members>(json!({ "ids": ids }), |this, answer, cx| {
            for member in answer.into_iter().flatten() {
                this.people.insert(member.user_id, member.name);
            }
            cx.notify();
        });
    }
}

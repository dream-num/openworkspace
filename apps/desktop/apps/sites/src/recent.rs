//! What the list of sites goes by: whose each is, when the person opened it and when it changed. The catalog of files
//! has all of it, as for the page's `ProductHome.tsx`.

use crate::{Sites, seen};
use gpui::{App, Context, SharedString};
use ows_api::sites::project_list::{Access, Project as Site};
use ows_ui::{Calls, Language, Loaded, When, Words};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// A site as the catalog of files has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    /// It as a site nobody opened so far: one begins with its first editor, and is only a file before.
    pub site: Site,
    pub created: i64,
    pub modified: i64,
    pub opened: Option<i64>,
    pub owner: String,
    /// The person owns it.
    pub mine: bool,
    pub template: Option<String>,
}
impl File {
    /// The sites among all files, but those in the trash.
    fn all(files: &[Value]) -> HashMap<String, Self> {
        let id = |file: &Value| file["id"].as_str().map(str::to_owned);
        let by_id: HashMap<_, _> = files
            .iter()
            .filter_map(|one| Some((id(one)?, one)))
            .collect();
        let is_kept = |file: &&Value| {
            let up = |file: &&Value| by_id.get(file["parentId"].as_str()?).copied();
            // A folder takes what is in it along.
            let mut line = std::iter::successors(Some(*file), up).take(100);
            line.all(|one| one["trashedAt"].is_null())
        };
        let sites = files.iter().filter(|file| file["kind"] == "site");
        sites.filter(is_kept).filter_map(Self::of).collect()
    }
    fn of(file: &Value) -> Option<(String, Self)> {
        let time = |key: &str| Some(file[key].as_f64()? as i64);
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let (owner, id, modified) = (&file["owner"], text(&file["id"])?, time("modifiedAt")?);
        let may = |what: &str| file["capabilities"][what] == true;
        let site = Site {
            id: id.clone(),
            name: text(&file["name"]).unwrap_or_default(),
            updated_at: Some(modified as f64),
            access: Access {
                can_edit: may("canEdit"),
                can_publish: may("canManageAccess"),
                can_view: may("canRead"),
                can_share: may("canShare"),
                can_manage: may("canManageAccess"),
            },
            ..Default::default()
        };
        let read = Self {
            site,
            created: time("createdAt")?,
            modified,
            opened: time("openedAt"),
            owner: text(&owner["name"]).unwrap_or_default(),
            // A workspace that names no owner has one person.
            mine: owner.is_null() || owner["me"] == true,
            template: text(&file["templateId"]),
        };
        Some((id, read))
    }
}

/// Whose sites are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Owner {
    #[default]
    Anyone,
    Me,
    Others,
}
impl Owner {
    pub const ALL: [Self; 3] = [Self::Anyone, Self::Me, Self::Others];
    pub fn name(self) -> &'static str {
        match self {
            Self::Anyone => "anyone",
            Self::Me => "me",
            Self::Others => "others",
        }
    }
    pub fn text(self, cx: &App) -> SharedString {
        cx.text(&format!("sites.owner.{}", self.name()))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sort {
    #[default]
    Opened,
    Mine,
    Modified,
    Title,
}
impl Sort {
    /// Under which name the client keeps it.
    const KEPT: &str = "sites sort";
    pub const ALL: [Self; 4] = [Self::Opened, Self::Mine, Self::Modified, Self::Title];
    pub fn name(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Mine => "mine",
            Self::Modified => "modified",
            Self::Title => "title",
        }
    }
    pub fn text(self, cx: &App) -> SharedString {
        cx.text(&format!("sites.sort.{}", self.name()))
    }
    pub fn kept(cx: &App) -> Self {
        let kept: Option<String> = ows_ui::Workspace::of(cx).store.choice(Self::KEPT);
        let all = Self::ALL.into_iter();
        let mut all = all.filter(|sort| kept.as_deref() == Some(sort.name()));
        all.next().unwrap_or_default()
    }
    pub fn keep(self, cx: &App) {
        ows_ui::Workspace::of(cx)
            .store
            .choose(Self::KEPT, &self.name());
    }
    fn by_opening(self) -> bool {
        matches!(self, Self::Opened | Self::Title)
    }
}

impl Sites {
    pub(crate) fn read_files(&self, cx: &mut Context<Self>) {
        let work = |api: ows_client::Api| {
            let files: Vec<Value> = api.get("/workspace-api/files").ok()?;
            Some(File::all(&files))
        };
        cx.work(work, |this, files, cx| {
            if let Some(files) = files {
                this.files = files;
                this.complete(cx);
                cx.notify();
            }
        });
    }

    /// Puts the sites that are only files so far among the others. The two lists come in either order, so what no longer
    /// is in them is looked for each time.
    pub(crate) fn complete(&mut self, cx: &mut Context<Self>) {
        let Loaded::Ready(sites) = &mut self.sites else {
            return;
        };
        sites.retain(|site| site.version > 0);
        let known: HashSet<_> = sites.iter().map(|site| site.id.clone()).collect();
        let files = self.files.values().map(|file| &file.site);
        sites.extend(files.filter(|site| !known.contains(&site.id)).cloned());
        let changed = |site: &Site| site.updated_at.unwrap_or_default();
        sites.sort_by(|one, other| changed(other).total_cmp(&changed(one)));
        seen::know(sites, cx);
        // What somebody took away has no details any more.
        let gone = self.detail.as_ref().is_some_and(|detail| {
            let id = detail.read(cx).site();
            !sites.iter().any(|site| site.id == id)
        });
        if gone {
            self.detail = None;
        }
    }

    /// The time a site is ordered by and that stands on it.
    pub(crate) fn activity(&self, site: &Site) -> Option<i64> {
        match self.files.get(&site.id) {
            Some(file) if self.sort.by_opening() => Some(file.opened.unwrap_or(file.created)),
            Some(file) => Some(file.modified),
            None => site.updated_at.map(|at| at as i64),
        }
    }
    /// The same in words, with what happened then.
    pub(crate) fn happened(&self, site: &Site, cx: &App) -> SharedString {
        let what = match self.files.get(&site.id) {
            Some(file) if self.sort.by_opening() && file.opened.is_some() => "sites.time.opened",
            Some(_) if self.sort.by_opening() => "sites.time.created",
            _ => "sites.time.modified",
        };
        format!("{} {}", cx.text(what), self.when(site, cx)).into()
    }
    pub(crate) fn when(&self, site: &Site, cx: &App) -> SharedString {
        let Some(at) = self.activity(site) else {
            return "\u{2014}".into();
        };
        let clock = cx.clock();
        let day = clock.at(at);
        if day.date() == clock.now().date() {
            return clock.time(at).into();
        }
        // With the year, whichever it is.
        let pattern = match cx.language() {
            Language::English => "%b %-d, %Y",
            Language::Chinese => "%Y\u{5e74}%-m\u{6708}%-d\u{65e5}",
        };
        day.strftime(pattern).to_string().into()
    }
    /// Under which heading a site stands in the lines.
    pub(crate) fn section_of(&self, site: &Site, cx: &App) -> &'static str {
        let clock = cx.clock();
        let ago = self.activity(site).map(|at| {
            let days = clock.now().date() - clock.at(at).date();
            days.get_days()
        });
        section(ago)
    }

    pub(crate) fn is_of(&self, site: &Site, owner: Owner) -> bool {
        let mine = self.files.get(&site.id).map(|file| file.mine);
        match owner {
            Owner::Anyone => true,
            Owner::Me => mine == Some(true),
            Owner::Others => mine == Some(false),
        }
    }
}

fn section(days_ago: Option<i32>) -> &'static str {
    match days_ago {
        Some(..=0) => "today",
        Some(1) => "yesterday",
        Some(..=7) => "week",
        Some(..=30) => "month",
        _ => "earlier",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_file_says_whose_it_is_and_when_it_was_opened() {
        let file = json!({
            "id": "s1", "kind": "site", "createdAt": 1.0, "modifiedAt": 3, "openedAt": 2,
            "owner": { "id": "u1", "name": "Grace", "me": false }, "templateId": "folio",
        });
        let (id, read) = File::of(&file).unwrap();
        assert_eq!((id.as_str(), read.owner.as_str()), ("s1", "Grace"));
        assert_eq!((read.created, read.modified, read.opened), (1, 3, Some(2)));
        assert!(!read.mine && read.template.as_deref() == Some("folio"));
        let bare = json!({ "id": "s2", "createdAt": 1, "modifiedAt": 1 });
        assert!(File::of(&bare).unwrap().1.mine);
        assert!(File::of(&json!({ "id": "s3" })).is_none());
    }

    #[test]
    fn what_is_in_the_trash_is_left_out() {
        let of = |id: &str, kind: &str, parent: Value, trashed: Value| {
            json!({ "id": id, "kind": kind, "name": id, "parentId": parent, "createdAt": 1,
                "modifiedAt": 1, "trashedAt": trashed, "capabilities": { "canEdit": true } })
        };
        let files = [
            of("f1", "folder", Value::Null, json!(5)),
            of("s1", "site", Value::Null, Value::Null),
            of("s2", "site", Value::Null, json!(5)),
            of("s3", "site", json!("f1"), Value::Null),
            of("d1", "doc", Value::Null, Value::Null),
        ];
        let all = File::all(&files);
        assert_eq!(all.len(), 1);
        let site = &all["s1"].site;
        assert!(site.version == 0 && site.access.can_edit && !site.access.can_manage);
    }

    #[test]
    fn days_have_the_headings_of_the_page() {
        let of = [0, 1, 2, 7, 8, 30, 31].map(|days| section(Some(days)));
        let all = [
            "today",
            "yesterday",
            "week",
            "week",
            "month",
            "month",
            "earlier",
        ];
        assert_eq!(of, all);
        assert_eq!(section(None), "earlier");
    }
}

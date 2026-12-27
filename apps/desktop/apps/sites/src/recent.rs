//! What the list of sites goes by: whose each is, when the person opened it and when it changed. The catalog of files
//! has all of it, as for the page's `ProductHome.tsx`.

use crate::{Sites, seen};
use gpui::{App, Context, SharedString};
use ows_api::sites::project_list::{Access, Project as Site};
use ows_ui::{
    Calls, Loaded, Words,
    start::recent::{File, happened, section_of, when},
};
use std::collections::HashSet;

/// Under which name the client keeps the order of the sites.
pub const SORT: &str = "sites sort";

/// A file as a site nobody opened so far: one begins with its first editor, and is only a file before.
fn site_of(file: &File) -> Site {
    Site {
        id: file.id.clone(),
        name: file.name.clone(),
        updated_at: Some(file.modified_at),
        access: Access {
            can_edit: file.may("canEdit"),
            can_publish: file.may("canManageAccess"),
            can_view: file.may("canRead"),
            can_share: file.may("canShare"),
            can_manage: file.may("canManageAccess"),
        },
        ..Default::default()
    }
}

impl Sites {
    pub(crate) fn read_files(&self, cx: &mut Context<Self>) {
        let work = |api: ows_client::Api| {
            let files: Vec<serde_json::Value> = api.get("/workspace-api/files").ok()?;
            Some(File::all(&files, "site"))
        };
        cx.work(work, |this, files, cx| {
            if let Some(files) = files {
                let files = files.into_iter().map(|file| (file.id.clone(), file));
                this.files = files.collect();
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
        let files = self.files.values();
        sites.extend(files.filter(|file| !known.contains(&file.id)).map(site_of));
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
            Some(file) => Some(file.activity(self.sort)),
            None => site.updated_at.map(|at| at as i64),
        }
    }
    /// The same in words, with what happened then.
    pub(crate) fn happened(&self, site: &Site, cx: &App) -> SharedString {
        match (self.files.get(&site.id), site.updated_at) {
            (Some(file), _) => file.happened(self.sort, cx),
            (None, Some(at)) => happened("ui.start.modified", at as i64, cx),
            (None, None) => format!("{} \u{2014}", cx.text("ui.start.modified")).into(),
        }
    }
    pub(crate) fn when(&self, site: &Site, cx: &App) -> SharedString {
        let at = self.activity(site);
        at.map_or_else(|| "\u{2014}".into(), |at| when(at, cx))
    }
    /// Under which heading a site stands in the lines.
    pub(crate) fn section_of(&self, site: &Site, cx: &App) -> &'static str {
        let at = self.activity(site);
        at.map_or("earlier", |at| section_of(at, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_file_is_a_site_that_nobody_opened() {
        let file = json!({ "id": "s1", "kind": "site", "capabilities": { "canEdit": true } });
        let site = site_of(&File::all(&[file], "site")[0]);
        assert!(site.version == 0 && site.access.can_edit && !site.access.can_manage);
    }
}

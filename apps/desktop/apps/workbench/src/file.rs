//! A file of the catalog, as far as the things a person answers for show it: `GET /workspace-api/files`.

use ows_ui::route::encode;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct File {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<String>,
    pub drive_id: Option<String>,
    pub trashed_at: Option<f64>,
    pub capabilities: Allowed,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Allowed {
    pub can_manage_access: bool,
}
impl File {
    pub fn link(&self) -> String {
        format!("#/{}/{}", self.kind, encode(&self.id))
    }
}

/// The files that are not in the trash, nor in a folder that is.
pub fn live(files: Vec<File>) -> Vec<File> {
    let above: HashMap<&str, (Option<&str>, bool)> = files
        .iter()
        .map(|file| {
            let parent = file.parent_id.as_deref();
            (file.id.as_str(), (parent, file.trashed_at.is_some()))
        })
        .collect();
    let is_gone = |file: &File| {
        let (mut at, mut seen) = (Some(file.id.as_str()), HashSet::new());
        while let Some(id) = at.filter(|id| seen.insert(*id)) {
            let Some((parent, trashed)) = above.get(id) else {
                return false;
            };
            if *trashed {
                return true;
            }
            at = *parent;
        }
        false
    };
    let gone: HashSet<String> = files
        .iter()
        .filter(|file| is_gone(file))
        .map(|file| file.id.clone())
        .collect();
    let mut files = files;
    files.retain(|file| !gone.contains(&file.id));
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(id: &str, parent: Option<&str>) -> File {
        File {
            id: id.into(),
            parent_id: parent.map(str::to_owned),
            ..Default::default()
        }
    }

    #[test]
    fn what_is_in_the_trash_is_gone_with_all_that_is_in_it() {
        let mut trashed = file("folder", None);
        trashed.trashed_at = Some(1.);
        let files = vec![
            trashed,
            file("inside", Some("folder")),
            file("old", None),
            file("new", Some("elsewhere")),
        ];
        let files = live(files);
        let names: Vec<_> = files.iter().map(|file| file.id.as_str()).collect();
        assert_eq!(names, ["old", "new"]);
    }

    #[test]
    fn a_circle_of_folders_ends() {
        let files = vec![file("a", Some("b")), file("b", Some("a"))];
        assert_eq!(live(files).len(), 2);
    }
}

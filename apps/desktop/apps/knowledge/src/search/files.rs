//! The files the person can see, as far as a search looks at them: what each is, where it is, and which of them the
//! filters leave. The rules are those of `platform/core/src/file-query.ts`, by which Drive finds the same files.

use super::rules::Filters;
use ows_ui::Route;
use serde::Deserialize;
use std::collections::HashMap;

/// A file as the workspace lists it. Its other fields are left where they are.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct File {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<String>,
    /// The shared drive it is in, or is.
    pub drive_id: Option<String>,
    pub modified_at: f64,
    pub trashed_at: Option<f64>,
    pub starred: Option<bool>,
    pub media_type: Option<String>,
    pub owner: Option<Owner>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Owner {
    pub id: String,
    pub name: String,
    pub me: bool,
}

/// What an uploaded file counts as, by what its name ends in.
const UPLOADS: [(&str, &[&str]); 8] = [
    ("doc", &["docx", "doc"]),
    ("sheet", &["xlsx", "xls", "csv", "tsv"]),
    ("slide", &["pptx", "ppt"]),
    ("pdf", &["pdf"]),
    (
        "image",
        &[
            "png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "ico", "svg", "heic",
        ],
    ),
    ("video", &["mp4", "webm", "mov", "m4v", "ogv"]),
    (
        "audio",
        &["mp3", "wav", "ogg", "oga", "m4a", "aac", "flac", "opus"],
    ),
    ("archive", &["zip", "gz", "tgz", "tar", "rar", "7z"]),
];

impl File {
    pub fn is_folder(&self) -> bool {
        matches!(self.kind.as_str(), "folder" | "project")
    }
    pub fn is_upload(&self) -> bool {
        self.kind == "upload"
    }
    pub fn is_starred(&self) -> bool {
        self.starred == Some(true)
    }
    pub fn changed(&self) -> i64 {
        self.modified_at as i64
    }
    pub fn media(&self) -> &str {
        self.media_type.as_deref().unwrap_or_default()
    }
    /// What the name ends in, in lower case.
    pub fn extension(&self) -> String {
        let end = self.name.rsplit_once('.').map(|(_, end)| end);
        let end = end.filter(|end| !end.contains(['/', '\\']));
        end.unwrap_or_default().to_lowercase()
    }
    pub fn route(&self) -> Route {
        let place = if self.is_folder() { &self.kind } else { "file" };
        Route::of([place, &self.id])
    }

    /// The type it has among the filters: `fileTypeOf` of the page.
    pub fn sort(&self) -> &str {
        if self.is_folder() {
            return "folder";
        }
        if !self.is_upload() {
            return &self.kind;
        }
        let end = self.extension();
        let known = UPLOADS
            .iter()
            .find(|(_, ends)| ends.contains(&end.as_str()));
        if let Some((sort, _)) = known {
            return sort;
        }
        match self.media().split_once('/') {
            Some(("application", "pdf")) => "pdf",
            Some(("image", _)) => "image",
            Some(("video", _)) => "video",
            Some(("audio", _)) => "audio",
            _ => "file",
        }
    }
    /// A workspace without accounts names no owner: everything is its one person's.
    fn is_mine(&self) -> bool {
        self.owner.as_ref().is_none_or(|owner| owner.me)
    }
    fn is_of(&self, owner: &str) -> bool {
        match owner {
            "me" => self.is_mine(),
            "-me" => !self.is_mine(),
            id => self.owner.as_ref().is_some_and(|owner| owner.id == id),
        }
    }
    fn place(&self) -> &'static str {
        if self.drive_id.is_some() {
            "shared-drives"
        } else if self.is_mine() {
            "my-files"
        } else {
            "shared-with-me"
        }
    }
    fn fits(&self, filters: &Filters) -> bool {
        let any = |filter: &str, fits: &dyn Fn(&str) -> bool| filter.is_empty() || fits(filter);
        (!filters.starred || self.is_starred())
            && any(&filters.kind, &|kind| self.sort() == kind)
            && any(&filters.owner, &|owner| self.is_of(owner))
            && any(&filters.location, &|place| self.place() == place)
    }
}

/// All of them, by their ids.
#[derive(Debug, Default)]
pub struct Files {
    all: Vec<File>,
    by_id: HashMap<String, usize>,
    /// Whether each file, or a folder over it, is in the trash.
    trashed: Vec<bool>,
}
impl Files {
    pub fn new(all: Vec<File>) -> Self {
        let by_id = all.iter().enumerate();
        let by_id: HashMap<_, _> = by_id.map(|(at, file)| (file.id.clone(), at)).collect();
        let over = |file: &&File| Some(&all[*by_id.get(file.parent_id.as_ref()?)?]);
        let trashed = all.iter().map(|file| {
            // More steps than there are files can only be a circle.
            let mut way = std::iter::successors(Some(file), over).take(all.len());
            way.any(|file| file.trashed_at.is_some())
        });
        let trashed = trashed.collect();
        Self {
            all,
            by_id,
            trashed,
        }
    }
    pub fn get(&self, id: &str) -> Option<&File> {
        self.by_id.get(id).map(|at| &self.all[*at])
    }
    /// Those the filters leave, and none that was thrown away.
    pub fn left<'a>(&'a self, filters: &'a Filters) -> impl Iterator<Item = &'a File> {
        let all = self.all.iter().zip(&self.trashed);
        all.filter_map(|(file, trashed)| (!trashed && file.fits(filters)).then_some(file))
    }
    /// Everyone else whose files the person has, by their names.
    pub fn owners(&self) -> Vec<(String, String)> {
        let owners = self.all.iter().filter_map(|file| file.owner.as_ref());
        let owners = owners.filter(|owner| !owner.me && !owner.name.is_empty());
        let owners: HashMap<_, _> = owners.map(|owner| (&owner.id, &owner.name)).collect();
        let mut owners: Vec<_> = owners.into_iter().collect();
        owners.sort_by_key(|(id, name)| (name.to_lowercase(), *id));
        let own = |(id, name): (&String, &String)| (id.clone(), name.clone());
        owners.into_iter().map(own).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upload_is_what_its_name_says_and_then_its_type() {
        let of = |kind: &str, name: &str, media: &str| {
            let file = File {
                kind: kind.into(),
                name: name.into(),
                media_type: Some(media.into()),
                ..File::default()
            };
            file.sort().to_owned()
        };
        assert_eq!(of("upload", "Forecast.XLSX", ""), "sheet");
        assert_eq!(of("upload", "scan", "application/pdf"), "pdf");
        assert_eq!(of("upload", "memo", "audio/mpeg"), "audio");
        assert_eq!(of("upload", "notes.md", "text/markdown"), "file");
        assert_eq!(of("smartdoc", "Plan.pdf", ""), "smartdoc");
        assert_eq!(of("project", "Marketing", ""), "folder");
    }

    #[test]
    fn a_circle_of_folders_ends() {
        let folder = |id: &str, over: &str| File {
            id: id.into(),
            kind: "folder".into(),
            parent_id: Some(over.into()),
            ..File::default()
        };
        let files = Files::new(vec![folder("a", "b"), folder("b", "a")]);
        assert_eq!(files.left(&Filters::default()).count(), 2);
    }
}

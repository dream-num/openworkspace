//! Where the files of a request are read before it is decided. An approval is about what was submitted, so each file is
//! named with the version that was recorded then and is never shown as it is now without saying so. Drive draws the
//! place. What leads to it is made here, so that no app opens such a file by its plain address.

use crate::Route;

/// How the addresses begin.
pub const UNDER: [&str; 2] = ["drive", "review"];

/// A file as it was submitted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Submitted {
    pub file: String,
    /// None where nobody recorded which one it was.
    pub version: Option<i64>,
}
impl Submitted {
    pub fn new(file: impl Into<String>, version: Option<i64>) -> Self {
        Self {
            file: file.into(),
            version,
        }
    }
}

/// What is read there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// The file that is seen first.
    pub at: String,
    /// The one the request is about, where it is about a file. The others are attached to it.
    pub main: Option<String>,
    /// Those of the request in their order. Empty for an approval: Drive knows what belongs to it.
    pub files: Vec<Submitted>,
    /// The approval of a file that is decided beside it.
    pub approval: Option<String>,
}

impl Reading {
    /// The files of a request that is decided elsewhere.
    pub fn of(at: impl Into<String>, main: Option<String>, files: Vec<Submitted>) -> Self {
        Self {
            at: at.into(),
            main,
            files,
            approval: None,
        }
    }
    /// An approval of a file, with its decision.
    pub fn approval(file: impl Into<String>, approval: impl Into<String>) -> Self {
        let file = file.into();
        Self {
            at: file.clone(),
            main: Some(file),
            files: vec![],
            approval: Some(approval.into()),
        }
    }

    /// Read from an address, or None where it is no such place.
    pub fn read(route: &Route) -> Option<Self> {
        let under = route.path.iter().map(String::as_str).take(2);
        let first = route.part(2).filter(|_| under.eq(UNDER))?.to_owned();
        let listed = route.get("files").unwrap_or_default().split(',');
        let listed = listed.filter_map(|one| {
            let (file, version) = one.rsplit_once(':')?;
            Some(Submitted::new(file, version.parse().ok()))
        });
        let approval = route.get("approval").map(str::to_owned);
        Some(Self {
            at: route.get("at").unwrap_or(&first).to_owned(),
            main: route
                .get("main")
                .map(str::to_owned)
                .or_else(|| approval.is_some().then(|| first.clone())),
            files: listed.collect(),
            approval,
        })
    }

    pub fn route(&self) -> Route {
        let place = |file: &str| Route::of([UNDER[0], UNDER[1], file]);
        if let (Some(approval), Some(main)) = (&self.approval, &self.main) {
            let route = place(main).with("approval", approval.as_str());
            return match self.at == *main {
                true => route,
                false => route.with("at", self.at.as_str()),
            };
        }
        let files: Vec<_> = self
            .files
            .iter()
            .map(|one| {
                let version = one.version.map(|number| number.to_string());
                format!("{}:{}", one.file, version.unwrap_or_default())
            })
            .collect();
        let route = place(&self.at).with("files", files.join(","));
        match &self.main {
            Some(main) => route.with("main", main.as_str()),
            None => route,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_says_which_version_was_submitted() {
        let files = vec![
            Submitted::new("plan", Some(3)),
            Submitted::new("photo", None),
        ];
        let reading = Reading::of("photo", Some("plan".into()), files);
        let route = reading.route();
        assert_eq!(
            route.to_string(),
            "#/drive/review/photo?files=plan:3%2Cphoto:&main=plan"
        );
        assert_eq!(Reading::read(&route), Some(reading.clone()));
        let written = Route::parse(&route.to_string(), "https://work.example.com");
        assert_eq!(written.as_ref().and_then(Reading::read), Some(reading));
    }

    #[test]
    fn an_approval_knows_its_files_itself() {
        let mut reading = Reading::approval("plan", "a1");
        assert_eq!(
            reading.route().to_string(),
            "#/drive/review/plan?approval=a1"
        );
        reading.at = "photo".into();
        assert_eq!(
            reading.route().to_string(),
            "#/drive/review/plan?approval=a1&at=photo"
        );
        assert_eq!(Reading::read(&reading.route()), Some(reading));
        assert_eq!(Reading::read(&Route::of(["drive", "preview", "a"])), None);
    }
}

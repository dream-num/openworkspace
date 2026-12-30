//! What leads into the client from outside: a link of the page, one that only names a workspace, and what the person
//! opened in the sync folder, which names a document or a file that is only in Drive. All may come from anyone, so all are read strictly.

use ows_client::{Address, Link, link::workspace_of};
use ows_sync::link::{DocumentLink, may_be};
use std::path::PathBuf;
use url::Url;

pub enum Arriving {
    Link(Link),
    /// A workspace for the person to sign in to, as the page hands it to somebody who has just installed the client.
    Workspace(Address),
    Document(DocumentLink),
    Office(PathBuf),
}

impl Arriving {
    /// Reads what the system hands over: a link's address, or a file as a path or an address of its own.
    pub fn read(words: &str) -> Option<Self> {
        if let Some(link) = Link::parse(words) {
            return Some(Self::Link(link));
        }
        if let Some(address) = workspace_of(words) {
            return Some(Self::Workspace(address));
        }
        let path = path(words)?;
        let about = path.metadata().ok()?;
        let name = path.file_name()?.to_str()?;
        if about.is_file() && ows_client::gate::local::kind(&path).is_some() {
            return Some(Self::Office(path));
        }
        if !about.is_file() || !may_be(name, about.len()) {
            return None;
        }
        DocumentLink::read(&std::fs::read(&path).ok()?).map(Self::Document)
    }

    /// The same words for a client that runs already, and in another folder.
    pub fn words(argument: String) -> Option<String> {
        match Self::read(&argument)? {
            Self::Link(_) | Self::Workspace(_) => Some(argument),
            Self::Office(_) | Self::Document(_) => Some(
                std::path::absolute(path(&argument)?)
                    .ok()?
                    .to_str()?
                    .to_owned(),
            ),
        }
    }
}

fn path(words: &str) -> Option<PathBuf> {
    // A file handed over by the shell must never initiate access to a network share.
    if words.starts_with(r"\\") || words.starts_with("//") {
        return None;
    }
    match Url::parse(words) {
        Ok(url) if url.scheme() == "file" && url.host_str().is_some() => None,
        Ok(url) if url.scheme() == "file" => url.to_file_path().ok(),
        // `C:\Work` reads as an address too.
        _ => (!words.is_empty()).then(|| PathBuf::from(words)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_that_names_a_workspace_hands_nothing_over() {
        let link = "open-workspace://workspace?server=https%3A%2F%2Fwork.example";
        let Some(Arriving::Workspace(address)) = Arriving::read(link) else {
            panic!("the link was not read");
        };
        assert_eq!(address.name(), "work.example");
        assert_eq!(Arriving::words(link.into()).as_deref(), Some(link));
        for other in [
            "",
            "?server=",
            "?server=work.example",
            "?server=https%3A%2F%2Fa&server=b",
        ] {
            assert!(Arriving::read(&format!("open-workspace://workspace{other}")).is_none());
        }
    }

    #[test]
    fn local_office_open_requests_do_not_treat_remote_urls_as_files() {
        let file = std::env::temp_dir().join(format!("ows open {}.XLSX", ows_client::new_id()));
        std::fs::write(&file, b"content is read only after sign in").unwrap();
        for words in [
            file.to_str().unwrap().to_owned(),
            Url::from_file_path(&file).unwrap().to_string(),
        ] {
            assert!(matches!(Arriving::read(&words), Some(Arriving::Office(path)) if path == file));
            assert_eq!(Arriving::words(words).as_deref(), file.to_str());
        }
        std::fs::remove_file(file).unwrap();
        for words in [
            "file://remote/share/test.xlsx",
            "//remote/test.docx",
            r"\\remote\test.pptx",
        ] {
            assert!(path(words).is_none());
        }
    }

    #[test]
    fn a_document_of_the_sync_folder_is_read_by_path_and_by_address() {
        let folder = std::env::temp_dir().join(format!("ows arriving {}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let document = DocumentLink::new("https://work.example", "sheet-1", "sheet");
        let file = folder.join("Budget 2027.owlink");
        std::fs::write(&file, document.write()).unwrap();
        for words in [
            file.to_str().unwrap().to_owned(),
            Url::from_file_path(&file).unwrap().to_string(),
        ] {
            assert!(
                matches!(Arriving::read(&words), Some(Arriving::Document(read)) if read == document),
                "{words}"
            );
            assert_eq!(Arriving::words(words).as_deref(), file.to_str());
        }
        // What stands for a file whose bytes are only in Drive.
        let away = folder.join("Report.pdf.indrive");
        let report = DocumentLink::to_file("https://work.example", "report-1");
        std::fs::write(&away, report.write()).unwrap();
        assert!(matches!(
            Arriving::read(away.to_str().unwrap()),
            Some(Arriving::Document(read)) if read == report && read.kind == "file"
        ));
        // Neither another file of that form nor one that only has the name.
        let other = folder.join("Budget.json");
        std::fs::write(&other, document.write()).unwrap();
        let empty = folder.join("Empty.owlink");
        std::fs::write(&empty, "{}").unwrap();
        for file in [other, empty, folder.join("Gone.owlink"), folder.clone()] {
            assert!(Arriving::read(file.to_str().unwrap()).is_none(), "{file:?}");
        }
        assert!(Arriving::read("").is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

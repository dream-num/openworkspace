//! What stands in the folder for a document that has no bytes of its own: a sheet, a form, a site. It is a small file
//! that names the workspace and the document. The client opens it there; it holds nothing else, so that a renamed or
//! edited document does not change it.

use serde::{Deserialize, Serialize};

/// The ending the client's package registers. One for every kind, since modules bring their own kinds.
pub const ENDING: &str = "owlink";
/// The ending of what stands for a file whose bytes are only in Drive (`stand.rs`): "Report.pdf.indrive".
pub const IN_DRIVE: &str = "indrive";
/// What such a one says its kind is.
const FILE: &str = "file";
/// Larger than this is no link of ours.
pub const MOST: u64 = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentLink {
    /// The version of this file's form.
    open_workspace: u32,
    /// The workspace's address, as `https://work.example`.
    pub address: String,
    pub file: String,
    /// The kind of the document, for an icon: `sheet`, `doc`, `form`.
    pub kind: String,
}

impl DocumentLink {
    pub fn new(address: &str, file: &str, kind: &str) -> Self {
        Self {
            open_workspace: 1,
            address: address.to_owned(),
            file: file.to_owned(),
            kind: kind.to_owned(),
        }
    }

    /// What stands for a file. It says nothing of its version, so that it stays as it is while the file changes.
    pub fn to_file(address: &str, file: &str) -> Self {
        Self::new(address, file, FILE)
    }

    pub fn write(&self) -> Vec<u8> {
        let mut text = serde_json::to_vec_pretty(self).expect("a link is plain data");
        text.push(b'\n');
        text
    }

    /// Reads a file someone gives the client to open. It may come from anywhere: the id is only letters, digits and
    /// dashes, and the caller opens it only in the workspace it is connected to.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let link: Self = serde_json::from_slice(bytes).ok()?;
        let plain = |id: &str| {
            !id.is_empty()
                && id.len() <= 128
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
        };
        (link.open_workspace == 1 && plain(&link.file)).then_some(link)
    }

    /// Whether it stands for a file whose bytes are in Drive, and not for a document that has none.
    pub fn is_of_file(&self) -> bool {
        self.kind == FILE
    }
}

/// Whether a file could be a link, or stand for a file, by its name and size.
pub fn may_be(name: &str, size: u64) -> bool {
    let ends = |ending| without(name, ending).is_some();
    size <= MOST && (ends(ENDING) || ends(IN_DRIVE))
}

/// The name without this ending, where it has it.
pub fn without<'a>(name: &'a str, ending: &str) -> Option<&'a str> {
    let (stem, own) = name.rsplit_once('.')?;
    (own.eq_ignore_ascii_case(ending) && !stem.is_empty()).then_some(stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_a_document_and_nothing_else_is_one() {
        let link = DocumentLink::new("https://work.example", "sheet-1", "sheet");
        assert_eq!(DocumentLink::read(&link.write()), Some(link.clone()));
        for other in [
            r#"{"openWorkspace":1,"address":"https://a","file":"../../x","kind":"doc"}"#,
            r#"{"openWorkspace":2,"address":"https://a","file":"x","kind":"doc"}"#,
            "[InternetShortcut]",
        ] {
            assert_eq!(DocumentLink::read(other.as_bytes()), None, "{other}");
        }
        assert_eq!(without("Budget.v2.owlink", ENDING), Some("Budget.v2"));
        assert_eq!(without(".owlink", ENDING), None);
        assert_eq!(without("Report.pdf.indrive", IN_DRIVE), Some("Report.pdf"));
        assert!(!may_be("Budget.owlink", 1 << 20));
        assert!(may_be("Report.pdf.indrive", 200) && !may_be("Report.pdf", 200));
    }
}

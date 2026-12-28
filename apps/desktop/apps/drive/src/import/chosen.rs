//! What was chosen to be imported: whether it is one archive or files, how much the workspace takes of it, and the
//! question that carries it.

use crate::disk::{Local, LocalFile};
use base64::{prelude::BASE64_STANDARD, write::EncoderWriter};
use ows_client::transfer::media_type;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

const MB: u64 = 1024 * 1024;
/// The most that the workspace takes, as `platform/core/src/export-import.ts` has it: an archive or a file, and how many
/// files.
pub const LARGEST: u64 = 32 * MB;
pub const MOST: usize = 2000;
/// And of files together. The contract says 128 MB, but a question that carries files takes 64 MB
/// (`WHOLE_FILE` of the server), in which they are a third longer than they are.
pub const TOGETHER: u64 = 48 * MB;
/// What a file needs in the question besides its content, about.
const AROUND: usize = 200;

/// What keeps files from being imported.
#[derive(Debug, PartialEq)]
pub enum TooMuch {
    Archive,
    Files,
    Together,
    One(String),
}

#[derive(Clone, Debug, Default)]
pub struct Chosen {
    /// What the person pointed at: files, folders or both.
    pub names: String,
    pub files: Vec<LocalFile>,
}

impl Chosen {
    pub fn of(local: Local) -> Self {
        let folders = local.folders.iter().filter(|way| way.len() == 1);
        let files = local.files.iter().filter(|file| file.within.is_empty());
        let names = folders
            .map(|way| &way[0])
            .chain(files.map(|file| &file.name));
        let names = names.take(20).cloned().collect::<Vec<_>>().join(", ");
        Self {
            names,
            files: local.files,
        }
    }
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }
    /// One archive, which the workspace opens itself.
    fn archive(&self) -> Option<&LocalFile> {
        match &self.files[..] {
            [file] if file.name.to_lowercase().ends_with(".zip") => Some(file),
            _ => None,
        }
    }

    pub fn too_much(&self) -> Option<TooMuch> {
        if let Some(archive) = self.archive() {
            return (archive.bytes > LARGEST).then_some(TooMuch::Archive);
        }
        if self.files.len() > MOST {
            return Some(TooMuch::Files);
        }
        // Which one is too large says more than that they are too much.
        let large = self.files.iter().find(|file| file.bytes > LARGEST);
        if let Some(file) = large {
            return Some(TooMuch::One(file.name.clone()));
        }
        (self.asks() > TOGETHER / 3 * 4).then_some(TooMuch::Together)
    }
    /// About how long the question becomes.
    fn asks(&self) -> u64 {
        let around = self.files.len() * AROUND;
        self.bytes().div_ceil(3) * 4 + around as u64
    }

    /// The question, with `wish` as what the person set. The files are read and written into it piece by piece, so
    /// that nothing is in memory twice. `several` is what files without an archive are called.
    pub fn question(&self, mut wish: Value, several: &str) -> io::Result<Vec<u8>> {
        let mut out = Vec::with_capacity(self.asks() as usize + 1000);
        let named = match &self.files[..] {
            [file] => &file.name,
            _ => several,
        };
        wish["archiveName"] = named.chars().take(200).collect::<String>().into();
        begin(&wish, &mut out)?;
        if let Some(archive) = self.archive() {
            content("archiveBase64", &archive.path, &mut out)?;
        } else {
            out.write_all(b",\"files\":[")?;
            for (at, file) in self.files.iter().enumerate() {
                if at > 0 {
                    out.push(b',');
                }
                let mut way = file.within.clone();
                way.push(file.name.clone());
                let mut one = json!({ "path": way.join("/") });
                if let Some(kind) = media_type(&file.name) {
                    one["mediaType"] = kind.into();
                }
                begin(&one, &mut out)?;
                content("contentBase64", &file.path, &mut out)?;
                out.push(b'}');
            }
            out.push(b']');
        }
        out.push(b'}');
        Ok(out)
    }
}

/// An object that is not closed yet.
fn begin(fields: &Value, out: &mut Vec<u8>) -> io::Result<()> {
    serde_json::to_writer(&mut *out, fields)?;
    out.pop();
    Ok(())
}
/// A file as a field of the object that is open.
fn content(field: &str, path: &Path, out: &mut Vec<u8>) -> io::Result<()> {
    write!(out, ",\"{field}\":\"")?;
    let named =
        |error: io::Error| io::Error::new(error.kind(), format!("{}: {error}", path.display()));
    let mut file = File::open(path).map_err(named)?;
    let mut encoder = EncoderWriter::new(&mut *out, &BASE64_STANDARD);
    io::copy(&mut file, &mut encoder).map_err(named)?;
    encoder.finish()?;
    drop(encoder);
    out.push(b'"');
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    fn file(within: &[&str], name: &str, bytes: u64) -> LocalFile {
        LocalFile {
            path: PathBuf::from(name),
            within: within.iter().map(|part| (*part).to_owned()).collect(),
            name: name.to_owned(),
            bytes,
        }
    }
    fn chosen(files: Vec<LocalFile>) -> Chosen {
        Chosen {
            names: String::new(),
            files,
        }
    }

    #[test]
    fn what_is_too_much_is_said_before_anything_is_sent() {
        let too_much = |files| chosen(files).too_much();
        assert_eq!(too_much(vec![file(&[], "Takeout.ZIP", LARGEST)]), None);
        assert_eq!(
            too_much(vec![file(&[], "Takeout.ZIP", LARGEST + 1)]),
            Some(TooMuch::Archive)
        );
        assert_eq!(
            too_much(vec![
                file(&[], "a.txt", 1),
                file(&[], "film.mp4", LARGEST + 1)
            ]),
            Some(TooMuch::One("film.mp4".into()))
        );
        let many = |count, bytes| (0..count).map(|_| file(&[], "a", bytes)).collect();
        assert_eq!(too_much(many(MOST, 10)), None);
        assert_eq!(too_much(many(MOST + 1, 10)), Some(TooMuch::Files));
        assert_eq!(too_much(many(2, 23 * MB)), None);
        assert_eq!(too_much(many(2, 25 * MB)), Some(TooMuch::Together));
    }

    #[test]
    fn a_question_carries_the_files_as_they_are() {
        let folder = std::env::temp_dir().join(format!("ows-import-{}", std::process::id()));
        fs::create_dir_all(folder.join("Trip")).unwrap();
        let odd: Vec<u8> = (0..=255).cycle().take(100_001).collect();
        // Windows has no such name.
        let quoted = if cfg!(windows) {
            "a 'b'.txt"
        } else {
            "a \"b\".txt"
        };
        fs::write(folder.join("Trip").join(quoted), "words").unwrap();
        fs::write(folder.join("odd.bin"), &odd).unwrap();
        fs::write(folder.join("all.zip"), "PK").unwrap();
        let ask = |names: &[&str]| {
            let paths: Vec<_> = names.iter().map(|name| folder.join(name)).collect();
            let chosen = Chosen::of(crate::disk::local(&paths));
            let question = chosen.question(json!({ "source": "auto" }), "2 files");
            let question: Value = serde_json::from_slice(&question.unwrap()).unwrap();
            (chosen.names, question)
        };
        let ((names, several), (_, archive)) = (ask(&["Trip", "odd.bin"]), ask(&["all.zip"]));
        let gone = chosen(vec![file(&[], "gone.txt", 1)]).question(json!({}), "");
        fs::remove_dir_all(&folder).unwrap();

        assert_eq!(names, "Trip, odd.bin");
        assert_eq!(several["archiveName"], "2 files");
        assert_eq!(several["source"], "auto");
        assert_eq!(
            several["files"][0],
            json!({
                "path": format!("Trip/{quoted}"), "mediaType": "text/plain", "contentBase64": "d29yZHM="
            })
        );
        use base64::Engine;
        let sent = several["files"][1]["contentBase64"].as_str().unwrap();
        assert!(BASE64_STANDARD.decode(sent).unwrap() == odd);
        assert_eq!(
            archive,
            json!({ "source": "auto", "archiveName": "all.zip", "archiveBase64": "UEs=" })
        );
        assert!(gone.unwrap_err().to_string().starts_with("gone.txt: "));
    }
}

//! Drive reads the same file metadata and content routes as it does online.
//! The small Markdown files are made once per visit from the selected story.
use super::Words;
use serde_json::{Value, json};
use std::borrow::Cow;

pub(super) struct File {
    id: &'static str,
    name: String,
    mime: &'static str,
    bytes: Cow<'static, [u8]>,
}

impl File {
    fn document(id: &'static str, title: &str, text: String) -> Self {
        Self {
            id,
            name: format!("{title}.md"),
            mime: "text/markdown",
            bytes: text.into_bytes().into(),
        }
    }

    pub fn launch(s: &Words, cover: super::Header) -> Vec<Self> {
        let brief = format!(
            "# {}\n\n{}\n\n## {}\n\n{}\n\n## {}\n\n1. {}\n2. {}\n3. {}\n\n> {}",
            s.launch,
            s.brief_body,
            s.agenda,
            s.invitation,
            s.next,
            s.review,
            s.confirm,
            s.publish,
            s.company
        );
        let budget = format!(
            "# {}\n\n{} · {}\n\n| {} | USD |\n| --- | ---: |\n| {} | 3,200 |\n| {} | 1,000 |\n| **{}** | **4,200** |\n\n> {}",
            s.budget, s.launch, s.marcus, s.launch, s.venue, s.stream, s.budget, s.reply
        );
        let minutes = format!(
            "# {}\n\n**{}** · {} · {} · {}\n\n## {}\n\n{}\n\n{}\n\n## {}\n\n- **{}** — {}\n- **{}** — {}\n- **{}** — {}\n\n[{}](#/meet/minutes/notes/1)",
            s.minutes,
            s.launch,
            s.elena,
            s.marcus,
            s.priya,
            s.agenda,
            s.brief_body,
            s.reply,
            s.next,
            s.priya,
            s.review,
            s.marcus,
            s.confirm,
            s.elena,
            s.publish,
            s.test_sound
        );
        let timeline = format!(
            "# {}\n\n**{}**\n\n| | {} |\n| --- | --- |\n| 10:00 | {} |\n| 14:00 | {} |\n| 16:00 | {} |\n\n> {}",
            s.timeline, s.launch, s.agenda, s.minutes, s.rehearsal, s.launch, s.invitation
        );
        let media = format!(
            "# {}\n\n**{}** · {}\n\n| | |\n| --- | --- |\n| Meridian Weekly | newsroom@meridian.example |\n| Studio 17 | hello@studio17.example |\n| Atlas Today | press@atlas.example |\n\n> {}",
            s.media, s.launch, s.elena, s.brief_body
        );
        let mut files = vec![
            Self::document("brief", &s.brief, brief),
            Self::document("budget", &s.budget, budget),
            Self::document("minutes", &s.minutes, minutes),
        ];
        for (id, name, header) in [
            ("poster", &s.launch, "event-registration"),
            ("art", &s.brief, "design-brief"),
            ("design", &s.design, "creative-workshop"),
            ("photos", &s.media, "photo-booking"),
        ] {
            if let Some(bytes) = cover(header) {
                files.push(Self {
                    id,
                    name: format!("{name}.jpg"),
                    mime: "image/jpeg",
                    bytes: bytes.into(),
                });
            }
        }
        files.push(Self::document("timeline", &s.timeline, timeline));
        files.push(Self::document("media", &s.media, media));
        files
    }

    pub fn attachment(&self, id: &str) -> Option<Value> {
        (self.id == id).then(|| {
            json!({"id":id,"name":self.name,"state":"ok","kind":"upload",
            "mediaType":self.mime,"size":self.bytes.len()})
        })
    }

    pub fn metadata(&self, owner: &Value, at: i64) -> Value {
        let preview = std::str::from_utf8(&self.bytes).ok().map(|text| {
            text.lines()
                .filter(|line| !line.starts_with("| ---"))
                .map(|line| {
                    line.trim_start_matches(['#', '>', ' '])
                        .replace("**", "")
                        .replace('|', " ")
                })
                .collect::<Vec<_>>()
                .join("\n")
        });
        let parent = match self.id {
            "art" | "poster" | "design" | "photos" => "brand",
            "minutes" => "records",
            _ => "launch-kit",
        };
        json!({"id":self.id,"name":self.name,"kind":"upload","parentId":parent,"preview":preview,
            "modifiedAt":at,"createdAt":at,"openedAt":at,"size":self.bytes.len(),
            "role":"reader","owner":owner,"mine":false,"mediaType":self.mime,
            "capabilities":{"canDownload":true}})
    }

    pub fn content(&self, path: &str) -> Option<(String, Vec<u8>)> {
        let path = path.split_once("?v=").map_or(path, |(base, _)| base);
        let id = path
            .strip_prefix("/workspace-api/files/")?
            .strip_suffix("/content")?;
        (id == self.id).then(|| (self.mime.to_owned(), self.bytes.to_vec()))
    }
}

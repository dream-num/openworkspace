//! The frame around an editor: its name, menus and toolbar, which the client draws while the page draws the document.
//! The page says here what there is and how it stands, and is told what the person chose
//! (`platform/core/src/editor-chrome.ts`). It is the page that knows what an entry does and whether it may be used.

use futures_channel::oneshot;
use gpui::SharedString;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

/// The version of the messages. A page that speaks another one keeps its own frame.
pub(crate) const VERSION: u32 = 1;
/// Whether the client draws the frame here. Where a web view stands in front of what the client draws, a menu over the
/// document would hide it: the page keeps its own frame there.
pub const DRAWN: bool = !crate::native::COVERS;

/// An entry of a menu.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub label: SharedString,
    pub icon: Option<SharedString>,
    pub shortcut: Option<SharedString>,
    pub note: Option<SharedString>,
    /// Present for an entry with a state.
    pub checked: Option<bool>,
    /// Why it cannot be chosen now.
    pub off: Option<SharedString>,
    pub items: Option<Vec<Entry>>,
    pub layout: Layout,
    /// The marks of a list style, which stand for its label.
    pub preview: Option<[SharedString; 3]>,
    pub panel: Option<Panel>,
    pub path: Option<SharedString>,
}
/// An entry of a menu, or a line between two.
pub type Entry = Option<Item>;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    List,
    Grid,
    Row,
}
/// What an entry opens besides more entries.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Panel {
    /// Rows and columns to choose.
    Table,
    /// Something that the page alone can show.
    Page,
}

/// One choice of a list, written as it looks.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Choice {
    pub value: String,
    pub label: SharedString,
    pub size: Option<f32>,
    pub weight: Option<f32>,
    pub italic: bool,
    pub quiet: bool,
    pub family: Option<SharedString>,
}

/// One control of the toolbar.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Tool {
    pub id: String,
    pub label: SharedString,
    #[serde(default)]
    pub shortcut: Option<SharedString>,
    #[serde(flatten)]
    pub kind: Kind,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Kind {
    Button {
        icon: Option<SharedString>,
        #[serde(default)]
        named: bool,
    },
    Select {
        #[serde(default)]
        placeholder: SharedString,
        options: Arc<[Choice]>,
        width: Option<f32>,
    },
    Stepper {
        min: f64,
        max: f64,
        decrease: SharedString,
        increase: SharedString,
    },
    Color {
        icon: Option<SharedString>,
        reset: Option<SharedString>,
        #[serde(default)]
        custom: SharedString,
    },
    Menu {
        icon: Option<SharedString>,
        /// In place of the icon, or beside it where there are both.
        text: Option<SharedString>,
        /// The small triangle that stands beside some of them.
        #[serde(default)]
        arrow: bool,
        /// Its button does the usual thing, and an arrow opens the list.
        #[serde(default)]
        primary: bool,
        #[serde(default)]
        layout: Layout,
        panel: Option<Panel>,
    },
    /// Of a newer page.
    #[serde(other)]
    Other,
}

/// How a control stands at the selection.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Stand {
    pub off: Option<SharedString>,
    pub on: bool,
    pub value: Option<Value>,
    pub icon: Option<SharedString>,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Number(f64),
    Text(SharedString),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Head {
    pub file: File,
    #[serde(default)]
    pub off: Off,
    #[serde(default)]
    pub has: Has,
    pub save: Option<Save>,
    #[serde(default)]
    pub badges: Vec<Badge>,
    #[serde(default)]
    pub people: Vec<Named>,
    #[serde(default)]
    pub menus: Vec<Labeled>,
    #[serde(default)]
    pub actions: Vec<Tool>,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct File {
    pub id: String,
    pub name: SharedString,
    pub kind: String,
    #[serde(default)]
    pub starred: bool,
}
/// Why the person may not do something with the file.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Off {
    pub rename: Option<SharedString>,
    #[serde(rename = "move")]
    pub moves: Option<SharedString>,
    pub share: Option<SharedString>,
    pub history: Option<SharedString>,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Has {
    pub history: bool,
    pub comments: bool,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Save {
    pub state: Saving,
    pub text: SharedString,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Saving {
    Saved,
    Saving,
    Connecting,
    Error,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Badge {
    pub id: String,
    pub text: SharedString,
    pub hint: SharedString,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Named {
    pub id: String,
    pub name: SharedString,
    pub picture: Option<String>,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Labeled {
    pub id: String,
    pub label: SharedString,
}

/// What the page says of its frame.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Framing {
    Head {
        head: Option<Box<Head>>,
    },
    Tools {
        groups: Vec<Vec<Tool>>,
        colors: Vec<Vec<String>>,
        side: Vec<Tool>,
    },
    States {
        states: HashMap<String, Stand>,
    },
    Icons {
        icons: HashMap<SharedString, String>,
    },
    List {
        ask: u64,
        entries: Vec<Entry>,
    },
    Rename,
    Keys {
        of: Keys,
    },
    /// Of a newer page.
    #[serde(other)]
    Other,
}
/// What the person asked the frame for with keys, while the document had the keyboard.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Keys {
    /// The search of the menus.
    Search,
    /// The menus go away, or come back.
    Hide,
    /// Of a newer page.
    #[serde(other)]
    Other,
}
impl Framing {
    /// Which file it is about, where it says so.
    pub(crate) fn speaks_of(&self) -> Option<&str> {
        match self {
            Self::Head { head } => head.as_ref().map(|head| head.file.id.as_str()),
            _ => None,
        }
    }
}

/// Where a list or a panel is asked for: in the menus, or in a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Menu,
    Tool,
}

/// What the page is told.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Command {
    /// All that there is to say of the frame, once more.
    Say,
    List {
        ask: u64,
        #[serde(rename = "in")]
        place: Place,
        id: String,
    },
    Find {
        ask: u64,
        text: String,
    },
    /// An entry of the menus.
    Run {
        id: String,
    },
    /// A control's button.
    Press {
        id: String,
    },
    Choose {
        id: String,
        value: String,
    },
    Step {
        id: String,
        value: f64,
    },
    Reset {
        id: String,
    },
    /// An entry in the list of a control.
    Pick {
        id: String,
        item: String,
    },
    Table {
        #[serde(rename = "in")]
        place: Place,
        id: String,
        rows: usize,
        columns: usize,
    },
    Panel {
        #[serde(rename = "in")]
        place: Place,
        id: String,
        x: f32,
    },
    Rename {
        name: String,
    },
    Star,
    Move,
    Share,
    Link,
    History,
    Comments,
    Save,
}

/// The frame of one page as it was said last.
#[derive(Default)]
pub struct Frame {
    /// None while there is no document, and where the page draws the frame itself.
    pub head: Option<Box<Head>>,
    /// The toolbar in its groups.
    pub tools: Vec<Vec<Tool>>,
    /// At the end of the toolbar, such as the mode of editing.
    pub side: Vec<Tool>,
    /// What every color control offers, in rows.
    pub colors: Vec<Vec<String>>,
    /// What was asked for with keys last, and how often that was until then: whoever heard of it does it once.
    pub keys: Option<(u64, Keys)>,
    stands: HashMap<String, Stand>,
    icons: HashMap<SharedString, Arc<[u8]>>,
    asks: u64,
    waiting: HashMap<u64, oneshot::Sender<Vec<Entry>>>,
}

/// What stands around every file of a kind until the page of the next one says what stands around it: the client draws it
/// at once from the last one.
#[derive(Deserialize, Serialize)]
pub struct Kept {
    head: Box<Head>,
    tools: Vec<Vec<Tool>>,
    side: Vec<Tool>,
    colors: Vec<Vec<String>>,
    stands: HashMap<String, Stand>,
    icons: HashMap<SharedString, String>,
}
impl From<Kept> for Frame {
    fn from(kept: Kept) -> Self {
        let icons = kept.icons.into_iter();
        Self {
            head: Some(kept.head),
            tools: kept.tools,
            side: kept.side,
            colors: kept.colors,
            stands: kept.stands,
            icons: icons
                .map(|(name, drawing)| (name, drawing.into_bytes().into()))
                .collect(),
            ..Self::default()
        }
    }
}

/// What came of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// Something that is drawn is another now.
    Changed,
    /// The person chose to give the file another name.
    Rename,
    Nothing,
}

impl Frame {
    pub fn stand(&self, id: &str) -> Stand {
        self.stands.get(id).cloned().unwrap_or_default()
    }
    /// The drawing of an icon that the page named.
    pub fn drawing(&self, icon: &str) -> Option<&Arc<[u8]>> {
        self.icons.get(icon)
    }

    /// Whether the editor is there. Before that the page knows the file and says nothing of what can be done with it.
    pub fn is_whole(&self) -> bool {
        self.head.as_ref().is_some_and(|head| head.save.is_some())
    }
    /// Whether it says as much as the kept one that stood in for it, so that nothing goes and comes back.
    pub fn takes_over(&self, kept: &Self) -> bool {
        self.is_whole()
            && (!self.tools.is_empty() || kept.tools.is_empty())
            && (!self.stands.is_empty() || kept.stands.is_empty())
    }
    /// What of it holds for the next file of the kind, without what is said of this one.
    pub fn keep(&self) -> Option<Kept> {
        let head = self.head.as_ref().filter(|_| self.is_whole())?;
        let icons = self.icons.iter();
        Some(Kept {
            head: Box::new(Head {
                file: File {
                    id: String::new(),
                    name: SharedString::default(),
                    kind: head.file.kind.clone(),
                    starred: false,
                },
                off: Off::default(),
                has: head.has,
                save: None,
                badges: vec![],
                people: vec![],
                menus: head.menus.clone(),
                actions: head.actions.clone(),
            }),
            tools: self.tools.clone(),
            side: self.side.clone(),
            colors: self.colors.clone(),
            stands: self.stands.clone(),
            icons: icons
                .filter_map(|(name, drawing)| {
                    Some((name.clone(), String::from_utf8(drawing.to_vec()).ok()?))
                })
                .collect(),
        })
    }

    pub(crate) fn hear(&mut self, said: Framing) -> Heard {
        match said {
            Framing::Head { head } => self.head = head,
            Framing::Tools {
                groups,
                colors,
                side,
            } => (self.tools, self.colors, self.side) = (groups, colors, side),
            Framing::States { states } => self.stands = states,
            Framing::Icons { icons } => {
                let drawn = icons
                    .into_iter()
                    .filter_map(|(name, path)| Some((name, drawing(&path)?)));
                self.icons.extend(drawn);
                return Heard::Nothing;
            }
            Framing::List { ask, entries } => {
                if let Some(waits) = self.waiting.remove(&ask) {
                    let _ = waits.send(entries);
                }
                return Heard::Nothing;
            }
            Framing::Rename => return Heard::Rename,
            Framing::Keys { of } => {
                let before = self.keys.map_or(0, |(count, _)| count);
                self.keys = Some((before + 1, of));
            }
            Framing::Other => return Heard::Nothing,
        }
        Heard::Changed
    }

    /// A number for a question, and where its answer comes. Whoever asked before and has no answer yet gets none.
    pub(crate) fn asks(&mut self) -> (u64, oneshot::Receiver<Vec<Entry>>) {
        let (send, answer) = oneshot::channel();
        self.asks += 1;
        self.waiting.clear();
        self.waiting.insert(self.asks, send);
        (self.asks, answer)
    }
}

/// A path in the symbols' view box as a drawing. The page names it: what is no path is left out.
fn drawing(path: &str) -> Option<Arc<[u8]>> {
    let is_path = path
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b" .,-+".contains(&byte));
    (is_path && !path.is_empty()).then(|| {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960"><path d="{path}"/></svg>"#)
            .into_bytes()
            .into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(frame: &mut Frame, text: &str) -> Heard {
        frame.hear(serde_json::from_str(text).unwrap())
    }

    #[test]
    fn a_page_says_what_there_is_and_how_it_stands() {
        let mut frame = Frame::default();
        let head = r#"{"kind":"head","head":{"file":{"id":"a","name":"Plan","kind":"sheet","starred":true},
            "off":{"move":"No"},"has":{"history":true,"comments":false},"save":{"state":"saved","text":"Saved"},
            "badges":[],"people":[{"id":"g","name":"Grace","picture":"/avatars/fluent/129.webp"}],
            "menus":[{"id":"file","label":"File"}],"actions":[]}}"#;
        assert_eq!(heard(&mut frame, head), Heard::Changed);
        let shown = frame.head.as_deref().unwrap();
        assert!(shown.file.starred && shown.has.history);
        assert_eq!(
            shown.people[0].picture.as_deref(),
            Some("/avatars/fluent/129.webp")
        );
        assert_eq!(shown.off.moves.as_deref(), Some("No"));
        assert_eq!(shown.save.as_ref().unwrap().state, Saving::Saved);

        let tools = r##"{"kind":"tools","side":[],"colors":[["#000000"]],"groups":[[
            {"id":"tool.bold","label":"Bold","type":"button","icon":"format_bold","shortcut":"⌘B"},
            {"id":"tool.size","label":"Size","type":"stepper","min":1,"max":400,"decrease":"Less","increase":"More"},
            {"id":"tool.style","label":"Styles","type":"select","placeholder":"Styles","options":[{"value":"1","label":"Title","size":22}]},
            {"id":"tool.new","label":"New","type":"wheel"}]]}"##;
        assert_eq!(heard(&mut frame, tools), Heard::Changed);
        assert!(matches!(
            &frame.tools[0][0].kind,
            Kind::Button { named: false, .. }
        ));
        assert!(
            matches!(&frame.tools[0][2].kind, Kind::Select { options, .. } if options[0].size == Some(22.))
        );
        assert_eq!(frame.tools[0][3].kind, Kind::Other);

        heard(
            &mut frame,
            r##"{"kind":"states","states":{"tool.bold":{"on":true},"tool.size":{"value":11.5}}}"##,
        );
        assert!(frame.stand("tool.bold").on);
        assert_eq!(frame.stand("tool.size").value, Some(Value::Number(11.5)));
        assert_eq!(frame.stand("tool.none"), Stand::default());
        assert_eq!(
            heard(&mut frame, r#"{"kind":"later","more":1}"#),
            Heard::Nothing
        );
        assert_eq!(heard(&mut frame, r#"{"kind":"rename"}"#), Heard::Rename);
        for (count, of) in [(1, "search"), (2, "search"), (3, "hide")] {
            let keys = format!(r#"{{"kind":"keys","of":"{of}"}}"#);
            assert_eq!(heard(&mut frame, &keys), Heard::Changed);
            assert_eq!(frame.keys.unwrap().0, count);
        }
        assert_eq!(frame.keys, Some((3, Keys::Hide)));
        heard(&mut frame, r#"{"kind":"head","head":null}"#);
        assert!(frame.head.is_none());
    }

    #[test]
    fn the_next_file_of_a_kind_has_the_frame_and_nothing_of_the_file() {
        let mut frame = Frame::default();
        let head = |save: &str| {
            format!(
                r#"{{"kind":"head","head":{{"file":{{"id":"a","name":"Plan","kind":"sheet","starred":true}},
                "has":{{"history":true}},"save":{save},"badges":[],"people":[{{"id":"g","name":"Grace"}}],
                "menus":[{{"id":"file","label":"File"}}],"actions":[]}}}}"#
            )
        };
        heard(&mut frame, &head("null"));
        assert!(frame.keep().is_none(), "the editor is not there yet");
        heard(&mut frame, &head(r#"{"state":"saved","text":"Saved"}"#));
        heard(
            &mut frame,
            r##"{"kind":"tools","side":[],"colors":[["#000000"]],"groups":[[
            {"id":"tool.bold","label":"Bold","type":"button","icon":"format_bold"},
            {"id":"tool.align","label":"Align","type":"menu","icon":"format_align_left","arrow":true},
            {"id":"tool.new","label":"New","type":"wheel"}]]}"##,
        );
        heard(
            &mut frame,
            r#"{"kind":"states","states":{"tool.bold":{"on":true}}}"#,
        );
        heard(
            &mut frame,
            r#"{"kind":"icons","icons":{"format_bold":"M1 2-3.5h4Z"}}"#,
        );
        let written = serde_json::to_string(&frame.keep().unwrap()).unwrap();
        assert!(!written.contains("Plan") && !written.contains("Grace"));
        let next = Frame::from(serde_json::from_str::<Kept>(&written).unwrap());
        assert_eq!(next.tools, frame.tools);
        assert!(matches!(
            next.tools[0][1].kind,
            Kind::Menu {
                arrow: true,
                primary: false,
                ..
            }
        ));
        // One that an older client kept says nothing of the triangle.
        let older = written.replace(r#""arrow":true,"#, "");
        assert_ne!(older, written);
        let older = Frame::from(serde_json::from_str::<Kept>(&older).unwrap());
        assert!(matches!(
            older.tools[0][1].kind,
            Kind::Menu { arrow: false, .. }
        ));
        assert!(next.stand("tool.bold").on);
        assert_eq!(next.drawing("format_bold"), frame.drawing("format_bold"));
        let shown = next.head.as_deref().unwrap();
        assert_eq!(shown.menus, frame.head.as_ref().unwrap().menus);
        assert!(!shown.file.starred && !next.is_whole());
    }

    #[test]
    fn an_answer_reaches_who_asked_last() {
        let mut frame = Frame::default();
        let (first, mut early) = frame.asks();
        let (second, mut late) = frame.asks();
        assert!(early.try_recv().is_err());
        heard(
            &mut frame,
            &format!(r#"{{"kind":"list","ask":{first},"entries":[]}}"#),
        );
        assert_eq!(late.try_recv(), Ok(None));
        heard(
            &mut frame,
            &format!(
                r#"{{"kind":"list","ask":{second},"entries":[{{"id":"a","label":"A","off":"Not now"}},null]}}"#
            ),
        );
        let entries = late.try_recv().unwrap().unwrap();
        assert_eq!(entries[0].as_ref().unwrap().off.as_deref(), Some("Not now"));
        assert!(entries[1].is_none());
    }

    #[test]
    fn a_drawing_is_a_path_and_nothing_else() {
        let mut frame = Frame::default();
        heard(
            &mut frame,
            r#"{"kind":"icons","icons":{"a":"M1 2-3.5h4Z","b":"\"/><image href='x'/>","c":""}}"#,
        );
        assert!(frame.drawing("a").is_some());
        assert!(frame.drawing("b").is_none() && frame.drawing("c").is_none());
    }

    #[test]
    fn a_command_is_written_as_the_page_reads_it() {
        let write = |command: Command| serde_json::to_string(&command).unwrap();
        assert_eq!(write(Command::Move), r#"{"do":"move"}"#);
        assert_eq!(
            write(Command::List {
                ask: 2,
                place: Place::Menu,
                id: "file".into()
            }),
            r#"{"do":"list","ask":2,"in":"menu","id":"file"}"#
        );
        assert_eq!(
            write(Command::Table {
                place: Place::Tool,
                id: "t".into(),
                rows: 2,
                columns: 3
            }),
            r#"{"do":"table","in":"tool","id":"t","rows":2,"columns":3}"#
        );
    }
}

//! Choosing which folders of Drive are kept on this computer: a tree of them, each with what it brings along.

use super::on::folder_icon;
use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, Render, Role, SharedString, Styled,
    Window, div, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use ows_sync::remote::{Entry, Id, MINE, Remote, Sort};
use ows_ui::{
    Answer, Loaded, Named, Paints, Sides, Words,
    checkbox::Checkbox,
    parts::{column, failed, quiet, row, symbol, waiting_rows},
    pieces::{app_color, ink_of},
    when::size,
    work::aside,
};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

/// A folder of Drive, and what would come with it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Branch {
    id: Id,
    name: String,
    /// The folders in it, by name.
    folders: Vec<Branch>,
    /// What is in it and in every folder below.
    files: usize,
    size: u64,
}

/// The person's own files and the folders they reach otherwise, shared Drives among them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Trees {
    mine: Vec<Branch>,
    shared: Vec<Branch>,
}

impl Trees {
    fn grow(entries: Vec<Entry>, my_files: &str) -> Self {
        let there: Vec<&Entry> = entries.iter().filter(|entry| !entry.trashed).collect();
        let ids: BTreeSet<&str> = there.iter().map(|entry| entry.id.as_str()).collect();
        let mut within: HashMap<&str, Vec<&Entry>> = HashMap::new();
        let mut tops: Vec<&Entry> = vec![];
        for entry in there {
            match entry.parent.as_deref() {
                Some(parent) if parent == MINE || ids.contains(parent) => {
                    within.entry(parent).or_default().push(entry);
                }
                _ if entry.sort == Sort::Folder => tops.push(entry),
                // A file someone shared by itself is in no folder that could be kept.
                _ => {}
            }
        }
        let mine = Branch::grow(MINE, my_files, &within, 0);
        let mut shared: Vec<Branch> = tops
            .iter()
            .map(|top| Branch::grow(&top.id, &top.name, &within, 0))
            .collect();
        shared.sort_by_key(Branch::order);
        Self {
            mine: vec![mine],
            shared,
        }
    }
    fn all(&self) -> impl Iterator<Item = &Branch> {
        self.mine.iter().chain(&self.shared)
    }
    /// The folders from the top down to this one, itself the last.
    fn way(&self, id: &str) -> Option<Vec<&Branch>> {
        let mut way = vec![];
        self.all().any(|top| top.way(id, &mut way)).then_some(way)
    }
}

impl Branch {
    fn grow(id: &str, name: &str, within: &HashMap<&str, Vec<&Entry>>, depth: usize) -> Self {
        let mut branch = Self {
            id: id.into(),
            name: name.into(),
            folders: vec![],
            files: 0,
            size: 0,
        };
        // Folders that lie in each other have no end.
        for entry in within.get(id).into_iter().flatten().filter(|_| depth < 100) {
            if entry.sort == Sort::Folder {
                let folder = Self::grow(&entry.id, &entry.name, within, depth + 1);
                branch.files += folder.files;
                branch.size += folder.size;
                branch.folders.push(folder);
            } else if entry.kept_there.is_none() {
                branch.files += 1;
                if entry.sort == Sort::File {
                    branch.size += entry.size;
                }
            }
        }
        branch.folders.sort_by_key(Self::order);
        branch
    }
    fn order(&self) -> (String, Id) {
        (self.name.to_lowercase(), self.id.clone())
    }
    fn way<'a>(&'a self, id: &str, way: &mut Vec<&'a Self>) -> bool {
        way.push(self);
        let found = self.id == id || self.folders.iter().any(|folder| folder.way(id, way));
        if !found {
            way.pop();
        }
        found
    }
    /// The folders in it, however deep.
    fn inside(&self, ids: &mut BTreeSet<Id>) {
        for folder in &self.folders {
            ids.insert(folder.id.clone());
            folder.inside(ids);
        }
    }
}

/// Which folders are kept here: some, with all that is in them, and in those again some that are not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chosen {
    pub places: BTreeSet<Id>,
    pub without: BTreeSet<Id>,
}
impl Chosen {
    pub fn of(places: impl IntoIterator<Item = Id>, without: impl IntoIterator<Item = Id>) -> Self {
        Self {
            places: places.into_iter().collect(),
            without: without.into_iter().collect(),
        }
    }
    pub fn lists(&self) -> (Vec<Id>, Vec<Id>) {
        let list = |ids: &BTreeSet<Id>| ids.iter().cloned().collect();
        (list(&self.places), list(&self.without))
    }
    /// Whether a folder is kept, where the one it is in is kept or not.
    fn keeps(&self, id: &str, comes: bool) -> bool {
        self.places.contains(id) || (comes && !self.without.contains(id))
    }
    /// Whether something in a folder is not as the folder itself.
    fn is_mixed(&self, branch: &Branch, kept: bool) -> bool {
        let differs = |folder: &Branch| {
            let keeps = self.keeps(&folder.id, kept);
            keeps != kept || self.is_mixed(folder, keeps)
        };
        branch.folders.iter().any(differs)
    }
    /// How many files and bytes of a folder are kept.
    fn brings(&self, branch: &Branch, comes: bool) -> (usize, u64) {
        let kept = self.keeps(&branch.id, comes);
        let (mut files, mut bytes) = if kept {
            (branch.files, branch.size)
        } else {
            (0, 0)
        };
        for folder in &branch.folders {
            if kept {
                (files, bytes) = (files - folder.files, bytes - folder.size);
            }
            let brings = self.brings(folder, kept);
            (files, bytes) = (files + brings.0, bytes + brings.1);
        }
        (files, bytes)
    }
    fn tick(&mut self, trees: &Trees, id: &str, on: bool) {
        let Some(way) = trees.way(id) else { return };
        // What is in it is as it is from now on.
        let mut inside = BTreeSet::new();
        way[way.len() - 1].inside(&mut inside);
        self.places.retain(|id| !inside.contains(id));
        self.without.retain(|id| !inside.contains(id));
        let above = &way[..way.len() - 1];
        let comes = |chosen: &Self| {
            let down = above.iter();
            down.fold(false, |comes, folder| chosen.keeps(&folder.id, comes))
        };
        if !on {
            self.places.remove(id);
            if comes(self) {
                self.without.insert(id.to_owned());
            }
            return;
        }
        self.without.remove(id);
        if self.keeps(id, comes(self)) {
            return;
        }
        // The folder above that was left out comes back, and what else is in it stays out by itself.
        let out = above
            .iter()
            .rposition(|folder| self.without.contains(&folder.id));
        let Some(out) = out else {
            self.places.insert(id.to_owned());
            return;
        };
        self.without.remove(&way[out].id);
        for step in way[out..].windows(2) {
            let others = step[0].folders.iter();
            let others = others.filter(|folder| folder.id != step[1].id);
            self.without.extend(others.map(|folder| folder.id.clone()));
        }
    }
}

pub struct Choose {
    trees: Loaded<Trees>,
    remote: Arc<dyn Remote>,
    /// How much of the tree is seen at once.
    height: f32,
    open: BTreeSet<Id>,
    pub chosen: Chosen,
}

impl Choose {
    pub fn new(
        remote: Arc<dyn Remote>,
        chosen: Chosen,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            trees: Loaded::Waiting,
            remote,
            height,
            open: BTreeSet::from([MINE.to_owned()]),
            chosen,
        };
        this.read(cx);
        this
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        self.trees = Loaded::Waiting;
        let (remote, my_files) = (self.remote.clone(), cx.text("drive.sync.myFiles"));
        let read = move || -> Answer<Trees> { Ok(Trees::grow(remote.list()?, &my_files)) };
        let answer = aside(read);
        cx.spawn(async move |this, cx| {
            if let Ok(trees) = answer.await {
                let _ = this.update(cx, |this, cx| {
                    this.trees.take(trees);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// How many files and bytes the chosen folders hold together.
    pub fn whole(&self) -> Option<(usize, u64)> {
        let tops = self.trees.ready()?.all();
        Some(tops.fold((0, 0), |(files, bytes), top| {
            let brings = self.chosen.brings(top, false);
            (files + brings.0, bytes + brings.1)
        }))
    }

    fn tick(&mut self, id: &Id, on: bool, cx: &mut Context<Self>) {
        if let Some(trees) = self.trees.ready() {
            self.chosen.tick(trees, id, on);
        }
        cx.notify();
    }

    fn rows(
        &self,
        branch: &Branch,
        depth: usize,
        comes: bool,
        rows: &mut Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) {
        let paint = cx.paint();
        let kept = self.chosen.keeps(&branch.id, comes);
        let mixed = self.chosen.is_mixed(branch, kept);
        let open = self.open.contains(&branch.id);
        let fold = {
            let id = branch.id.clone();
            let shown = if open {
                "keyboard_arrow_down"
            } else {
                "chevron_right"
            };
            div()
                .id(SharedString::from(format!("fold {id}")))
                .relative()
                .size(px(24.))
                .flex_none()
                .rounded(px(4.))
                .when(!branch.folders.is_empty(), |fold| {
                    fold.role(Role::Button)
                        .aria_label(cx.text_with(
                            if open {
                                "drive.sync.choose.close"
                            } else {
                                "drive.sync.choose.open"
                            },
                            &[("name", branch.name.as_str().into())],
                        ))
                        .aria_expanded(open)
                        .cursor_pointer()
                        .hover(|fold| fold.bg(paint.state_hover))
                        .child(symbol(shown).size(px(18.)).m(px(3.)))
                        .text_color(paint.on_surface_variant)
                        .named(format!("fold {}", branch.name))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.open.remove(&id) {
                                this.open.insert(id.clone());
                            }
                            cx.notify();
                        }))
                })
        };
        // What it brings along, or would.
        let (files, bytes) = match self.chosen.brings(branch, comes) {
            _ if !kept && !mixed => (branch.files, branch.size),
            brings => brings,
        };
        let brings = cx.text_with(
            "drive.sync.choose.brings",
            &[("count", files.into()), ("size", size(bytes as i64).into())],
        );
        let id = branch.id.clone();
        rows.push(
            row()
                .h(px(36.))
                .ps(px(depth as f32 * 24.))
                .pe(px(8.))
                .gap(px(4.))
                .rounded(px(6.))
                .hover(|row| row.bg(paint.state_hover))
                .child(fold)
                .child(
                    div()
                        .relative()
                        .child(
                            Checkbox::new(SharedString::from(format!("keep {id}")))
                                .checked(kept)
                                .indeterminate(mixed)
                                .accessibility_label(branch.name.clone())
                                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                                    this.tick(&id, *on, cx)
                                })),
                        )
                        .named(format!("keep {}", branch.name)),
                )
                .child(
                    symbol(folder_icon(&branch.id))
                        .size(px(20.))
                        .mx(px(4.))
                        .text_color(ink_of(app_color("drive"), cx)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(branch.name.clone())),
                )
                .when(files > 0, |row| row.child(quiet(brings, cx).flex_none()))
                .into_any_element(),
        );
        if open {
            for folder in &branch.folders {
                self.rows(folder, depth + 1, kept, rows, cx);
            }
        }
    }
}

impl Render for Choose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The card or the dialog around it is its frame. Its height stays while folders are opened and closed.
        let height = px(self.height);
        let frame = |content: AnyElement| -> Div { column().w_full().h(height).child(content) };
        let trees = match &self.trees {
            Loaded::Waiting => return frame(waiting_rows(5).into_any_element()),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| this.read(cx));
                return frame(failed(error, again, cx).into_any_element());
            }
            Loaded::Ready(trees) => trees.clone(),
        };
        let mut rows = vec![];
        for branch in &trees.mine {
            self.rows(branch, 0, false, &mut rows, cx);
        }
        if !trees.shared.is_empty() {
            let shared = quiet(cx.text("drive.sync.choose.shared"), cx);
            rows.push(shared.pt(px(12.)).pb(px(4.)).ps(px(4.)).into_any_element());
        }
        for branch in &trees.shared {
            self.rows(branch, 0, false, &mut rows, cx);
        }
        frame(
            column()
                .id("folders")
                .size_full()
                .overflow_y_scrollbar()
                .children(rows)
                .into_any_element(),
        )
    }
}

/// How much the chosen folders bring, and whether it has room.
pub fn whole(choose: &Choose, room: Option<u64>, cx: &App) -> Option<(SharedString, bool)> {
    let (files, bytes) = choose.whole()?;
    let fits = room.is_none_or(|room| bytes < room);
    let given = [
        ("count", files.into()),
        ("size", size(bytes as i64).into()),
        ("room", size(room.unwrap_or_default() as i64).into()),
    ];
    let text = match room {
        None => "drive.sync.choose.whole",
        Some(_) if fits => "drive.sync.choose.fits",
        Some(_) => "drive.sync.choose.tooMuch",
    };
    Some((cx.text_with(text, &given), fits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ows_sync::{remote::Rights, view::mine};

    fn entry(id: &str, parent: Option<&str>, sort: Sort, size: u64) -> Entry {
        Entry {
            id: id.into(),
            parent: parent.map(Into::into),
            sort,
            size,
            rights: Rights::default(),
            ..mine(id)
        }
    }

    #[test]
    fn a_folder_brings_what_is_in_it_and_below() {
        let entries = vec![
            entry("team", Some(MINE), Sort::Folder, 0),
            entry("deep", Some("team"), Sort::Folder, 0),
            entry("a", Some("deep"), Sort::File, 5),
            entry("b", Some(MINE), Sort::File, 7),
            entry("sheet", Some("team"), Sort::Document("sheet".into()), 900),
            entry("policies", None, Sort::Folder, 0),
            entry("c", Some("policies"), Sort::File, 1),
            // Shared by itself, out of a folder that is not theirs to see.
            entry("lone", Some("unseen"), Sort::File, 3),
            entry("inner", Some("unseen"), Sort::Folder, 0),
        ];
        let trees = Trees::grow(entries, "My files");
        let brings = |id: &str| {
            let way = trees.way(id)?;
            way.last().map(|branch| (branch.files, branch.size))
        };
        assert_eq!(brings(MINE), Some((3, 12)));
        assert_eq!(brings("team"), Some((2, 5)));
        assert_eq!(brings("deep"), Some((1, 5)));
        let shared: Vec<_> = trees.shared.iter().map(|top| top.id.as_str()).collect();
        assert_eq!(shared, ["inner", "policies"]);
    }

    #[test]
    fn a_folder_comes_without_some_that_are_in_it() {
        let entries = vec![
            entry("team", Some(MINE), Sort::Folder, 0),
            entry("raw", Some("team"), Sort::Folder, 0),
            entry("spring", Some("raw"), Sort::Folder, 0),
            entry("summer", Some("raw"), Sort::Folder, 0),
            entry("a", Some("team"), Sort::File, 1),
            entry("b", Some("raw"), Sort::File, 10),
            entry("c", Some("spring"), Sort::File, 100),
            entry("d", Some("summer"), Sort::File, 1000),
        ];
        let trees = Trees::grow(entries, "My files");
        let mut chosen = Chosen::default();
        let mut tick = |id: &str, on: bool| {
            chosen.tick(&trees, id, on);
            let said = |ids: &BTreeSet<Id>| ids.iter().cloned().collect::<Vec<_>>().join(" ");
            let brings = chosen.brings(&trees.mine[0], false).1;
            (said(&chosen.places), said(&chosen.without), brings)
        };
        let is = |places: &str, without: &str, bytes: u64| (places.into(), without.into(), bytes);
        assert_eq!(tick("team", true), is("team", "", 1111));
        assert_eq!(tick("raw", false), is("team", "raw", 1));
        // One in it is wanted after all: the other stays out.
        assert_eq!(tick("spring", true), is("team", "summer", 111));
        assert_eq!(tick("spring", false), is("team", "spring summer", 11));
        assert_eq!(tick("raw", false), is("team", "raw", 1));
        assert_eq!(tick("raw", true), is("team", "", 1111));
        assert_eq!(tick("summer", false), is("team", "summer", 111));
        // The one above, whole, and nothing at all.
        assert_eq!(tick(MINE, true), is(MINE, "", 1111));
        assert_eq!(tick("team", false), is(MINE, "team", 0));
        assert_eq!(tick(MINE, false), is("", "", 0));
        assert_eq!(tick("spring", true), is("spring", "", 100));
    }

    #[test]
    fn folders_in_each_other_have_an_end() {
        let entries = vec![
            entry("one", Some("two"), Sort::Folder, 0),
            entry("two", Some("one"), Sort::Folder, 0),
        ];
        assert_eq!(Trees::grow(entries, "").shared, []);
    }
}

//! Files in the panel. A step keeps a file's id, chosen from Drive or taken from a link that is pasted; a variable
//! stays an expression until the flow runs as its owner.

use super::{
    Editor, Fact,
    form::{hint, labeled, link, listed, of_reference, reference, round, soft, wrong},
    text::{Kind, Line},
};
use crate::{
    choose::{Offer, choose},
    model::{
        expression::is_expression,
        inputs::{self, Target},
        variables::types,
    },
    told::Told,
};
use gpui::{App, Context, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::Disableable;
use ows_ui::{
    Named, Paints, Sides, When, Words, Workspace, kind,
    parts::{column, row, symbol},
};
use serde_json::Value;
use std::rc::Rc;

/// How high the field for a link is, and a file that was chosen.
const LINE: f32 = 40.;

/// A field that holds files: which, how many, and where what is chosen goes.
pub struct Files {
    /// Its name, which is the pointer of its value where it has one.
    pub key: String,
    pub target: Target,
    pub label: SharedString,
    pub hint: Option<SharedString>,
    pub required: bool,
    /// How many it holds at most; none for a field of one file.
    pub many: Option<u64>,
    pub value: Value,
}

/// The file that a sync fills: its form says what is wrong with it at another place already, and has more room between
/// the parts of a field.
fn is_synced(key: &str) -> bool {
    key.ends_with("/targetFileId")
}

/// The mark of a file; what holds others has the plain sign of a folder.
fn icon(file: &Value, cx: &App) -> &'static str {
    let text = |key: &str| file[key].as_str().unwrap_or_default();
    match text("kind") {
        "folder" | "project" => "folder",
        kind => kind::look(kind::of(kind, text("name")), cx).0,
    }
}

type Write = Rc<dyn Fn(&mut Editor, Option<Value>, &mut Context<Editor>)>;
type Add = Rc<dyn Fn(&mut Editor, Value, &mut Context<Editor>)>;

impl Editor {
    /// Chooses a file of the person's Drive by its name.
    pub(super) fn choose_file(
        &mut self,
        target: Target,
        without: &[Value],
        window: &mut Window,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, Value, &mut Context<Self>) + 'static,
    ) {
        let Some(files) = self.files(cx).ready() else {
            return;
        };
        let files = files.as_array().map(Vec::as_slice).unwrap_or_default();
        let name = |id: &Value| {
            let file = files.iter().find(|file| file["id"] == *id)?;
            file["name"].as_str()
        };
        let mut fit: Vec<_> = files
            .iter()
            .filter(|file| target.accepts(file) && !without.contains(&file["id"]))
            .collect();
        fit.sort_by(|a, b| {
            let at = |file: &Value| file["modifiedAt"].as_f64().unwrap_or_default();
            at(b).total_cmp(&at(a))
        });
        let clock = cx.clock();
        let offers = fit.into_iter().filter_map(|file| {
            let when = clock.day(file["modifiedAt"].as_f64()? as i64);
            let line = match name(&file["parentId"]) {
                Some(folder) => format!("{folder} \u{b7} {when}"),
                None => when.to_string(),
            };
            let offer = Offer::new(file["id"].as_str()?, file["name"].as_str()?.to_owned());
            Some(offer.line(line).icon(icon(file, cx)))
        });
        let offers = offers.collect();
        let view = cx.entity();
        let title = cx.text(match target {
            Target::Folder => "flows.drive.chooseFolder",
            _ => "flows.drive.choose",
        });
        let chosen = move |id: String, _: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| chosen(this, id.into(), cx));
        };
        let hint = cx.text("flows.choose.search");
        choose(title, hint, offers, chosen, window, cx);
    }

    pub(super) fn drive(
        &mut self,
        files: Files,
        write: impl Fn(&mut Self, Option<Value>, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Files {
            key,
            target,
            label,
            hint: said,
            required,
            many,
            value,
        } = files;
        let write: Write = Rc::new(write);
        let mark = if required { " *" } else { "" };
        let gap = px(if is_synced(&key) {
            super::data::GAP
        } else {
            4.
        });
        let mut form = column().w_full().gap(gap);
        form = form.children(said.map(|text| hint(text, cx)));
        // A variable may be the whole list.
        if let Some(whole) = reference(&value).filter(|_| many.is_some()) {
            let chip = self.chip(&key, &whole, cx, move |this, _, cx| write(this, None, cx));
            return labeled(format!("{label}{mark}"), form.child(chip)).gap(gap);
        }
        let chosen = match &value {
            Value::String(text) if text.is_empty() => vec![],
            Value::String(_) => vec![value.clone()],
            value => listed(value).unwrap_or_default(),
        };
        let paint = cx.paint();
        let known = self.files(cx);
        let failed = matches!(known, Fact::Failed);
        let known = known.ready();
        let mut lost = failed && !chosen.is_empty();
        for (index, id) in chosen.iter().enumerate() {
            let name = format!("{key}/{index}");
            let rest: Vec<_> = chosen
                .iter()
                .enumerate()
                .filter(|(at, _)| *at != index)
                .map(|(_, id)| id.clone())
                .collect();
            let write = write.clone();
            let remove = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                write(this, (!rest.is_empty()).then(|| rest.clone().into()), cx);
            };
            if let Some(reference) = reference(id) {
                form = form.child(self.chip(&name, &reference, cx, remove));
                continue;
            }
            let text = id.as_str().unwrap_or_default();
            let files = known.as_ref().and_then(|files| files.as_array());
            let file = files.and_then(|files| files.iter().find(|file| file["id"] == *id));
            lost |= known.is_some() && file.is_none() && !is_expression(text);
            let title: SharedString = match file.and_then(|file| file["name"].as_str()) {
                Some(name) => name.to_owned().into(),
                None if is_expression(text) => text.to_owned().into(),
                None => cx.text("flows.drive.reference"),
            };
            let sign = file.map(|file| {
                let kind = file["kind"].as_str().unwrap_or_default();
                match icon(file, cx) {
                    "folder" => symbol("folder").size(px(20.)).into_any_element(),
                    _ => kind::mark(kind::of(kind, &title), 20., cx),
                }
            });
            let said = cx.text_with("flows.drive.remove", &[("name", title.to_string().into())]);
            let button = SharedString::from(format!("remove {name}"));
            let cross = symbol("close").min_size(px(18.)).max_size(px(18.));
            let remove = round(button.clone(), "close", said, cx)
                .icon(cross)
                .on_click(cx.listener(move |this, _, window, cx| remove(this, window, cx)));
            let remove = self
                .is_editable()
                .then(|| div().relative().flex_none().child(remove).named(button));
            let words = div().flex_1().min_w_0().truncate();
            form = form.child(
                row()
                    .relative()
                    .min_h(px(LINE))
                    .gap(px(8.))
                    .ps(px(12.))
                    .pe(px(4.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(paint.outline_variant)
                    .bg(paint.surface)
                    .children(sign)
                    .child(words.child(ows_ui::cut::cut(title.clone())))
                    .children(remove)
                    .named(format!("file {title}")),
            );
        }
        if lost {
            form = form.child(wrong(cx.text("flows.drive.unavailable"), cx));
        }
        let problem = self.problem_at(&key, cx).filter(|_| !is_synced(&key));
        if !self.is_editable() {
            let field = labeled(format!("{label}{mark}"), form);
            return field.gap(gap).children(problem);
        }
        let room = many.map_or(chosen.is_empty(), |most| (chosen.len() as u64) < most);
        let (is_list, before) = (many.is_some(), chosen.clone());
        let add = {
            let write = write.clone();
            Rc::new(move |this: &mut Self, id: Value, cx: &mut Context<Self>| {
                let next = if is_list {
                    before.iter().cloned().chain([id]).collect()
                } else {
                    id
                };
                write(this, Some(next), cx);
            })
        };
        let paste = format!("paste {key}");
        if room || self.manual.contains_key(&paste) {
            form = form.child(self.pasted(&key, target, &chosen, add.clone(), window, cx));
        }
        if room && target == Target::Folder {
            form = form.children(self.drives(&key, known.as_deref(), add.clone(), cx));
        }
        let choose_label = cx.text(match (target, room) {
            (Target::Folder, true) => "flows.drive.chooseFolder",
            (Target::Folder, false) => "flows.drive.changeFolder",
            (_, true) => "flows.drive.choose",
            (_, false) => "flows.drive.change",
        });
        let mut actions = row().gap(px(8.)).flex_wrap();
        if room || !is_list {
            let (more, known) = (add.clone(), chosen.clone());
            let name = SharedString::from(format!("choose {key}"));
            let choose = soft(name.clone(), "folder", choose_label, cx);
            let choose = choose.on_click(cx.listener(move |this, _, window, cx| {
                let add = more.clone();
                this.choose_file(target, &known, window, cx, move |this, id, cx| {
                    add(this, id, cx);
                });
            }));
            actions = actions.child(div().relative().child(choose).named(name));
            if !room && !self.manual.contains_key(&paste) {
                let name = SharedString::from(paste.clone());
                let label = cx.text("flows.drive.link");
                let button = soft(name.clone(), "link", label, cx);
                let button = button.on_click(cx.listener(move |this, _, _, cx| {
                    this.manual.insert(paste.clone(), String::new());
                    cx.notify();
                }));
                actions = actions.child(div().relative().child(button).named(name));
            }
            // A list may be one variable as long as nothing else is in it.
            let whole = is_list && chosen.is_empty();
            let fits: Vec<_> = self
                .variables
                .iter()
                .filter(|variable| {
                    let kinds = types(&variable.schema);
                    kinds.is_empty()
                        || kinds.contains(&"string")
                        || whole
                            && kinds.contains(&"array")
                            && variable.schema["items"]["type"] == "string"
                })
                .cloned()
                .collect();
            let lists: Vec<_> = fits
                .iter()
                .filter(|variable| types(&variable.schema).contains(&"array"))
                .map(|variable| variable.reference.clone())
                .collect();
            actions =
                actions.children(
                    self.choice_of(&key, fits, true, cx, move |this, one, _, cx| {
                        let value = of_reference(&one);
                        if lists.contains(&one) {
                            write(this, Some(value), cx);
                        } else {
                            add(this, value, cx);
                        }
                    }),
                );
        }
        let field = labeled(format!("{label}{mark}"), form.child(actions));
        field.gap(gap).children(problem)
    }

    /// The shared Drives, one of which a folder may be.
    fn drives(
        &self,
        key: &str,
        files: Option<&Value>,
        add: Add,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let files = files?.as_array()?.iter();
        let drives = files.filter(|file| file["kind"] == "project" && file["trashed"] != true);
        let mut options: Vec<(String, SharedString)> = drives
            .filter_map(|drive| {
                let name = drive["name"].as_str()?.to_owned();
                Some((drive["id"].as_str()?.to_owned(), name.into()))
            })
            .collect();
        if options.is_empty() {
            return None;
        }
        options.insert(0, (String::new(), cx.text("flows.folder.container")));
        let name = format!("drive {key}");
        Some(self.select(name, options, "", cx, move |this, id, _, cx| {
            if !id.is_empty() {
                add(this, id.into(), cx);
            }
        }))
    }

    /// A field for a link to a file of this workspace, which Enter or the button beside it takes.
    fn pasted(
        &mut self,
        key: &str,
        target: Target,
        chosen: &[Value],
        add: Add,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let at = key.to_owned();
        let (place, wrongs) = (format!("link {key}"), format!("wrong {key}"));
        let text = self.manual.get(&place).cloned().unwrap_or_default();
        let problem = self.manual.get(&wrongs).cloned();
        let is_empty = text.trim().is_empty();
        let (key, chosen) = (key.to_owned(), chosen.to_vec());
        let name = place.clone();
        let take = Rc::new(move |this: &mut Self, cx: &mut Context<Self>| {
            let text = this.manual.get(&name).cloned().unwrap_or_default();
            if text.trim().is_empty() {
                return;
            }
            let address = Workspace::of(cx).api.address().to_string();
            let found = inputs::file_id(&text, &address);
            let files = this.files(cx).ready();
            let files = files.as_ref().and_then(|files| files.as_array());
            let file = |id: &str| files?.iter().find(|file| file["id"] == id);
            let refused = match &found {
                None => Some("flows.drive.invalidLink"),
                Some(id) if chosen.contains(&id.as_str().into()) => Some("flows.drive.duplicate"),
                Some(id) => match file(id) {
                    None => Some("flows.drive.unavailable"),
                    Some(file) if !target.accepts(file) => Some("flows.drive.wrongKind"),
                    Some(_) => None,
                },
            };
            match (refused, found) {
                // What was pasted stays, to be corrected.
                (Some(refused), _) => {
                    this.manual.insert(wrongs.clone(), refused.to_owned());
                }
                (None, Some(id)) => {
                    for gone in [&name, &wrongs, &format!("paste {key}")] {
                        this.manual.remove(gone);
                    }
                    add(this, id.into(), cx);
                }
                _ => {}
            }
            cx.notify();
        });
        let (enter, open) = (take.clone(), take);
        let line = Line::new(&place, Kind::Draft, text.into())
            .high(LINE)
            .wrong(self.is_wrong(&at) && !is_synced(&at))
            .hint(cx.text("flows.drive.paste"));
        let (kept, wrongs) = (place.clone(), place.replacen("link", "wrong", 1));
        let typed = self.typed(
            line,
            move |this, value, cx| {
                let Some(text) = value.as_ref().and_then(Value::as_str) else {
                    return enter(this, cx);
                };
                this.manual.insert(kept.clone(), text.to_owned());
                this.manual.remove(&wrongs);
                cx.notify();
            },
            window,
            cx,
        );
        let name = SharedString::from(format!("open {place}"));
        let button = link(name.clone(), "", cx.text("flows.table.open"), cx)
            .px(px(10.))
            .when(is_empty, |button| {
                button.text_color(cx.paint().on_surface_disabled)
            })
            .disabled(is_empty)
            .on_click(cx.listener(move |this, _, _, cx| open(this, cx)));
        let button = div().relative().flex_none().child(button).named(name);
        column()
            .w_full()
            .gap(px(4.))
            .child(row().gap(px(8.)).child(typed.flex_1()).child(button))
            .children(problem.map(|id| wrong(cx.text(&id), cx)))
    }
}

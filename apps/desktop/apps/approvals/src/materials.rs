//! What a request rests on: files of the Drive and other requests. Each is looked up as this person, who may not see
//! all of them. While a request is written, materials are added and taken away here.

use crate::{
    linked,
    model::{Attachment, Request, RequestGet},
    take::{Load, take},
    tone::day_of,
};
use gpui::{
    AnyElement, App, Context, Div, ElementId, EventEmitter, IntoElement, Pixels, Render,
    SharedString, Stateful, Window, div, prelude::*, px,
};
use gpui_component::Disableable;
use ows_api::approvals as api;
use ows_ui::{
    Calls, Named, Paints, Route, Sides, Words,
    drive::ask_files,
    files, kind,
    look::over,
    money::money,
    open,
    parts::{
        Pressed, Worded, button, column, glyph, measured, quiet, row, small_button, symbol,
        tiny_icon_button, toast, toast_problem,
    },
    review::{Reading, Submitted},
    when::size,
};
use serde::Deserialize;
use std::collections::BTreeMap;

/// From how wide two of them stand beside each other.
const BESIDE: f32 = 392.;

/// A file as this person sees it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Seen {
    name: String,
    kind: String,
    size: Option<i64>,
    capabilities: May,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct May {
    can_download: bool,
}

/// Said when materials were added or taken away.
pub struct Changed;

pub struct Materials {
    pub files: Vec<Attachment>,
    pub requests: Vec<String>,
    /// Whether materials are chosen here. Otherwise they are read.
    choosing: bool,
    pub disabled: bool,
    /// The request these belong to, which is no material of its own.
    of: Option<String>,
    /// What was looked up: nothing where this person may not see it.
    seen: BTreeMap<String, Option<Seen>>,
    linked: BTreeMap<String, Option<Request>>,
    saving: bool,
    room: Pixels,
}
impl EventEmitter<Changed> for Materials {}

impl Materials {
    pub fn new(
        files: Vec<Attachment>,
        requests: Vec<String>,
        choosing: bool,
        of: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            files,
            requests,
            choosing,
            disabled: false,
            of,
            seen: BTreeMap::new(),
            linked: BTreeMap::new(),
            saving: false,
            room: px(0.),
        };
        this.look(cx);
        this
    }
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.requests.is_empty()
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        for file in &self.files {
            let id = file.file_id.clone();
            if self.seen.contains_key(&id) {
                continue;
            }
            let path = format!("/workspace-api/files/{}", ows_ui::route::encode(&id));
            cx.work(
                move |api| api.get::<Seen>(&path),
                move |this, answer, cx| {
                    this.seen.insert(id, answer.ok());
                    cx.notify();
                },
            );
        }
        for id in self.requests.clone() {
            if self.linked.contains_key(&id) {
                continue;
            }
            let input = api::RequestGetInput { id: id.clone() };
            cx.call::<RequestGet>(input, move |this, answer, cx| {
                this.linked.insert(id, answer.ok());
                cx.notify();
            });
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.look(cx);
        cx.emit(Changed);
        cx.notify();
    }
    fn attach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let there = self.files.iter().map(|file| file.file_id.clone()).collect();
        let title = cx.text("approvals.materials.attach");
        ask_files(
            title,
            true,
            &[],
            there,
            window,
            cx,
            |this, chosen, _, cx| {
                this.files.extend(chosen.into_iter().map(|file| Attachment {
                    file_id: file.id,
                    name: Some(file.name),
                    version_number: None,
                }));
                this.changed(cx);
            },
        );
    }
    fn link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let there = self
            .requests
            .iter()
            .cloned()
            .chain(self.of.clone())
            .collect();
        linked::ask(there, window, cx, |this: &mut Self, chosen, cx| {
            this.requests.extend(chosen);
            this.changed(cx);
        });
    }

    /// The files this person may take along.
    fn loads(&self) -> Vec<Load> {
        let may = |file: &Attachment| {
            let seen = self.seen.get(&file.file_id)?.as_ref()?;
            seen.capabilities.can_download.then(|| Load {
                id: file.file_id.clone(),
                name: seen.name.clone(),
                kind: seen.kind.clone(),
                version: file.version_number,
            })
        };
        self.files.iter().filter_map(may).collect()
    }
    fn save_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let loads = self.loads();
        files::folder(window, cx, move |this, folder, window, cx| {
            this.saving = true;
            cx.notify();
            let work = move |api: ows_client::Api| {
                loads.iter().try_for_each(|load| take(&api, &folder, load))
            };
            cx.work_in(window, work, |this, answer, window, cx| {
                this.saving = false;
                match answer {
                    Ok(()) => toast(cx.text("approvals.materials.saved"), window, cx),
                    Err(error) => toast_problem(&error, window, cx),
                }
                cx.notify();
            });
        });
    }

    /// Where a file is read. In a request that was sent it is what was submitted, among the other files of it; while
    /// one is written there is nothing but the file as it is.
    fn route_of(&self, file: &Attachment) -> Route {
        if self.choosing && file.version_number.is_none() {
            return Route::of(["file", &file.file_id]);
        }
        let seen = |one: &&Attachment| {
            let known = matches!(self.seen.get(&one.file_id), Some(Some(_)));
            known || one.file_id == file.file_id
        };
        let all = self.files.iter().filter(seen);
        let all = all.map(|one| Submitted::new(&one.file_id, one.version_number));
        Reading::of(&file.file_id, None, all.collect()).route()
    }

    fn draw_file(&self, at: usize, file: &Attachment, cx: &mut Context<Self>) -> AnyElement {
        let seen = self.seen.get(&file.file_id);
        let shown = seen.and_then(Option::as_ref);
        // While a request is written, a file just chosen has a name before it was looked up.
        let name = shown
            .map(|seen| seen.name.clone())
            .or_else(|| file.name.clone().filter(|_| self.choosing));
        let Some(name) = name else {
            let word = if seen.is_some() {
                "approvals.materials.hiddenFile"
            } else {
                "approvals.loading"
            };
            return self.draw_hidden(cx.text(word), at, true, cx);
        };
        let label = match file.version_number {
            Some(version) => {
                let badge = cx.text_with("approvals.versionBadge", &[("version", version.into())]);
                format!("{name} \u{b7} {badge}")
            }
            None => name.clone(),
        };
        let route = self.route_of(file);
        let mark = shown.map(|seen| {
            let sign = kind::mark(kind::of(&seen.kind, &name), 20., cx);
            div().flex_none().child(sign).into_any_element()
        });
        let about = shown.map(|seen| {
            let size = seen.size.map(|bytes| size(bytes).into());
            let words: Vec<SharedString> = kind_in_words(&seen.kind, &name, cx)
                .into_iter()
                .chain(size)
                .collect();
            words.join(" \u{b7} ")
        });
        let about = about.filter(|words| !words.is_empty());
        let opens = if shown.is_some() {
            "visibility"
        } else {
            "open_in_new"
        };
        let info = draw_info(label.clone(), about.into_iter().collect(), cx);
        line(("file", at).into(), label, mark, info, opens, cx)
            .children(self.draw_remove(&name, at, true, cx))
            .on_click(move |_, window, cx| open(route.clone(), window, cx))
            .named(format!("material {name}"))
            .into_any_element()
    }
    fn draw_request(&self, at: usize, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let known = self.linked.get(id);
        let Some(request) = known.and_then(Option::as_ref) else {
            let word = if known.is_some() {
                "approvals.materials.hiddenRequest"
            } else {
                "approvals.loading"
            };
            return self.draw_hidden(cx.text(word), at, false, cx);
        };
        let sum = request
            .form_schema
            .as_ref()
            .and_then(|schema| schema.amount(&request.form_values));
        let whose = format!(
            "{} \u{b7} {}",
            cx.text(&format!("approvals.status.{}", request.status)),
            request.requester_name
        );
        let day = day_of(request.created_at, cx);
        let what = match sum {
            Some((sum, currency)) => {
                format!("{day} \u{b7} {}", money(sum, currency.as_deref()))
            }
            None => day,
        };
        let shown = request.clone();
        let info = draw_info(request.title.clone(), vec![whose, what], cx);
        let (id, title) = (("request", at).into(), request.title.clone());
        line(id, title, None, info, "visibility", cx)
            .children(self.draw_remove(&request.title, at, false, cx))
            .on_click(move |_, window, cx| linked::show(shown.clone(), window, cx))
            .named(format!("linked {}", request.title))
            .into_any_element()
    }
    fn draw_hidden(
        &self,
        words: gpui::SharedString,
        at: usize,
        file: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        row()
            .gap(px(8.))
            .min_h(px(40.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(8.))
            .bg(cx.paint().surface_tonal)
            .child(div().flex_1().min_w_0().child(quiet(words.clone(), cx)))
            .children(self.draw_remove(&words, at, file, cx))
            .into_any_element()
    }
    fn draw_remove(
        &self,
        name: &str,
        at: usize,
        file: bool,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        self.choosing.then(|| {
            let label = cx.text_with("approvals.materials.remove", &[("name", name.into())]);
            tiny_icon_button("take-away", "close", label)
                .disabled(self.disabled)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if file {
                        this.files.remove(at);
                    } else {
                        this.requests.remove(at);
                    }
                    this.changed(cx);
                }))
                .named(format!("take-away {name}"))
        })
    }
}

/// A file or a request: a mark, what it is, and what a click does.
fn line(
    id: ElementId,
    title: String,
    mark: Option<AnyElement>,
    info: Div,
    opens: &str,
    cx: &App,
) -> Stateful<Div> {
    let paint = cx.paint();
    row()
        .id(id)
        .relative()
        .min_w_0()
        .gap(px(8.))
        .min_h(px(40.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(8.))
        .bg(paint.surface_tonal)
        .text_color(paint.primary)
        .cursor_pointer()
        .aria_label(title)
        .pressed(paint.focus_ring)
        .hover(|line| line.bg(over(paint.on_surface, 0.06, paint.surface_tonal)))
        .children(mark)
        .child(info)
        .child(symbol(opens).size(px(16.)).flex_none())
}
/// A title, and what is known of it below.
fn draw_info(title: impl Into<SharedString>, about: Vec<String>, cx: &App) -> Div {
    let about = about.into_iter().map(|words| {
        quiet(words, cx)
            .text_size(px(12.))
            .line_height(px(16.))
            .min_w_0()
            .truncate()
    });
    column()
        .flex_1()
        .min_w_0()
        .gap(px(3.))
        .child(div().min_w_0().says(title.into()))
        .children(about)
}
/// What kind of file it is. Drive has the words for the workspace's own kinds; any other is known by its ending.
fn kind_in_words(kind: &str, name: &str, cx: &App) -> Option<SharedString> {
    if kind != "upload" {
        return cx.language().text_if(&format!("drive.kind.{kind}"));
    }
    let Some((_, ending)) = name.rsplit_once('.') else {
        return Some(cx.text("approvals.materials.someFile"));
    };
    let words = match kind::of(kind, name) {
        "image" => "approvals.materials.anImage",
        "video" => "approvals.materials.aVideo",
        "audio" => "approvals.materials.audio",
        _ => "approvals.materials.aFile",
    };
    Some(cx.text_with(words, &[("type", ending.to_uppercase().as_str().into())]))
}

impl Render for Materials {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Two groups stand beside each other where there is room, and so do the lines of one that is alone.
        let roomy = self.room >= px(BESIDE);
        let both = !self.files.is_empty() && !self.requests.is_empty();
        let group = |icon: &str, label: &str, count: usize, lines: Vec<AnyElement>, cx: &App| {
            (count > 0).then(|| {
                let title = row()
                    .gap(px(6.))
                    .font_weight(ows_ui::MEDIUM)
                    .child(symbol(icon).size(px(18.)))
                    .says(cx.text_with(label, &[("count", count.into())]));
                let beside = if roomy && !both && count > 1 { 2 } else { 1 };
                let lines = div().grid().grid_cols(beside).gap(px(8.)).children(lines);
                column().min_w_0().gap(px(8.)).child(title).child(lines)
            })
        };
        let files: Vec<_> = self
            .files
            .iter()
            .enumerate()
            .map(|(at, file)| self.draw_file(at, file, cx))
            .collect();
        let requests: Vec<_> = self
            .requests
            .iter()
            .enumerate()
            .map(|(at, id)| self.draw_request(at, id, cx))
            .collect();
        let loads = self.loads().len();
        let save = (!self.choosing && loads > 1).then(|| {
            let label = cx.text_with("approvals.materials.saveAll", &[("count", loads.into())]);
            let fewer = (loads < self.files.len())
                .then(|| quiet(cx.text("approvals.materials.skipped"), cx));
            row().gap(px(8.)).children(fewer).child(
                small_button("save-all")
                    .icon(glyph("download"))
                    .worded(label)
                    .loading(self.saving)
                    .on_click(cx.listener(|this, _, window, cx| this.save_all(window, cx)))
                    .named("save-all"),
            )
        });
        let adding = self.choosing.then(|| {
            row()
                .gap(px(8.))
                .child(
                    button("attach-files")
                        .icon(glyph("attach_file"))
                        .label(cx.text("approvals.materials.attach"))
                        .disabled(self.disabled)
                        .on_click(cx.listener(|this, _, window, cx| this.attach(window, cx)))
                        .named("attach-files"),
                )
                .child(
                    button("link-requests")
                        .icon(glyph("task_alt"))
                        .label(cx.text("approvals.materials.link"))
                        .disabled(self.disabled)
                        .on_click(cx.listener(|this, _, window, cx| this.link(window, cx)))
                        .named("link-requests"),
                )
        });
        let access = (self.choosing && !self.is_empty())
            .then(|| quiet(cx.text("approvals.materials.access"), cx));
        let groups = [
            group(
                "attach_file",
                "approvals.materials.files",
                self.files.len(),
                files,
                cx,
            ),
            group(
                "task_alt",
                "approvals.materials.requests",
                self.requests.len(),
                requests,
                cx,
            ),
        ];
        let groups = (!self.is_empty()).then(|| {
            div()
                .grid()
                .grid_cols(if roomy && both { 2 } else { 1 })
                .items_start()
                .gap(px(14.))
                .children(groups.into_iter().flatten())
        });
        let measured = measured(
            |this: &mut Self, room, cx| {
                if std::mem::replace(&mut this.room, room.width) != room.width {
                    cx.notify();
                }
            },
            cx,
        );
        column()
            .relative()
            .gap(px(10.))
            .child(measured)
            .children(groups)
            .children(save)
            .children(adding)
            .children(access)
    }
}

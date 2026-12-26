//! What the client finds by itself: its apps, its settings and what it can do at once.

use super::line::{Act, Face, Line};
use crate::shell::{Appearance, palettes};
use gpui::{App, SharedString};
use ows_ui::{Entry, Language, Route, SettingsPart, Words, Workspace, texts::Given};

/// The client's own pages of the settings.
const SETTINGS: [(&str, &str, &str); 5] = [
    ("look", "palette", "shell.settings.look"),
    ("language", "language", "shell.settings.language"),
    ("notices", "notifications", "shell.settings.notices"),
    ("computer", "computer", "shell.settings.computer"),
    ("account", "person", "shell.settings.account"),
];

/// The names of a text in all languages, for whoever types another than the one they read.
fn names(id: &str) -> Vec<String> {
    let all = Language::ALL.iter();
    all.map(|language| language.text(id).to_string()).collect()
}

pub fn apps(entries: &[Entry], cx: &App) -> Vec<Line> {
    let mut apps: Vec<_> = entries
        .iter()
        .map(|entry| {
            let route = Route::of([entry.routes[0]]);
            let title = cx.text(entry.name);
            Line::at(
                format!("app {}", entry.id),
                Face::App(entry.id),
                title,
                route,
            )
            .also(names(entry.name))
        })
        .collect();
    apps.push(
        Line::at(
            "app settings",
            Face::App("settings"),
            cx.text("shell.settings"),
            Route::of(["settings"]),
        )
        .also(names("shell.settings")),
    );
    apps
}

/// Everything the client offers, for the words that were typed to be looked for in.
pub fn all(entries: &[Entry], administers: bool, cx: &App) -> Vec<Line> {
    let mut all = apps(entries, cx);
    all.extend(new_things(entries, cx));
    let settings = cx.text("shell.settings");
    let mut setting = |id: &str, icon: &'static str, name: &str| {
        let line = Line::at(
            format!("setting {id}"),
            Face::Icon(icon, "settings"),
            cx.text(name),
            Route::of(["settings", id]),
        );
        all.push(line.also(names(name)).lead([settings.to_string()]));
    };
    for (id, icon, name) in SETTINGS {
        setting(id, icon, name);
    }
    for part in SettingsPart::all(cx) {
        setting(part.id, part.icon, part.name);
    }
    if administers {
        let line = Line::new(
            "admin",
            Face::App("admin"),
            cx.text("shell.admin"),
            Act::Browse(Route::of(["admin"])),
        );
        let line = line.also(names("shell.admin"));
        all.push(line.lead([cx.text("shell.find.inBrowser").to_string()]));
    }
    all.extend(looks(cx));
    all
}

/// What can be begun from anywhere: an app's address that opens its form.
fn new_things(entries: &[Entry], cx: &App) -> Vec<Line> {
    let has = |app: &str| entries.iter().any(|entry| entry.id == app);
    let begin = |app: &str, name: &str, value: &str| Route::of([app]).with(name, value);
    [
        (
            "chat",
            "shell.find.new.message",
            "add_comment",
            begin("chat", "create", "conversation"),
        ),
        (
            "chat",
            "shell.find.new.space",
            "group",
            begin("chat", "create", "space"),
        ),
        (
            "mail",
            "shell.find.new.mail",
            "mail",
            begin("mail", "compose", "1"),
        ),
        (
            "calendar",
            "shell.find.new.event",
            "calendar_month",
            begin("calendar", "create", "event"),
        ),
        (
            "calendar",
            "shell.find.new.meeting",
            "videocam",
            begin("calendar", "create", "meeting"),
        ),
        (
            "approvals",
            "shell.find.new.approval",
            "task_alt",
            Route::of(["approvals", "new"]),
        ),
        (
            "projects",
            "shell.find.new.project",
            "add",
            begin("projects", "create", "project"),
        ),
        (
            "flows",
            "shell.find.new.flow",
            "flowchart",
            begin("flows", "create", "flow"),
        ),
    ]
    .into_iter()
    .filter(|(app, ..)| has(app))
    .map(|(app, name, icon, route)| {
        Line::at(name, Face::Icon(icon, app), cx.text(name), route).also(names(name))
    })
    .collect()
}

fn looks(cx: &App) -> Vec<Line> {
    let kept = Appearance::kept(&Workspace::of(cx).store);
    let command = |icon, title: SharedString, look: Appearance| {
        let key = format!("look {} {:?}", look.palette, look.dark);
        Line::new(key, Face::Icon(icon, "settings"), title, Act::Look(look))
    };
    let modes = [
        ("shell.find.light", "light_mode", Some(false)),
        ("shell.find.dark", "bedtime", Some(true)),
        ("shell.find.asSystem", "computer", None),
    ];
    let modes = modes.into_iter().filter(|(.., dark)| *dark != kept.dark);
    let modes = modes.map(|(name, icon, dark)| {
        let palette = kept.palette.clone();
        command(icon, cx.text(name), Appearance { palette, dark }).also(names(name))
    });
    let others = palettes(cx).into_iter();
    let others = others.filter(|(palette, _)| *palette != kept.palette);
    let others = others.map(|(palette, name)| {
        let title = |language: Language| {
            let name = language.text(&format!("shell.palette.{}", palette.replace('.', "-")));
            let given: Given = name.as_ref().into();
            let title = language.text_with("shell.find.palette", &[("name", given)]);
            title.to_string()
        };
        let look = Appearance {
            palette: palette.into(),
            dark: kept.dark,
        };
        let shown = cx.text_with("shell.find.palette", &[("name", name.as_ref().into())]);
        let also = Language::ALL.iter().map(|language| title(*language));
        command("palette", shown, look).also(also)
    });
    modes.chain(others).collect()
}

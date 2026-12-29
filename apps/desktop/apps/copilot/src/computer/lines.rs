//! The lines of a program's settings, in the order that the page has them: its folder, what it answers with, what it may
//! do, when it asks and who can give it work. The form that connects a program has the same lines.

use super::{
    OUTSIDE,
    choice::{Change, Level, choose, chosen, effort_name, speed_name},
};
use gpui::{
    AnyElement, App, Div, IntoElement, ParentElement, Role, SharedString, Styled, Window, div,
    prelude::*, px,
};
use gpui_component::Disableable;
use ows_api::copilot::{device_list::Device, device_update::Choice};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    checkbox::Checkbox,
    cut::cut,
    parts::{Worded, column, icon_button, quiet_cut, row, small_button, switch, symbol},
    pick::choice_line,
};
use std::path::Path;

/// How wide the names of the lines are. Where there is no room beside them, what is chosen stands under its name.
const NAMES: f32 = 152.;
/// A field beside its name is at least this wide.
const FIELD: f32 = 260.;
/// How high a field is.
const HIGH: f32 = 36.;

/// What the person lets it do now.
#[derive(Clone, Copy)]
pub struct Given {
    pub level: Level,
    /// It asks every time.
    pub always: bool,
    pub handover: bool,
    pub remote: bool,
}
impl Given {
    pub fn of(device: &Device) -> Self {
        Self {
            level: Level::of(device.changes, device.outside),
            always: device.asks != OUTSIDE,
            handover: device.handover,
            remote: device.remote,
        }
    }
}

/// What can be chosen, and where.
#[derive(Clone, Copy)]
pub struct Room {
    /// The most that the organization allows.
    pub most: Level,
    /// The last level is the person's own terminal.
    pub terminal: bool,
    /// The program can be held to less than that.
    pub holds: bool,
    /// Which of the levels can be turned on here: fewer where the program cannot be held to one, or where it runs on
    /// another computer.
    pub open: Open,
    /// Whether it may be given work from elsewhere.
    pub remote: bool,
    /// The organization has it ask every time.
    pub always: bool,
    /// The program runs on this computer, which is where it is given more.
    pub here: bool,
    /// Nothing can be changed now.
    pub busy: bool,
}
/// The levels over the first one that can be turned on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Open {
    pub changes: bool,
    pub outside: bool,
}
impl Open {
    /// What is given already, and nothing more.
    pub fn at(level: Level) -> Self {
        let (changes, outside) = level.rights();
        Self { changes, outside }
    }
    fn has(self, level: Level) -> bool {
        match level {
            Level::Read => true,
            Level::Changes => self.changes,
            Level::Outside => self.outside,
        }
    }
}
impl Room {
    /// Whether the program runs as in its person's own terminal, where its own settings say when it asks.
    fn in_terminal(&self, now: Given) -> bool {
        self.terminal && now.level == Level::Outside
    }
    /// The levels to choose from. A program that cannot be held to less has one alone. What the organization allows may
    /// have become less than the person chose: it is shown as it is now.
    fn levels(&self, now: Level) -> impl Iterator<Item = Level> + use<> {
        let (most, holds) = (self.most, self.holds);
        let offers = move |level: Level| level <= most && (holds || level == Level::Outside);
        Level::ALL
            .into_iter()
            .filter(move |level| offers(*level) || *level == now)
    }
    /// Whether something of what is shown is given at the program's own computer alone.
    pub fn is_closed(&self, now: Given) -> bool {
        let asks = now.level > Level::Read && !self.in_terminal(now);
        let asks = asks && now.always && !self.always;
        !self.here
            && (now.level < self.most || asks || self.remote && !(now.handover && now.remote))
    }
}

/// Whether it answers in the place of the person's assistant.
pub fn main(
    on: bool,
    busy: bool,
    hint: Option<SharedString>,
    set: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let name = cx.text("copilot.device.main");
    let body = div()
        .relative()
        .child(
            switch("main", cx)
                .accessibility_label(name.clone())
                .checked(on)
                .disabled(busy)
                .on_click(move |on, window, cx| set(*on, window, cx)),
        )
        .named("may main");
    line(name, row().child(body), hint, cx).into_any_element()
}

/// What the person changed.
#[derive(Clone, Copy)]
pub enum Set {
    Level(Level),
    Always(bool),
    Handover(bool),
    Remote(bool),
}

/// One line: what it is about, what is chosen, and what that means where it needs a word.
pub fn line(
    name: SharedString,
    body: impl IntoElement,
    hint: Option<SharedString>,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let hint = hint.map(|hint| {
        div()
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(paint.on_surface_variant)
            .says(hint)
    });
    row()
        .items_start()
        .flex_wrap()
        .gap_x(px(16.))
        .text_size(px(14.))
        .line_height(px(20.))
        .child(
            div()
                .flex_none()
                .w(px(NAMES))
                .py(px((HIGH - 20.) / 2.))
                .text_color(paint.on_surface_variant)
                .says(name),
        )
        .child(
            column()
                .flex_1()
                .min_w(px(FIELD))
                .gap(px(4.))
                .child(
                    row()
                        .min_h(px(HIGH))
                        .child(div().flex_1().min_w_0().child(body)),
                )
                .children(hint),
        )
}

/// The folder of a program on this computer: what it is held to, or where it begins as in a `terminal`. The path is for
/// the person's eyes: the workspace hears the name.
pub fn folder(
    folder: Option<&Path>,
    terminal: bool,
    busy: bool,
    pick: impl Fn(&mut Window, &mut App) + 'static,
    clear: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let paint = cx.paint();
    let words = match folder {
        Some(folder) => {
            let path = folder.to_string_lossy().into_owned();
            let name = folder.file_name();
            let name =
                name.map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
            column()
                .child(div().font_weight(MEDIUM).child(cut(name)))
                .child(quiet_cut(path, cx).line_height(px(16.)))
        }
        None => column()
            .text_color(paint.on_surface_variant)
            .says(cx.text(no_folder(terminal))),
    };
    let clear = folder.is_some().then(|| {
        icon_button(
            "clear-folder",
            "close",
            cx.text("copilot.computer.folder.clear"),
        )
        .disabled(busy)
        .on_click(move |_, window, cx| clear(window, cx))
        .named("clear-folder")
    });
    let choose = small_button("pick-folder")
        .worded(cx.text(match folder {
            Some(_) => "copilot.computer.folder.change",
            None => "copilot.computer.folder.choose",
        }))
        .disabled(busy)
        .on_click(move |_, window, cx| pick(window, cx))
        .named("pick-folder");
    let body = row()
        .relative()
        .gap(px(8.))
        .child(
            symbol("folder")
                .size(px(20.))
                .flex_none()
                .text_color(paint.on_surface_variant),
        )
        .child(words.flex_1().min_w_0())
        .children(clear)
        .child(choose);
    let hint = folder.map(|_| match terminal {
        true => cx.text("copilot.computer.folder.starts"),
        false => cx.text("copilot.computer.folder.reads"),
    });
    line(cx.text("copilot.device.folder"), body, hint, cx)
}
/// What it is without a folder.
pub fn no_folder(terminal: bool) -> &'static str {
    match terminal {
        true => "copilot.device.folder.own",
        false => "copilot.device.folder.none",
    }
}

/// The model, the effort and the speed. The first of each is the program's own, which it may change itself.
pub fn answers(
    device: &Device,
    busy: bool,
    set: impl Fn(Choice, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> Div {
    if device.models.is_empty() {
        let given = [("name", (&device.name).into())];
        let words = cx.text_with("copilot.device.ownModel", &given);
        return line(cx.text("copilot.device.model"), words, None, cx);
    }
    let now = chosen(device);
    let pick = |change: fn(&Option<String>) -> Change<'_>| {
        let (device, set) = (device.clone(), set.clone());
        move |value: Option<String>, window: &mut Window, cx: &mut App| {
            set(choose(&device, change(&value)), window, cx);
        }
    };
    let preset = device.models.iter().find(|one| one.preset == Some(true));
    let own = match preset {
        Some(model) => cx.text_with("copilot.device.default", &[("model", (&model.name).into())]),
        None => cx.text("copilot.device.default.unnamed"),
    };
    let others = device.models.iter().filter(|one| one.preset != Some(true));
    let others = others.map(|one| (Some(one.id.clone()), (&one.name).into(), false));
    let models = std::iter::once((None, own, false)).chain(others).collect();
    let model = now.model.filter(|one| one.preset != Some(true));
    let model = choice_line(
        "answers-model",
        cx.text("copilot.device.model"),
        &model.map(|one| one.id.clone()),
        models,
        busy,
        pick(|id| Change::Model(id.as_deref().unwrap_or_default())),
    );
    let efforts = now.model.and_then(|one| one.efforts.as_deref());
    let efforts = efforts
        .filter(|efforts| !efforts.is_empty())
        .map(|efforts| {
            let name = cx.text("copilot.device.effort");
            let unsaid = now.effort.is_none().then(|| (None, name.clone(), true));
            let efforts = efforts
                .iter()
                .map(|id| (Some(id.clone()), effort_name(id, cx), false));
            choice_line(
                "answers-effort",
                name,
                &now.effort.map(str::to_owned),
                unsaid.into_iter().chain(efforts).collect(),
                busy,
                pick(|id| Change::Effort(id.as_deref().unwrap_or_default())),
            )
        });
    let speeds = now.model.and_then(|one| one.speeds.as_deref());
    let speeds = speeds.filter(|speeds| !speeds.is_empty()).map(|speeds| {
        let speeds = speeds.iter().map(|one| {
            let name = speed_name(&one.id, &one.name, cx);
            (Some(one.id.clone()), name, false)
        });
        let ordinary = (None, cx.text("copilot.device.speed.standard"), false);
        choice_line(
            "answers-speed",
            cx.text("copilot.device.speed"),
            &now.speed.map(|(id, _)| id.to_owned()),
            std::iter::once(ordinary).chain(speeds).collect(),
            busy,
            pick(|id| Change::Speed(id.as_deref())),
        )
    });
    let name = match efforts.is_some() || speeds.is_some() {
        true => "copilot.device.answersBy",
        false => "copilot.device.model",
    };
    // Without room for all of them in one line, the model has the first to itself.
    let part = |field: Div, least: f32| div().relative().flex_1().min_w(px(least)).child(field);
    let rest: Vec<_> = efforts.into_iter().chain(speeds).collect();
    let rest = (!rest.is_empty()).then(|| {
        let rest = rest.into_iter().map(|field| part(field, 96.));
        row().flex_1().min_w(px(240.)).gap(px(8.)).children(rest)
    });
    let body = row()
        .flex_wrap()
        .gap(px(8.))
        .child(part(model, 200.))
        .children(rest);
    line(cx.text(name), body, None, cx)
}

/// What it may do, when it asks and who can give it work. `why` says what the level means here, or why there is no
/// higher one.
pub fn rights(
    now: Given,
    room: Room,
    why: Option<SharedString>,
    set: impl Fn(Set, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> Vec<AnyElement> {
    let mut lines = vec![];
    let terminal = room.in_terminal(now);
    let levels: Vec<_> = room
        .levels(now.level)
        .map(|level| {
            let off = !room.open.has(level) && level != now.level;
            (level, cx.text(level.text(room.terminal)), off)
        })
        .collect();
    if let [(_, only, _)] = &levels[..]
        && terminal
    {
        let name = cx.text("copilot.device.level");
        lines.push(line(name, only.clone(), why.clone(), cx).into_any_element());
    }
    if levels.len() > 1 {
        let (name, set) = (cx.text("copilot.device.level"), set.clone());
        let field = choice_line(
            "may-level",
            name.clone(),
            &now.level,
            levels,
            room.busy,
            move |level, window, cx| set(Set::Level(level), window, cx),
        );
        lines.push(line(name, field, why, cx).into_any_element());
    }
    if now.level > Level::Read && !terminal {
        let (name, set) = (cx.text("copilot.device.asks"), set.clone());
        let always = now.always || room.always;
        let choice = |to: bool, off: bool| {
            let id = if to { "always" } else { "beyond" };
            (to, cx.text(&format!("copilot.device.asks.{id}")), off)
        };
        let field = choice_line(
            "may-asks",
            name.clone(),
            &always,
            vec![choice(false, !room.here && always), choice(true, false)],
            room.busy || room.always,
            move |always, window, cx| set(Set::Always(always), window, cx),
        );
        let hint = cx.text(match (room.always, always) {
            (true, _) => "copilot.device.asks.organization",
            (_, true) => "copilot.device.asks.alwaysHint",
            (_, false) => "copilot.device.asks.beyondHint",
        });
        lines.push(line(name, field, Some(hint), cx).into_any_element());
    }
    if room.remote || now.handover || now.remote {
        let check = |name: &'static str, on: bool, to: fn(bool) -> Set| {
            let set = set.clone();
            // What takes something away works wherever the person is.
            let off = room.busy || !on && !(room.here && room.remote);
            div()
                .relative()
                .child(
                    Checkbox::new(name)
                        .label(cx.text(&format!("copilot.device.{name}")))
                        .checked(on)
                        .disabled(off)
                        .on_click(move |on, window, cx| set(to(*on), window, cx)),
                )
                .named(format!("may {name}"))
        };
        let name = cx.text("copilot.device.from");
        let body = row()
            .id("may-from")
            .role(Role::Group)
            .aria_label(name.clone())
            .flex_wrap()
            .gap_x(px(24.))
            .gap_y(px(8.))
            .py(px(8.))
            .child(check("handover", now.handover, Set::Handover))
            .child(check("remote", now.remote, Set::Remote));
        lines.push(line(name, body, None, cx).into_any_element());
    }
    lines
}

//! How the agent answers the person: the name, the language, the style and the instructions, each with where it comes
//! from. A file, `agent.md`, holds the same and can be read in and written out.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Window, div, px,
};
use gpui_component::{
    Disableable,
    input::{InputState, TextareaState},
};
use ows_api::copilot::{
    ProfileRead, ProfileReadInput, ProfileReadOutput, ProfileUpdate, ProfileUpdateInput,
    ProfileUpdateOutput, profile_read::Name, profile_update::Items,
};
use ows_client::Api;
use ows_ui::{
    Named, Paints, Route, Sides, Words,
    board::{Board, Body, Reading, Sheet, press, press_first, press_said, reading},
    cards::{Tone, block, note},
    fields::hint,
    files,
    parts::{Off, area, column, field, glyph, input, row, symbol, toast, toast_note},
    pick::choice_field,
};

const STYLES: [&str; 5] = ["balanced", "concise", "detailed", "friendly", "formal"];
const FILE: &str = "agent.md";

/// The four things as the person set them: the name, the language, the style and the instructions.
type Own = [String; 4];

pub struct Instructions {
    name: Entity<InputState>,
    language: Entity<InputState>,
    style: String,
    instructions: Entity<TextareaState>,
    /// What is kept, once it is read. The fields begin with it.
    kept: Option<Own>,
    /// What of the last change did not take effect, and why.
    left: Vec<SharedString>,
}

impl Instructions {
    pub fn new(window: &mut Window, cx: &mut Context<Board<Self>>) -> Self {
        let hint = cx.text("copilot.profile.languagePlaceholder");
        let language = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let hint = cx.text("copilot.profile.instructionsPlaceholder");
        Self {
            name: cx.new(|cx| InputState::new(window, cx)),
            language,
            style: String::new(),
            instructions: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(8, 20)
                    .placeholder(hint)
            }),
            kept: None,
            left: vec![],
        }
    }
    fn written(&self, cx: &App) -> Own {
        let line = |field: &Entity<InputState>| field.read(cx).value().trim().to_owned();
        [
            line(&self.name),
            line(&self.language),
            self.style.clone(),
            self.instructions.read(cx).value().trim().to_owned(),
        ]
    }
}
fn own(read: &ProfileReadOutput) -> Own {
    let own = &read.profile.person;
    let own = [&own.name, &own.language, &own.style, &own.instructions];
    own.map(|value| value.clone().unwrap_or_default())
}

/// The four things with what holds.
fn items(read: &ProfileReadOutput) -> [(&'static str, Option<&Name>); 4] {
    let items = &read.profile.items;
    [
        ("name", items.name.as_ref()),
        ("language", items.language.as_ref()),
        ("style", items.style.as_ref()),
        ("instructions", items.instructions.as_ref()),
    ]
}

impl Sheet for Instructions {
    type Read = ProfileReadOutput;
    const FOLLOWS: &'static [&'static str] = &["copilot.profile."];

    fn read(&self, _: &Route, _: &App) -> Reading<ProfileReadOutput> {
        reading(|api| api.call::<ProfileRead>(&ProfileReadInput::default()))
    }
    fn title(&self, _: Option<&ProfileReadOutput>, cx: &App) -> SharedString {
        cx.text("copilot.settings.tab.profile")
    }
    fn width(&self) -> f32 {
        crate::setting::WIDE
    }
    fn lead(&self, cx: &App) -> Option<SharedString> {
        Some(cx.text("copilot.profile.intro"))
    }

    fn draw(
        board: &Board<Self>,
        read: &ProfileReadOutput,
        window: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let own = own(read);
        if board.sheet.kept.as_ref() != Some(&own) {
            cx.defer_in(window, move |board, window, cx| {
                let sheet = &mut board.sheet;
                let [name, language, style, instructions] = own.clone();
                (sheet.kept, sheet.style) = (Some(own), style);
                let fields = [(&sheet.name, name), (&sheet.language, language)];
                for (field, value) in fields {
                    field.update(cx, |field, cx| field.set_value(value, window, cx));
                }
                let field = sheet.instructions.clone();
                field.update(cx, |field, cx| field.set_value(instructions, window, cx));
                cx.notify();
            });
        }
        let mut parts = vec![];
        if let Some(policy) = &read.profile.policy {
            let text = div().child(SharedString::from(policy.text.clone().unwrap_or_default()));
            let title = cx.text("copilot.profile.policy");
            parts.push(
                block(title, None, vec![], cx)
                    .child(text)
                    .into_any_element(),
            );
        }
        let left = board.sheet.left.iter();
        let left: Vec<_> = left
            .map(|text| note("info", text.clone(), Tone::Look, cx))
            .collect();
        let sheet = &board.sheet;
        let fields = items(read).map(|(id, item)| {
            let label = cx.text(&format!("copilot.profile.{id}"));
            let is_locked = item.is_some_and(|item| item.locked.is_some());
            let control = match id {
                "name" => line(id, &sheet.name, label.clone(), is_locked, cx),
                "language" => line(id, &sheet.language, label.clone(), is_locked, cx),
                "style" => style(&sheet.style, is_locked, cx),
                _ => {
                    let text = area(&sheet.instructions, cx).aria_label(label.clone());
                    let text = div().relative().child(text.off(is_locked, cx));
                    text.named(id).into_any_element()
                }
            };
            field(label, control, cx).children(item.map(|item| holds(id, item, cx)))
        });
        let import = press("import-instructions", "copilot.profile.import", cx)
            .icon(glyph("place_item"))
            .disabled(board.busy)
            .on_click(cx.listener(|board, _, window, cx| import(board, window, cx)));
        let export = press("export-instructions", "copilot.profile.export", cx)
            .icon(glyph("download"))
            .on_click(cx.listener(|board, _, window, cx| export(board, window, cx)));
        let save = press_first("save-instructions", "copilot.profile.save", cx)
            .loading(board.busy)
            .on_click(cx.listener(|board, _, window, cx| save(board, window, cx)));
        let presses = row().flex_wrap().justify_to_end().gap(px(8.));
        let presses = presses.child(import).child(export).child(save);
        let title = cx.text("copilot.profile.title");
        parts.push(
            block(title, None, vec![], cx)
                .child(column().gap(px(16.)).children(fields))
                .children(left)
                .child(presses)
                .into_any_element(),
        );
        Body::Parts(parts)
    }
}

/// A field of one line.
fn line(
    name: &'static str,
    state: &Entity<InputState>,
    label: SharedString,
    is_locked: bool,
    cx: &App,
) -> AnyElement {
    let field = input(state, cx).aria_label(label).off(is_locked, cx);
    let field = div().relative().child(field).named(name);
    field.into_any_element()
}
fn style(style: &String, is_locked: bool, cx: &mut Context<Board<Instructions>>) -> AnyElement {
    let inherit = (String::new(), cx.text("copilot.profile.style.inherit"));
    let styles = STYLES.map(|one| {
        let name = cx.text(&format!("copilot.profile.style.{one}"));
        (one.to_owned(), name)
    });
    let styles: Vec<_> = std::iter::once(inherit).chain(styles).collect();
    if is_locked {
        let set = styles.iter().find(|(one, _)| one == style);
        let set = set.map(|(_, name)| name.clone()).unwrap_or_default();
        let field = press_said("style", set).w_full().disabled(true);
        return field.into_any_element();
    }
    let board = cx.entity();
    choice_field("style", style, styles, move |style, _, cx| {
        board.update(cx, |board, cx| {
            board.sheet.style = style;
            cx.notify();
        });
    })
    .into_any_element()
}

/// What holds under a field, where it is not what the person wrote there, and where it comes from.
fn holds(id: &str, item: &Name, cx: &App) -> AnyElement {
    let value = item.value.as_ref().filter(|_| item.source != "person");
    let value = value.map(|value| {
        let value = match id {
            "style" => cx
                .text(&format!("copilot.profile.style.{value}"))
                .to_string(),
            _ => value.clone(),
        };
        hint(
            cx.text_with("copilot.profile.inEffect", &[("value", value.into())]),
            cx,
        )
    });
    let source = match &item.locked {
        Some(reason) => cx.text_with("copilot.profile.locked", &[("reason", reason.into())]),
        None => cx.text(&format!("copilot.profile.source.{}", item.source)),
    };
    let lock = item.locked.as_ref().map(|_| {
        let lock = symbol("lock").size(px(14.)).flex_none();
        lock.text_color(cx.paint().on_surface_variant)
    });
    let paint = cx.paint();
    let source = row()
        .min_h(px(20.))
        .px(px(6.))
        .gap(px(4.))
        .rounded(px(4.))
        .bg(paint.surface_container_low)
        .children(lock)
        .child(hint(source, cx));
    let line = row().flex_wrap().gap(px(8.));
    line.children(value).child(source).into_any_element()
}

/// Says that it was saved, and keeps on screen what was not.
fn changed(
    board: &mut Board<Instructions>,
    answer: ProfileUpdateOutput,
    window: &mut Window,
    cx: &mut Context<Board<Instructions>>,
) {
    let skipped = answer.skipped.iter().map(|one| {
        let item = cx.text(&format!("copilot.profile.{}", one.item));
        let given = [
            ("item", item.to_string().into()),
            ("reason", (&one.reason).into()),
        ];
        cx.text_with("copilot.profile.skipped", &given)
    });
    let problems = answer.problems.iter().map(SharedString::from);
    board.sheet.left = skipped.chain(problems).collect();
    toast(cx.text("copilot.profile.saved"), window, cx);
}

fn save(
    board: &mut Board<Instructions>,
    window: &mut Window,
    cx: &mut Context<Board<Instructions>>,
) {
    let Some((read, kept)) = board.read.ready().zip(board.sheet.kept.as_ref()) else {
        return;
    };
    let written = board.sheet.written(cx);
    // Only what is different is sent, and nothing the organization locked. An emptied field gives the item back to it.
    let items = items(read).into_iter().zip(kept).zip(written);
    let changes = items.map(|(((_, item), kept), written)| {
        let free = item.is_none_or(|item| item.locked.is_none());
        (free && *kept != written).then(|| (!written.is_empty()).then_some(written))
    });
    let changes: Vec<_> = changes.collect();
    let mut changes = changes.into_iter();
    let mut next = || changes.next().flatten();
    let input = ProfileUpdateInput {
        scope: "person".into(),
        markdown: None,
        items: Some(Items {
            name: next(),
            language: next(),
            style: next(),
            instructions: next(),
        }),
    };
    let work = move |api: &Api| api.call::<ProfileUpdate>(&input);
    board.act_then(window, cx, work, changed);
}

fn import(_: &mut Board<Instructions>, window: &mut Window, cx: &mut Context<Board<Instructions>>) {
    files::choose(false, window, cx, |board, paths, window, cx| {
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return toast_note(cx.text("copilot.own.unreadable"), window, cx);
        };
        let input = ProfileUpdateInput {
            scope: "person".into(),
            markdown: Some(text),
            items: None,
        };
        let work = move |api: &Api| api.call::<ProfileUpdate>(&input);
        board.act_then(window, cx, work, changed);
    });
}

fn export(_: &mut Board<Instructions>, window: &mut Window, cx: &mut Context<Board<Instructions>>) {
    files::place(FILE, window, cx, |board, path, window, cx| {
        let text = board
            .read
            .ready()
            .and_then(|read| read.markdown.person.clone());
        let written = std::fs::write(&path, text.unwrap_or_default()).is_ok();
        let said = if written { "exported" } else { "unwritable" };
        toast(cx.text(&format!("copilot.own.{said}")), window, cx);
    });
}

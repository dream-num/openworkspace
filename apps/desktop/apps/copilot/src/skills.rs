//! The person's skills: instructions written once, that Copilot, the agent and the flows follow. A new one is written,
//! made from a template, drafted by the agent or read from a file, and is off until it is turned on.

use crate::{
    frame::front,
    skill_form::{Begun, SkillForm, flow_line},
    skill_text::{self, Linked},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Role, SharedString,
    Styled, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, input::TextareaState};
use ows_api::copilot::{
    SkillCopy, SkillCopyInput, SkillCreate, SkillCreateInput, SkillDraft, SkillDraftInput,
    SkillGet, SkillGetInput, SkillList, SkillListInput, SkillPublish, SkillPublishInput,
    SkillShare, SkillShareInput, SkillTemplateList, SkillTemplateListInput, SkillTurnoff,
    SkillTurnoffInput, SkillTurnon, SkillTurnonInput, SkillUnpublish, SkillUnpublishInput,
    SkillUpdate, SkillUpdateInput,
    skill_get::Skill,
    skill_template_list::{Template, Translation},
};
use ows_client::Api;
use ows_ui::{
    Answer, MEDIUM, Named, Paints, Route, Sides, Words, Workspace,
    board::{Board, Body, Reading, Sheet, press, press_first, reading},
    cards::{Tone, block, line, lines, note, state},
    files,
    form::Form,
    markdown::markdown,
    parts::{
        Ask, Parts, Pressed, Waits, area, bare, column, confirm, empty, field, glyph, heading,
        quiet, row, small_button, symbol, toast, toast_note,
    },
    pieces::star,
};

/// How many templates are seen before the person asks for more.
const FEW: usize = 6;
/// The kinds of templates, in the order of `skillTemplateCategories`.
const KINDS: [&str; 7] = [
    "all",
    "general",
    "finance-legal",
    "sales-customer",
    "hr-operations",
    "engineering-product",
    "marketing-data",
];

#[derive(Default)]
pub struct Skills {
    /// Which kind of templates is shown, where it is not all of them.
    kind: Option<&'static str>,
    more: bool,
}

pub struct Listed {
    skills: Vec<Skill>,
    templates: Vec<Template>,
}

fn turn(api: &Api, id: String, on: bool) -> Answer<Skill> {
    match on {
        true => api.call::<SkillTurnon>(&SkillTurnonInput { id }),
        false => api.call::<SkillTurnoff>(&SkillTurnoffInput { id }),
    }
}

/// The switch of a skill, wherever it is shown.
fn switch<S: Sheet>(skill: &Skill, busy: bool, cx: &mut Context<Board<S>>) -> AnyElement {
    let id = skill.id.clone();
    let named = [("name", (&skill.name).into())];
    let label = cx.text_with("copilot.skills.turnOnNamed", &named);
    let name = SharedString::from(format!("turn {}", skill.name));
    let switch = ows_ui::parts::switch(name.clone(), cx)
        .checked(skill.state == "on")
        .disabled(busy)
        .accessibility_label(label)
        .on_click(cx.listener(move |board, on: &bool, window, cx| {
            let (id, on) = (id.clone(), *on);
            let said = if on {
                "copilot.skills.turnedOn"
            } else {
                "copilot.skills.turnedOff"
            };
            board.act(said, window, cx, move |api| turn(api, id, on));
        }));
    div()
        .relative()
        .child(switch)
        .named(name)
        .into_any_element()
}

/// Opens a skill, or what a new one begins with, beside the list.
fn show<S: Sheet>(
    board: &mut Board<S>,
    what: What,
    window: &mut Window,
    cx: &mut Context<Board<S>>,
) {
    board.beside("skill", window, cx, move |_, cx| {
        if let What::Described(words) = &what {
            cx.observe(words, |_, _, cx| cx.notify()).detach();
        }
        One { what, form: None }
    });
}
fn open_one<S: Sheet>(
    board: &mut Board<S>,
    id: String,
    window: &mut Window,
    cx: &mut Context<Board<S>>,
) {
    show(board, What::Is(id), window, cx);
}

impl Sheet for Skills {
    type Read = Listed;
    const FOLLOWS: &'static [&'static str] = &["copilot.skill."];

    fn read(&self, _: &Route, _: &App) -> Reading<Listed> {
        reading(|api| {
            let templates = api.call::<SkillTemplateList>(&SkillTemplateListInput::default());
            Ok(Listed {
                skills: api.call::<SkillList>(&SkillListInput::default())?,
                templates: templates.unwrap_or_default(),
            })
        })
    }
    fn title(&self, _: Option<&Listed>, cx: &App) -> SharedString {
        cx.text("copilot.skills.title")
    }
    fn lead(&self, cx: &App) -> Option<SharedString> {
        Some(cx.text("copilot.skills.intro"))
    }
    fn went(board: &mut Board<Self>, window: &mut Window, cx: &mut Context<Board<Self>>) {
        // Once: closing what stands beside the list leaves the list alone.
        match std::mem::take(&mut board.at).part(0) {
            Some("new") => show(board, What::New(Begun::default(), None), window, cx),
            Some(id) => open_one(board, id.to_owned(), window, cx),
            None => {}
        }
    }
    fn actions(board: &Board<Self>, _: &Listed, cx: &mut Context<Board<Self>>) -> Parts {
        let write = press_first("write-skill", "copilot.skills.create", cx)
            .icon(glyph("menu_book"))
            .disabled(board.busy)
            .on_click(cx.listener(|board, _, window, cx| {
                show(board, What::New(Begun::default(), None), window, cx);
            }));
        vec![write.into_any_element()]
    }

    fn draw(
        board: &Board<Self>,
        read: &Listed,
        _: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let words = div().says(cx.text("copilot.skills.describe"));
        let words = row().gap(px(6.)).child(star(16.)).child(words);
        let describe = small_button("describe-skill")
            .child(words.text_size(px(13.)))
            .named("describe-skill")
            .on_click(cx.listener(|board, _, window, cx| {
                let hint = cx.text("copilot.skills.describePlaceholder");
                let words = cx.new(|cx| {
                    let words = TextareaState::new(window, cx);
                    words.auto_grow(4, 12).placeholder(hint)
                });
                words.update(cx, |words, cx| words.focus(window, cx));
                show(board, What::Described(words), window, cx);
            }));
        let import = press("import-skill", "copilot.skillPicker.tab.import", cx)
            .icon(glyph("place_item"))
            .disabled(board.busy)
            .on_click(cx.listener(|_, _, window, cx| import(window, cx)));
        let ways = row().flex_wrap().gap(px(8.));
        let ways = ways.child(describe).child(import);
        let mut parts = vec![ways.into_any_element()];
        if read.skills.is_empty() {
            let none = cx.text("copilot.skills.none");
            parts.push(empty("menu_book", none, None, cx).into_any_element());
        }
        let group = |skill: &Skill| match (skill.scope.as_str(), skill.mine) {
            ("organization", _) => "organization",
            (_, true) => "yours",
            _ => "shared",
        };
        let groups = ["yours", "organization", "shared"].into_iter();
        let groups = groups.filter_map(|name| {
            let skills = read.skills.iter().filter(|skill| group(skill) == name);
            let rows: Vec<_> = skills.map(|skill| skill_line(board, skill, cx)).collect();
            if rows.is_empty() {
                return None;
            }
            let title = cx.text(&format!("copilot.skills.group.{name}"));
            let block = block(title, None, vec![], cx).child(lines(rows, cx));
            Some(block.into_any_element())
        });
        parts.extend(groups);
        if !read.templates.is_empty() {
            parts.push(templates(board, &read.templates, cx));
        }
        Body::Parts(parts)
    }
}

fn skill_line(board: &Board<Skills>, skill: &Skill, cx: &mut Context<Board<Skills>>) -> AnyElement {
    let back = match skill.mine {
        true => vec![switch(skill, board.busy, cx)],
        false => vec![],
    };
    let id = skill.id.clone();
    let name = format!("skill {}", skill.name);
    let words = div()
        .id(SharedString::from(name.clone()))
        .relative()
        .flex_1()
        .min_w_0()
        .aria_label(skill.name.clone())
        .pressed(cx.paint().focus_ring)
        .child(line(
            Some(front("menu_book", cx)),
            &skill.name,
            [SharedString::from(&skill.description)],
            vec![],
            cx,
        ))
        .on_click(cx.listener(move |board, _, window, cx| {
            open_one(board, id.clone(), window, cx);
        }))
        .named(name);
    row()
        .w_full()
        .gap(px(12.))
        .child(words)
        .children(back)
        .into_any_element()
}

/// Makes a skill of a `SKILL.md`. It stays off, as every new one.
fn import(window: &mut Window, cx: &mut Context<Board<Skills>>) {
    files::choose(
        false,
        window,
        cx,
        |board: &mut Board<Skills>, paths, window, cx| {
            let text = paths
                .first()
                .and_then(|path| std::fs::read_to_string(path).ok());
            let Some(text) = text else {
                return toast_note(cx.text("copilot.own.unreadable"), window, cx);
            };
            let input = SkillCreateInput {
                markdown: Some(text),
                ..Default::default()
            };
            board.act_then(
                window,
                cx,
                move |api| api.call::<SkillCreate>(&input),
                |board, skill, window, cx| {
                    toast(cx.text("copilot.skills.startsOff"), window, cx);
                    open_one(board, skill.id, window, cx);
                },
            );
        },
    );
}

/// A template in the person's language, where it has it.
fn said(template: &Template, chinese: bool) -> (Begun, String) {
    let words = template.translations.as_ref().filter(|_| chinese);
    let words = words.and_then(|words| words.get("zh-CN"));
    let here = |take: fn(&Translation) -> Option<String>, other: &String| {
        words.and_then(take).unwrap_or_else(|| other.clone())
    };
    let begun = Begun {
        name: here(|words| words.name.clone(), &template.name),
        description: here(|words| words.description.clone(), &template.description),
        instructions: here(|words| words.instructions.clone(), &template.instructions),
    };
    let outcome = words.and_then(|words| words.outcome_summary.clone());
    let outcome = outcome.or_else(|| template.outcome_summary.clone());
    let outcome = outcome.unwrap_or_else(|| begun.description.clone());
    (begun, outcome)
}

/// The templates of the workspace and of the organization, as cards under the kinds that they are of.
fn templates(
    board: &Board<Skills>,
    templates: &[Template],
    cx: &mut Context<Board<Skills>>,
) -> AnyElement {
    let (paint, sheet) = (cx.paint(), &board.sheet);
    let chinese = Workspace::of(cx).clock.language == ows_ui::Language::Chinese;
    let kinds = KINDS.map(|kind| {
        let chosen = sheet.kind.unwrap_or("all") == kind;
        let hover = if chosen {
            paint.secondary_container
        } else {
            paint.state_hover
        };
        let words = cx.text(&format!("copilot.skillPicker.category.{kind}"));
        row()
            .id(kind)
            .role(Role::Button)
            .aria_label(words.clone())
            .aria_selected(chosen)
            .tab_index(0)
            .relative()
            .h(px(28.))
            .px(px(11.))
            .rounded_full()
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .text_color(paint.on_surface_variant)
            .when(chosen, |pill| {
                pill.border_color(gpui::transparent_black())
                    .bg(paint.secondary_container)
                    .text_color(paint.on_secondary_container)
            })
            .hover(move |pill| pill.bg(hover))
            .focus_visible(|pill| pill.border_color(paint.focus_ring))
            .cursor_pointer()
            .text_size(px(12.))
            .line_height(px(16.))
            .font_weight(MEDIUM)
            .says(words)
            .on_click(cx.listener(move |board, _, _, cx| {
                board.sheet.kind = (kind != "all").then_some(kind);
                board.sheet.more = false;
                cx.notify();
            }))
            .named(format!("kind {kind}"))
    });
    // What the organization made stands under every kind.
    let shown = templates.iter().filter(|one| {
        let of = |kind: &str| one.category.as_deref() == Some(kind);
        sheet.kind.is_none_or(of) || one.source == "organization"
    });
    let shown: Vec<_> = shown.collect();
    let many = shown.len() > FEW;
    let most = if many && !sheet.more {
        FEW
    } else {
        shown.len()
    };
    let cards = shown.into_iter().take(most).map(|template| {
        let (begun, outcome) = said(template, chinese);
        card(template, begun, outcome, cx)
    });
    let cards: Vec<_> = cards.collect();
    // The last line keeps its cards as wide as those over them.
    let rest = (0..3).map(|_| div().flex_1().flex_basis(px(247.)).h_0());
    let cards = row()
        .items_stretch()
        .flex_wrap()
        .gap_x(px(16.))
        .gap_y(px(16.))
        .children(cards)
        .children(rest);
    let (words, icon) = match sheet.more {
        true => ("copilot.skills.viewLess", "keyboard_arrow_up"),
        false => ("copilot.skills.viewMore", "keyboard_arrow_down"),
    };
    let more = many.then(|| {
        let words = cx.text(words);
        let more = link("more-templates", words.clone(), cx)
            .says(words)
            .child(symbol(icon).size(px(18.)))
            .on_click(cx.listener(|board, _, _, cx| {
                board.sheet.more = !board.sheet.more;
                cx.notify();
            }))
            .named("more-templates");
        row().w_full().justify_center().child(more)
    });
    column()
        .w_full()
        .gap(px(12.))
        .child(heading(cx.text("copilot.skills.templates")))
        .child(row().flex_wrap().gap(px(6.)).children(kinds))
        .child(cards)
        .children(more)
        .into_any_element()
}
/// `said` is what a screen reader says of it.
fn link(id: impl Into<gpui::ElementId>, said: SharedString, cx: &App) -> gpui::Stateful<gpui::Div> {
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(said)
        .tab_index(0)
        .relative()
        .gap(px(8.))
        .text_color(cx.paint().primary)
        .font_weight(MEDIUM)
        .cursor_pointer()
        .hover(|link| link.underline())
        .focus_visible(|link| link.underline())
}
fn card(
    template: &Template,
    begun: Begun,
    outcome: String,
    cx: &mut Context<Board<Skills>>,
) -> AnyElement {
    let paint = cx.paint();
    let named = [("name", (&begun.name).into())];
    let label = cx.text_with("copilot.skills.customizeNamed", &named);
    let (id, name) = (template.id.clone(), SharedString::from(&begun.name));
    let customize = link(SharedString::from(format!("customize {id}")), label, cx)
        .says(cx.text("copilot.skills.customize"))
        .named(format!("customize {id}"))
        .on_click(cx.listener(move |board, _, window, cx| {
            let what = What::New(begun.clone(), Some(id.clone()));
            show(board, what, window, cx);
        }));
    column()
        .flex_1()
        .flex_basis(px(247.))
        .min_w(px(247.))
        .min_h(px(180.))
        .p(px(20.))
        .gap(px(8.))
        .bg(paint.card)
        .border_1()
        .border_color(paint.card_outline)
        .rounded(px(12.))
        .child(
            div()
                .text_size(px(22.))
                .line_height(px(28.))
                .font_weight(MEDIUM)
                .says(name),
        )
        .child(
            div()
                .text_color(paint.on_surface_variant)
                .child(SharedString::from(outcome)),
        )
        .child(div().flex_1())
        .child(row().child(customize))
        .into_any_element()
}

/// What stands beside the list.
enum What {
    /// What a skill should do, in the person's words: the agent drafts it.
    Described(Entity<TextareaState>),
    /// One that is not made yet: what it begins with, and the template that this is from.
    New(Begun, Option<String>),
    Is(String),
}

/// One skill: what it says, whether it is on, and who else has it. It is changed where it stands.
struct One {
    what: What,
    /// The form, and the version of the skill that it began with.
    form: Option<(Entity<SkillForm>, Option<f64>)>,
}

struct Shown {
    skill: Option<Skill>,
    flows: Vec<Linked>,
}

/// The form for what is read, where there is none yet or a newer version came and nothing was written.
fn begins(board: &Board<One>, read: &Shown, window: &Window, cx: &mut Context<Board<One>>) {
    let begun = match (&board.sheet.what, &read.skill) {
        (What::New(begun, _), _) => begun.clone(),
        (What::Is(_), Some(skill)) if skill.can_edit => Begun {
            name: skill.name.clone(),
            description: skill.description.clone(),
            instructions: skill.instructions.clone(),
        },
        _ => return,
    };
    let version = read.skill.as_ref().and_then(|skill| skill.revision);
    let stands = |(form, of): &(Entity<SkillForm>, Option<f64>)| {
        *of == version || form.read(cx).is_changed(cx)
    };
    if board.sheet.form.as_ref().is_some_and(stands) {
        return;
    }
    let flows = read.flows.clone();
    cx.defer_in(window, move |board, window, cx| {
        let form = SkillForm::new(&begun, &flows, window, cx);
        cx.observe(&form, |_, _, cx| cx.notify()).detach();
        board.sheet.form = Some((form, version));
        cx.notify();
    });
}

impl Sheet for One {
    type Read = Shown;
    const FOLLOWS: &'static [&'static str] = &["copilot.skill."];

    fn read(&self, _: &Route, _: &App) -> Reading<Shown> {
        let id = match &self.what {
            What::Is(id) => Some(id.clone()),
            _ => None,
        };
        reading(move |api| {
            let skill = id.map(|id| api.call::<SkillGet>(&SkillGetInput { id }));
            Ok(Shown {
                skill: skill.transpose()?,
                flows: skill_text::flows(api),
            })
        })
    }
    fn title(&self, read: Option<&Shown>, cx: &App) -> SharedString {
        let skill = read.and_then(|read| read.skill.as_ref());
        match (&self.what, skill) {
            (What::Described(_), _) => cx.text("copilot.skills.describe"),
            (What::New(..), _) => cx.text("copilot.skills.newTitle"),
            (What::Is(_), Some(skill)) => skill.name.clone().into(),
            (What::Is(_), None) => cx.text("copilot.skills.title"),
        }
    }

    fn draw(
        board: &Board<Self>,
        read: &Shown,
        window: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        begins(board, read, window, cx);
        match (&board.sheet.what, &read.skill) {
            (What::Described(words), _) => Body::Parts(described(board, &words.clone(), cx)),
            (What::New(_, template), _) => Body::Parts(made(board, template.clone(), cx)),
            (What::Is(_), Some(skill)) => Body::Parts(opened(board, skill, &read.flows, cx)),
            (What::Is(_), None) => Body::Parts(vec![]),
        }
    }
}

fn cancel(cx: &mut Context<Board<One>>) -> AnyElement {
    bare(press("leave-skill", "copilot.skills.cancel", cx), cx)
        .on_click(cx.listener(|board, _, window, cx| board.close(window, cx)))
        .into_any_element()
}
/// What can be done with a skill, under it.
fn actions(actions: Parts) -> AnyElement {
    let line = row().w_full().flex_wrap().justify_to_end().gap(px(8.));
    line.children(actions).into_any_element()
}

/// Lets the agent draft a skill, which the person reads and changes before it is made.
fn described(
    board: &Board<One>,
    words: &Entity<TextareaState>,
    cx: &mut Context<Board<One>>,
) -> Parts {
    let label = cx.text("copilot.skills.describeLabel");
    let written = area(words, cx).aria_label(label.clone());
    let written = div().relative().child(written).named("words");
    let busy = board.busy.then(|| {
        let says = cx.text("copilot.skills.drafting");
        let says = quiet(says, cx).id("drafting").role(Role::Status);
        says.into_any_element()
    });
    let none = words.read(cx).value().trim().is_empty();
    let words = words.clone();
    let draft = press_first("draft-skill", "copilot.skills.draft", cx)
        .loading(board.busy)
        .waits(none, cx)
        .on_click(cx.listener(move |board, _, window, cx| {
            let input = SkillDraftInput {
                description: words.read(cx).value().trim().to_owned(),
            };
            let work = move |api: &Api| api.call::<SkillDraft>(&input);
            board.act_then(window, cx, work, |board, draft, _, _| {
                let begun = Begun {
                    name: draft.name,
                    description: draft.description,
                    instructions: draft.instructions,
                };
                board.sheet.what = What::New(begun, None);
            });
        }));
    let mut parts = vec![field(label, written, cx).into_any_element()];
    parts.extend(busy);
    parts.push(actions(vec![cancel(cx), draft.into_any_element()]));
    parts
}

/// The form of a new skill.
fn made(board: &Board<One>, template: Option<String>, cx: &mut Context<Board<One>>) -> Parts {
    let starts = quiet(cx.text("copilot.skills.startsOff"), cx);
    let mut parts = vec![starts.into_any_element()];
    let Some((form, _)) = board.sheet.form.clone() else {
        return parts;
    };
    parts.push(form.clone().into_any_element());
    let ready = form.read(cx).is_ready(cx);
    let create = press_first("create-skill", "copilot.skills.create", cx)
        .loading(board.busy)
        .waits(!ready, cx)
        .on_click(cx.listener(move |board, _, window, cx| {
            let written = form.read(cx).begun(cx);
            let input = SkillCreateInput {
                name: Some(written.name),
                description: Some(written.description),
                instructions: Some(written.instructions),
                template: template.clone(),
                markdown: None,
            };
            let work = move |api: &Api| api.call::<SkillCreate>(&input);
            board.act_then(window, cx, work, |board, skill, window, cx| {
                toast(cx.text("copilot.skills.startsOff"), window, cx);
                board.sheet.form = None;
                board.sheet.what = What::Is(skill.id);
            });
        }));
    parts.push(actions(vec![cancel(cx), create.into_any_element()]));
    parts
}

/// A skill that is there.
fn opened(
    board: &Board<One>,
    skill: &Skill,
    there: &[Linked],
    cx: &mut Context<Board<One>>,
) -> Parts {
    let whose = match (skill.scope.as_str(), skill.mine) {
        ("organization", _) => cx.text("copilot.skills.byOrganization"),
        (_, true) => cx.text("copilot.skills.yours"),
        _ => {
            let given = [("name", (&skill.owner.name).into())];
            cx.text_with("copilot.skills.sharedBy", &given)
        }
    };
    let (word, tone) = match skill.state == "on" {
        true => ("on", Tone::Good),
        false => ("off", Tone::Plain),
    };
    let word = cx.text(&format!("copilot.skills.{word}"));
    let turns = skill.mine.then(|| switch(skill, board.busy, cx));
    let head = row()
        .gap(px(12.))
        .child(div().flex_1().child(quiet(whose, cx)))
        .child(state(word, tone, cx))
        .children(turns);
    let mut parts = vec![head.into_any_element()];
    if let Some(reason) = &skill.reason {
        parts.push(note("info", reason, Tone::Look, cx).into_any_element());
    }
    if skill.active {
        let given = [("name", (&skill.name).into())];
        let how = cx.text_with("copilot.skills.howToUse", &given);
        parts.push(note("alternate_email", how, Tone::Plain, cx).into_any_element());
    }
    let mut ways = vec![];
    if !skill.can_edit {
        let applies = div().child(SharedString::from(&skill.description));
        let applies = block(cx.text("copilot.skills.line"), None, vec![], cx).child(applies);
        parts.push(applies.into_any_element());
        let (body, linked) = skill_text::read(&skill.instructions);
        let instructions = block(cx.text("copilot.skills.instructions"), None, vec![], cx)
            .child(markdown("skill-instructions", body.to_owned(), cx));
        parts.push(instructions.into_any_element());
        if !linked.is_empty() {
            let rows = linked.iter().map(|flow| flow_line(flow, there, cx));
            let help = Some(cx.text("copilot.skills.flowHelp"));
            let flows = block(cx.text("copilot.skills.flows"), help, vec![], cx).children(rows);
            parts.push(flows.into_any_element());
        }
        ways.push(copy(board, skill, cx));
    }
    ways.extend(given_to(board, skill, cx));
    if let Some((form, version)) = board.sheet.form.clone().filter(|_| skill.can_edit) {
        parts.push(form.clone().into_any_element());
        let waits = !form.read(cx).is_changed(cx) || !form.read(cx).is_ready(cx);
        let id = skill.id.clone();
        let save = press_first("save-skill", "copilot.skills.save", cx)
            .loading(board.busy)
            .waits(waits, cx)
            .on_click(cx.listener(move |board, _, window, cx| {
                let written = form.read(cx).begun(cx);
                let input = SkillUpdateInput {
                    id: id.clone(),
                    name: Some(written.name),
                    description: Some(written.description),
                    instructions: Some(written.instructions),
                    expected_revision: version.unwrap_or_default(),
                };
                let work = move |api: &Api| api.call::<SkillUpdate>(&input);
                board.act_then(window, cx, work, |board, _, window, cx| {
                    toast(cx.text("copilot.skills.saved"), window, cx);
                    // The form begins again with what was saved.
                    board.sheet.form = None;
                });
            }));
        ways.push(save.into_any_element());
    }
    parts.push(actions(ways));
    parts
}

fn copy(board: &Board<One>, skill: &Skill, cx: &mut Context<Board<One>>) -> AnyElement {
    let id = skill.id.clone();
    press("copy-skill", "copilot.skills.copy", cx)
        .icon(glyph("content_copy"))
        .disabled(board.busy)
        .on_click(cx.listener(move |board, _, window, cx| {
            let input = SkillCopyInput { id: id.clone() };
            let work = move |api: &Api| api.call::<SkillCopy>(&input);
            board.act_then(window, cx, work, |board, copy, window, cx| {
                // The copy takes the place of what it was made from.
                board.sheet.what = What::Is(copy.id);
                board.sheet.form = None;
                toast(cx.text("copilot.skills.startsOff"), window, cx);
            });
        }))
        .into_any_element()
}

/// Who else gets a skill: the organization, as an administrator says, or one person.
fn given_to(board: &Board<One>, skill: &Skill, cx: &mut Context<Board<One>>) -> Parts {
    let mut actions: Parts = vec![];
    let me = &Workspace::of(cx).me;
    let admin = me.workspace.as_ref();
    let admin = admin.is_some_and(|one| ["owner", "admin"].contains(&&*one.role));
    if admin && skill.scope == "personal" {
        actions.push(publish(board, skill, cx));
    }
    if admin && skill.scope == "organization" {
        actions.push(withdraw(board, skill, cx));
    }
    if skill.scope == "personal" && skill.mine {
        let id = skill.id.clone();
        let share = press("share-skill", "copilot.skills.share", cx)
            .icon(glyph("person_add"))
            .disabled(board.busy)
            .on_click(cx.listener(move |board, _, window, cx| {
                share(board, id.clone(), window, cx);
            }));
        actions.push(share.into_any_element());
    }
    actions
}

fn share(board: &mut Board<One>, id: String, window: &mut Window, cx: &mut Context<Board<One>>) {
    let form = Form::new(window, cx, |form| {
        form.people("people", "copilot.skills.shareWith", |people| {
            people.finds(&["person"], &["directory"])
        })
        .needed()
        .help("copilot.skills.shareHelp");
    });
    let ask = Ask::new(
        cx.text("copilot.skills.share"),
        cx.text("copilot.skills.share"),
    );
    board.ask(
        ask,
        form,
        "copilot.own.shared",
        window,
        cx,
        move |api, given| {
            api.call::<SkillShare>(&SkillShareInput {
                id: id.clone(),
                people: given.many("people"),
            })
        },
    );
}

/// Offers the skill to everyone in the organization, which only an administrator may.
fn publish(board: &Board<One>, skill: &Skill, cx: &mut Context<Board<One>>) -> AnyElement {
    let id = skill.id.clone();
    press("publish-skill", "copilot.skills.publish", cx)
        .disabled(board.busy)
        .on_click(cx.listener(move |board, _, window, cx| {
            let ask = (
                cx.text("copilot.skills.publish"),
                cx.text("copilot.own.publishLead"),
                cx.text("copilot.skills.publish"),
            );
            let input = SkillPublishInput {
                id: id.clone(),
                ..Default::default()
            };
            board.sure(
                ask,
                false,
                "copilot.skills.published",
                window,
                cx,
                move |api| api.call::<SkillPublish>(&input),
            );
        }))
        .into_any_element()
}

fn withdraw(board: &Board<One>, skill: &Skill, cx: &mut Context<Board<One>>) -> AnyElement {
    let id = skill.id.clone();
    press("withdraw-skill", "copilot.own.withdraw", cx)
        .disabled(board.busy)
        .on_click(cx.listener(move |_, _, window, cx| {
            let input = SkillUnpublishInput { id: id.clone() };
            let view = cx.entity();
            confirm(
                cx.text("copilot.own.withdraw"),
                cx.text("copilot.own.withdrawLead"),
                cx.text("copilot.own.withdraw"),
                true,
                move |window, cx| {
                    let input = input.clone();
                    let work = move |api: &Api| api.call::<SkillUnpublish>(&input);
                    view.update(cx, |board, cx| {
                        board.act_then(window, cx, work, |board, _, window, cx| {
                            toast(cx.text("copilot.own.withdrawn"), window, cx);
                            // The skill everyone had is gone.
                            board.close(window, cx);
                        });
                    });
                },
                window,
                cx,
            );
        }))
        .into_any_element()
}

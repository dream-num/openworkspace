//! What a flow, a step, an event and an input are called. The words are the page's own, taken from its catalogs when
//! the client is built; what they do not name, such as an outside service's operation, keeps the name the server gives.

use crate::{
    catalog::{AGENT_STEP, ASK, WAIT_UNTIL},
    model::{
        condition::{Condition, Join, Operator, Row, Rules, rules},
        ends::{End, Stage},
        expression::{Part, Piece, Reference, pieces},
        schedule::{Length, Start, event},
        tree::{Filter, Kind, Node},
    },
};
use gpui::{App, SharedString};
use ows_ui::{Language, When, Words, pieces::app_symbol};
use serde_json::{Value, json};
use std::sync::Once;

/// The names of capabilities, events and inputs, which only a flow that is drawn needs: thousands of words.
pub fn learn_names(cx: &mut App) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        ows_ui::texts::add(
            include_str!(concat!(env!("OUT_DIR"), "/names.en.json")),
            include_str!(concat!(env!("OUT_DIR"), "/names.zh-CN.json")),
        );
    });
    ows_ui::tongue::also(NAMES, cx);
}
const NAMES: &str = "names";
/// The language that things are named in, and whether the names are here in it.
pub fn spoken(cx: &App) -> (Language, bool) {
    let language = cx.language();
    (language, ows_ui::texts::learned(language, NAMES))
}

/// `sheetRead` and `sheet.read` as words.
fn spaced(text: &str) -> String {
    let mut out = String::new();
    let mut small = false;
    for letter in text.chars() {
        if matches!(letter, '.' | '_' | '-') {
            out.push(' ');
        } else {
            if small && letter.is_ascii_uppercase() {
                out.push(' ');
            }
            out.push(letter);
        }
        small = letter.is_ascii_lowercase() || letter.is_ascii_digit();
    }
    out
}

fn first_upper(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + letters.as_str()
    })
}

pub fn id_of(function: &str) -> &str {
    function.split(':').next().unwrap_or(function)
}

pub fn module(id: &str, cx: &App) -> SharedString {
    let module = id.split('.').next().unwrap_or(id);
    cx.language()
        .text_if(&format!("flows.module.{module}"))
        .unwrap_or_else(|| first_upper(module).into())
}

/// The steps with a name of their own; the others have their capability's.
pub fn step(function: &str, cx: &App) -> SharedString {
    let id = id_of(function);
    let own = match id {
        "chat.flowmessage.send" => "flows.chatMessage.send",
        "automation.decision.ask" => "flows.step.ask",
        "automation.time.until" => "flows.step.waitUntil",
        "automation.table.find" => "flows.step.findRecords",
        "office.range.append" => "flows.step.addRecord",
        "automation.agent.send" => "flows.step.sendToAgent",
        "copilot.agent.step" => "flows.step.askMyAgent",
        _ => "",
    };
    if !own.is_empty() {
        return cx.text(own);
    }
    let language = cx.language();
    if let Some(step) = id.strip_prefix("automation.ai.") {
        return cx.text(&format!("flows.ai.{step}"));
    }
    language
        .text_if(&format!("flows.capability.{id}"))
        .unwrap_or_else(|| {
            let parts: Vec<_> = id.split('.').collect();
            let verb = parts.last().copied().unwrap_or_default();
            let noun = parts[1.min(parts.len())..parts.len().saturating_sub(1)].join(" ");
            format!("{} {}", first_upper(&spaced(verb)), spaced(&noun))
                .trim()
                .to_owned()
                .into()
        })
}

/// The name of an event that has one in the person's language.
fn event_named(kind: &str, cx: &App) -> Option<SharedString> {
    match kind {
        "chat.message.created" => Some(cx.text("flows.chat.receives")),
        "identity.platform.ownmention.received" => Some(cx.text("flows.chat.ownMention")),
        _ => cx.language().text_if(&format!("flows.event.{kind}")),
    }
}
/// What an event says of itself, and what of that is for whoever knows the server. Events describe themselves in
/// English only: where the name says in another language what happens, a sentence in that language stands for it.
pub fn event_details(
    kind: &str,
    description: &str,
    cx: &App,
) -> (SharedString, Option<SharedString>) {
    let description = SharedString::from(description.to_owned());
    if cx.language() == Language::English || event_named(kind, cx).is_none() {
        return (description, None);
    }
    (cx.text("flows.panel.eventSummary"), Some(description))
}
pub fn of_event(kind: &str, description: Option<&str>, cx: &App) -> SharedString {
    event_named(kind, cx).unwrap_or_else(|| match description {
        Some(description) if description != kind && !description.is_empty() => description
            .split(". ")
            .next()
            .unwrap_or(description)
            .to_owned()
            .into(),
        _ => spaced(kind).into(),
    })
}

pub fn description(id: &str, english: &str, cx: &App) -> SharedString {
    cx.language()
        .text_if(&format!("flows.actionDescription.{id}"))
        .unwrap_or_else(|| english.to_owned().into())
}

/// Whether a sentence speaks of capabilities by their ids, which is no help to a person.
fn is_technical(text: &str) -> bool {
    text.split(|letter: char| {
        letter.is_whitespace() || matches!(letter, ',' | ';' | '(' | ')' | '"')
    })
    .any(|word| word.trim_end_matches('.').matches('.').count() >= 2)
}

/// What a step does, in one line.
pub fn hint(id: &str, english: &str, effect: &str, cx: &App) -> SharedString {
    if let Some(step) = id.strip_prefix("automation.ai.") {
        return cx.text(&format!("flows.ai.{step}Line"));
    }
    if let Some(line) = cx.language().text_if(&format!("flows.actionHint.{id}")) {
        return line;
    }
    let whole = description(id, english, cx);
    let end = whole
        .find('\u{3002}')
        .map(|at| at + '\u{3002}'.len_utf8())
        .or_else(|| whole.find(". ").map(|at| at + 1))
        .unwrap_or(whole.len());
    if is_technical(&whole[..end]) || whole == id {
        return cx.text(&format!("flows.add.effect.{effect}"));
    }
    whole[..end].to_owned().into()
}

/// Why a step cannot be used here.
pub fn unavailable(state: &str, reason: Option<&str>, cx: &App) -> SharedString {
    match reason {
        Some(reason) if cx.language() == Language::English && !is_technical(reason) => {
            reason.to_owned().into()
        }
        _ => cx.text(&format!("flows.add.{state}")),
    }
}

/// The words of an input by its path, `chat.message.send.text`: `label`, `hint`, `itemHint` or `option.<value>`. An
/// input of an outside service or of the person's own has no path and keeps its own words.
pub fn of_input(path: Option<&str>, part: &str, own: &str, cx: &App) -> SharedString {
    let Some(path) = path else {
        return own.to_owned().into();
    };
    let language = cx.language();
    language
        .text_if(&format!("flows.actionInput.{path}.{part}"))
        .or_else(|| match part {
            "label" => language.text_if(&format!("flows.actionInput.label.{own}")),
            _ if part.starts_with("option.") => {
                language.text_if(&format!("flows.actionInput.{part}"))
            }
            _ => None,
        })
        .unwrap_or_else(|| own.to_owned().into())
}

pub fn label(path: Option<&str>, key: &str, cx: &App) -> SharedString {
    let name = of_input(path, "label", key, cx);
    if path.is_none() || name != key {
        return name;
    }
    let words: Vec<_> = spaced(key)
        .split(' ')
        .map(|word| match word.to_ascii_lowercase().as_str() {
            "id" => "ID".to_owned(),
            "ids" => "IDs".to_owned(),
            _ => word.to_owned(),
        })
        .collect();
    first_upper(&words.join(" ")).into()
}

pub fn option(path: Option<&str>, option: &Value, cx: &App) -> SharedString {
    let own = match option {
        Value::Null => return cx.text("flows.panel.resetValue"),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if path.is_some_and(|path| path.ends_with(".fields.entry.type"))
        && matches!(own.as_str(), "string" | "number" | "boolean" | "date")
    {
        return cx.text(&format!("flows.type.{own}"));
    }
    of_input(path, &format!("option.{own}"), &own, cx)
}

/// A variable's chip: "Extract › amount".
pub fn chip(reference: &Reference, cx: &App) -> SharedString {
    let words = |part: &Part| match part {
        Part::Name(name) => name.clone(),
        Part::At(at) => at.to_string(),
    };
    let path = &reference.path;
    match reference.variable.as_str() {
        "context" => {
            if let [step, Part::Name(field)] = &path[..]
                && field == "text"
            {
                return cx.text_with("flows.chip.stepText", &[("step", words(step).into())]);
            }
            path.iter()
                .map(words)
                .collect::<Vec<_>>()
                .join(" \u{203a} ")
        }
        "workflow" if path.first() == Some(&Part::from("input")) => {
            let rest = path[1..]
                .iter()
                .filter(|part| **part != Part::At(0) && **part != Part::from("data"));
            let start = cx.text("flows.chip.starter").to_string();
            std::iter::once(start)
                .chain(rest.map(words))
                .collect::<Vec<_>>()
                .join(" \u{203a} ")
        }
        variable => std::iter::once(variable.to_owned())
            .chain(path.iter().map(words))
            .collect::<Vec<_>>()
            .join(" \u{203a} "),
    }
    .into()
}

/// The choices a schema allows, with nothing as one of them where it does.
pub fn choices(schema: &Value) -> Option<Vec<Value>> {
    if let Some(choices) = schema["enum"].as_array() {
        return Some(choices.clone());
    }
    if let Some(only) = schema.get("const") {
        return Some(vec![only.clone()]);
    }
    let variants = schema["anyOf"].as_array().or(schema["oneOf"].as_array())?;
    if variants.len() != 2 || !variants.iter().any(|variant| variant["type"] == "null") {
        return None;
    }
    let mut choices = variants
        .iter()
        .find_map(|variant| variant["enum"].as_array())?
        .clone();
    choices.push(Value::Null);
    Some(choices)
}

/// A value on one line of a card.
pub fn value(value: &Value, path: Option<&str>, schema: &Value, cx: &App) -> String {
    if path.is_some() && choices(schema).is_some_and(|choices| choices.contains(value)) {
        return option(path, value, cx).into();
    }
    if let Some(pieces) = pieces(value) {
        return pieces
            .iter()
            .map(|piece| match piece {
                Piece::Words(words) => words.clone(),
                Piece::Variable(reference) => format!("[{}]", chip(reference, cx)),
            })
            .collect();
    }
    match value {
        Value::Null => String::new(),
        Value::Bool(yes) => cx
            .text(if *yes {
                "flows.panel.yes"
            } else {
                "flows.panel.no"
            })
            .into(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| self::value(item, path, &schema["items"], cx))
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| {
                let inner = path.map(|path| format!("{path}.{key}"));
                let field = &schema["properties"][key];
                let known = inner.as_deref().filter(|_| field.is_object());
                let line = self::value(value, known, field, cx);
                let name = of_input(known, "label", key, cx).to_string();
                cx.text_with(
                    "flows.panel.inputSummary",
                    &[("label", name.into()), ("value", line.into())],
                )
                .to_string()
            })
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    }
}

/// When something was, as the page's lists have it: the time today, and the date before that.
pub fn when(ms: i64, cx: &App) -> String {
    let clock = cx.clock();
    if clock.at(ms).date() == clock.now().date() {
        clock.time(ms)
    } else {
        clock.date(ms)
    }
}

/// "1 day 2 hours".
pub fn length(value: &Value, cx: &App) -> String {
    let Some(length) = Length::of(value) else {
        return value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned);
    };
    let seconds = length.seconds.round() as i64;
    let parts = [
        ("flows.duration.days", length.days),
        ("flows.duration.hours", seconds / 3600),
        ("flows.duration.minutes", seconds % 3600 / 60),
        ("flows.duration.seconds", seconds % 60),
    ];
    let said: Vec<_> = parts
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(id, count)| cx.text_with(id, &[("count", (*count).into())]).to_string())
        .collect();
    if said.is_empty() {
        cx.text_with("flows.duration.seconds", &[("count", 0i64.into())])
            .into()
    } else {
        said.join(" ")
    }
}

/// When a flow on a schedule starts, and in which zone.
pub fn schedule(definition: &Value, cx: &App) -> String {
    let schedule = &definition["schedule"];
    let every = |id: &str, value: &Value| {
        cx.text_with(id, &[("duration", length(value, cx).into())])
            .to_string()
    };
    let rule = if let Some(value) = schedule.get("every") {
        every("flows.starter.every", value)
    } else if let Some(value) = schedule.get("after") {
        every("flows.starter.after", value)
    } else {
        schedule["cron"].as_str().unwrap_or_default().to_owned()
    };
    let zone = definition
        .pointer("/document/metadata/schedule/timeZone")
        .and_then(Value::as_str)
        .map_or_else(
            || cx.text("flows.starter.scheduleOwnZone").to_string(),
            str::to_owned,
        );
    format!("{rule} \u{b7} {zone}")
}

/// What starts a flow, in a line.
pub fn starter(definition: &Value, description: Option<&str>, cx: &App) -> String {
    let start = Start::of(definition);
    let label = cx.text(start.label()).to_string();
    match start {
        Start::Timed => format!("{label} \u{b7} {}", schedule(definition, cx)),
        Start::Event => event(definition)
            .filter(|kind| !kind.is_empty())
            .map_or(label, |kind| of_event(kind, description, cx).into()),
        _ => label,
    }
}

/// The same without the times, which the card of the chart says in a line of its own.
pub fn starter_title(definition: &Value, description: Option<&str>, cx: &App) -> SharedString {
    match Start::of(definition) {
        Start::Timed => cx.text(Start::Timed.label()),
        _ => starter(definition, description, cx).into(),
    }
}

/// The values a flow asks for, by name: what one is called stands in place of where it comes from.
pub fn asked_for(definition: &Value) -> &Value {
    &definition["input"]["schema"]["document"]["properties"]
}

pub fn comparison(condition: &Condition, asked: &Value, cx: &App) -> String {
    let open = || cx.text("flows.condition.incomplete").to_string();
    let Some(left) = condition.left.as_ref().filter(|_| !condition.missing) else {
        return open();
    };
    let field = match left.variable.as_str() {
        "item" if left.path.is_empty() => cx.text("flows.panel.wholeItem"),
        "item" => chip(
            &Reference {
                variable: "context".into(),
                path: left.path.clone(),
            },
            cx,
        ),
        _ => match (left.variable.as_str(), left.path.as_slice()) {
            ("workflow", [Part::Name(input), Part::Name(name)]) if input == "input" => {
                let title = asked[name.as_str()]["title"].as_str();
                let title = title.filter(|title| !title.is_empty());
                title.map_or_else(|| chip(left, cx), |title| title.to_owned().into())
            }
            _ => chip(left, cx),
        },
    };
    let sign = match condition.operator {
        Operator::Is => "=",
        Operator::IsNot => "\u{2260}",
        Operator::AtLeast => "\u{2265}",
        Operator::AtMost => "\u{2264}",
        Operator::More => ">",
        Operator::Less => "<",
        Operator::Contains => &cx.text("flows.operator.contains"),
        Operator::Empty => return format!("{field} {}", cx.text("flows.operator.empty")),
    };
    let right = match condition.right.as_str() {
        text if condition.quoted => json!(text).to_string(),
        "true" => cx.text("flows.panel.yes").into(),
        "false" => cx.text("flows.panel.no").into(),
        text => text.to_owned(),
    };
    format!("{field} {sign} {right}")
}

fn group(rules: &Rules, asked: &Value, cx: &App) -> String {
    let join = cx.text(match rules.join {
        Join::All => "flows.condition.and",
        Join::Any => "flows.condition.or",
    });
    rules
        .rows
        .iter()
        .map(|row| match row {
            Row::One(condition) => comparison(condition, asked, cx),
            Row::Group(rules) => format!("({})", group(rules, asked, cx)),
        })
        .collect::<Vec<_>>()
        .join(&format!(" {join} "))
}

/// A condition in words, or the expression it is.
pub fn condition(when: &str, asked: &Value, cx: &App) -> String {
    match rules(when) {
        Some(rules) if rules.always => cx.text("flows.condition.always").into(),
        Some(rules) => group(&rules, asked, cx),
        None => crate::model::expression::body(when).to_owned(),
    }
}

/// What the apps are told apart by where there are many, by their modules as on the page: these no language changes.
pub fn app_group(module: &str) -> &'static str {
    match module {
        "mail" | "outbound" | "chat" | "calendar" | "contacts" | "notifications" => {
            "flows.groups.communication"
        }
        "drive" | "files" | "office" | "exchange" | "sites" | "forms" | "nextcloud" | "media" => {
            "flows.groups.files"
        }
        "meet" | "rtc" | "minutes" | "recording" | "transcription" | "translation" => {
            "flows.groups.meetings"
        }
        "automation" | "projects" | "approvals" | "decisions" | "todos" | "workbench" => {
            "flows.groups.work"
        }
        "copilot" | "knowledge" | "models" | "agent" | "agents" | "skills" | "identity" => {
            "flows.groups.ai"
        }
        "workspace" | "organization" | "admin" | "authorization" | "region" | "localization"
        | "security" => "flows.groups.workspace",
        _ => "flows.groups.other",
    }
}

/// The page's icon for a capability or an event: the mark of the app it belongs to, or a bolt where it is of none.
pub fn icon(id: &str) -> &'static str {
    icon_of(id, None)
}
/// The same where the step itself, or what the flow listens for, says which kind of file it makes.
fn icon_of(id: &str, made: Option<&str>) -> &'static str {
    let mut parts = id.split('.');
    let module = parts.next().unwrap_or_default();
    let noun = parts.next();
    match module {
        _ if id == AGENT_STEP || id.starts_with("automation.ai.") => "app-agent-color",
        _ if id == ASK => "back_hand",
        _ if id == WAIT_UNTIL => "schedule",
        "automation" => "app-flows",
        "copilot" | "agent" | "agents" | "identity" => "app-agent-color",
        "chat" | "mail" | "calendar" | "contacts" | "todos" | "drive" | "files" | "meet"
        | "projects" | "approvals" | "sites" | "forms" | "notifications" | "admin" | "security" => {
            app_symbol(module)
        }
        "localization" => "app-settings",
        "models" => "app-my-learning",
        "media" => "app-media",
        "office" => match noun {
            None => "description-fill",
            Some("document") => made.map_or("bolt", of_office),
            Some(noun) => of_office(noun),
        },
        _ => "bolt",
    }
}

/// The mark of the office app a file of a kind opens in.
fn of_office(kind: &str) -> &'static str {
    match kind {
        "doc" => "description-fill",
        "sheet" | "range" => "app-sheets",
        "base" => "app-tables",
        "slide" | "presentation" => "app-slides",
        "board" => "app-whiteboard",
        "smartdoc" => "app-smartdoc",
        _ => "bolt",
    }
}

pub fn starter_icon(definition: &Value) -> &'static str {
    match Start::of(definition) {
        Start::Agent => "app-agent-color",
        Start::Webhook => "language",
        Start::Timed => "schedule",
        Start::Event => {
            let made = definition["schedule"]["on"]["one"]["with"]["data"]["kind"].as_str();
            match event(definition).map_or("bolt", |kind| icon_of(kind, made)) {
                "bolt" => "notifications",
                app => app,
            }
        }
        Start::ByHand => "play_arrow",
    }
}

pub fn node_icon(node: &Node) -> &'static str {
    match &node.kind {
        Kind::Call(function) => icon_of(id_of(function), node.task["with"]["kind"].as_str()),
        Kind::Branch(..) => "call_split",
        Kind::Loop(_) | Kind::Group(_) => "repeat",
        Kind::Wait => "schedule",
        Kind::Listen(_) => "notifications",
        Kind::Try(..) => "admin_panel_settings",
        Kind::Set if Filter::of(&node.task).is_some() => "call_split",
        Kind::Set => "play_arrow",
        Kind::Raise | Kind::Unknown(_) => "error",
    }
}

/// The same where a step stands among others, and at the head of its panel: a switch without a chart of its own is a
/// choice there too.
pub fn node_mark(node: &Node) -> &'static str {
    match node.kind {
        Kind::Unknown("switch") => "call_split",
        _ => node_icon(node),
    }
}

/// Whether a mark is that of an app, and no sign of what a step does.
pub fn is_app(icon: &str) -> bool {
    icon.starts_with("app-") || icon == "description-fill"
}
/// The office apps have a name of their own each; every other step is of its module's app.
fn app_named(icon: &str, id: &str, cx: &App) -> SharedString {
    let office = match icon {
        "description-fill" => "doc",
        "app-sheets" => "sheet",
        "app-tables" => "base",
        "app-slides" => "slide",
        "app-whiteboard" => "board",
        "app-smartdoc" => "smartdoc",
        _ => return module(id, cx),
    };
    cx.text(&format!("flows.office.{office}"))
}
/// The app a step is of. What a flow does by itself is of none.
pub fn node_app(node: &Node, cx: &App) -> Option<SharedString> {
    let Kind::Call(function) = &node.kind else {
        return None;
    };
    match id_of(function) {
        ASK => None,
        id if id.starts_with("automation.ai.") => Some(cx.text("flows.ai.group")),
        id => Some(app_named(node_icon(node), id, cx)),
    }
}
/// The app whose event starts a flow, where it is one of the workspace's.
pub fn starter_app(definition: &Value, cx: &App) -> Option<SharedString> {
    let icon = starter_icon(definition);
    is_app(icon).then(|| app_named(icon, event(definition).unwrap_or_default(), cx))
}

pub fn node_title(node: &Node, cx: &App) -> SharedString {
    if matches!(
        node.capability(),
        Some("automation.connection.read" | "automation.connection.write")
    ) && let Some(name) = node.task["with"]["operation"]
        .as_str()
        .filter(|name| !name.starts_with("${"))
    {
        return name.to_owned().into();
    }
    cx.text(match &node.kind {
        Kind::Call(function) => return step(function, cx),
        Kind::Group(_) | Kind::Unknown(_) => return node.name.clone().into(),
        Kind::Branch(..) => "flows.step.checkIf",
        Kind::Loop(_) => "flows.step.forEach",
        Kind::Wait => "flows.step.wait",
        Kind::Listen(_) => "flows.step.listen",
        Kind::Try(..) => "flows.step.try",
        Kind::Set if Filter::of(&node.task).is_some() => "flows.step.filter",
        Kind::Set => "flows.step.set",
        Kind::Raise => "flows.step.raise",
    })
}

/// What a path of the choice a flow ends with is taken for: in short where that is known, or as it is written.
pub fn end_title(end: &End, cx: &App) -> SharedString {
    match (&end.approval, end.when) {
        (Some(approval), _) => approval.conditions.join(" \u{2227} ").into(),
        (None, Some(when)) => when.to_owned().into(),
        (None, None) => cx.text("flows.condition.fallback"),
    }
}
/// What becomes of it: who approves, one stage after the other, or the step it leads to.
pub fn end_summary(end: &End, cx: &App) -> SharedString {
    if end.review {
        return cx.text("flows.paths.review");
    }
    let Some(approval) = &end.approval else {
        return end.target.name.clone().into();
    };
    let stages = approval.stages.iter().map(|stage| match stage {
        Stage::Any => cx.text("flows.paths.any"),
        Stage::All(None) => cx.text("flows.paths.all"),
        Stage::All(Some(count)) => {
            cx.text_with("flows.paths.parallel", &[("count", (*count).into())])
        }
    });
    stages.collect::<Vec<_>>().join(" \u{2192} ").into()
}

/// The icons of a flow: what starts it, and its steps in their order.
pub fn marks(definition: &Value) -> Vec<&'static str> {
    let nodes = crate::model::tree::read(definition);
    let mut marks = vec![starter_icon(definition)];
    marks.extend(crate::model::tree::walk(&nodes).into_iter().map(node_mark));
    marks
}

/// What a failed step means for the person, by its code.
pub fn failure(code: &str, detail: Option<&str>, actor: &str, cx: &App) -> SharedString {
    match detail {
        Some("skill_off") => return cx.text("flows.skills.reselect"),
        Some("skills_unavailable") => return cx.text("flows.skills.remove"),
        _ => {}
    }
    let id = format!("flows.hint.{code}");
    let id = if cx.language().has(&id) {
        id
    } else {
        "flows.hint.other".to_owned()
    };
    cx.text_with(&id, &[("name", actor.into())])
}

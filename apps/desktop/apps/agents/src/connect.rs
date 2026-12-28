//! Connecting an assistant or a program: the workspace's address for assistants, and the lines for a terminal.
//! Signing in and allowing happen where the assistant opens the workspace, in the browser.

use crate::draw::subject;
use gpui::{App, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window, div, px};
use gpui_component::ActiveTheme;
use ows_ui::{
    Named, Paints, Route, Words, Workspace,
    board::{Board, Body, Reading, Sheet, press, reading},
    cards::copied,
    command, open,
    parts::{bare, column, glyph, pointed, quiet, row},
    radio::Radio,
};
use serde_json::{Value, json};

/// `routes.mcp` of platform/core/src/api.ts.
const ADDRESS: &str = "/workspace-api/mcp";
const TOOLS: [(&str, &str); 2] = [
    ("core", "agents.connect.toolsCore"),
    ("all", "agents.connect.toolsAll"),
];

pub struct Connect {
    tools: &'static str,
    /// What the assistants people have are told is shown.
    examples: bool,
}
impl Default for Connect {
    fn default() -> Self {
        Self {
            tools: TOOLS[0].0,
            examples: false,
        }
    }
}

/// Whether the workspace has accounts, as the page tells it: without them nobody signs in.
fn has_accounts(session: &Value) -> bool {
    let methods = session["methods"].as_array();
    methods.is_some_and(|methods| {
        let signs_in = |method: &Value| method["id"] == "account" || method["start"].is_string();
        methods.iter().any(signs_in)
    })
}

impl Sheet for Connect {
    type Read = bool;

    fn read(&self, _: &Route, _: &App) -> Reading<bool> {
        reading(|api| {
            let session = api.get::<Value>("/workspace-api/session")?;
            Ok(has_accounts(&session))
        })
    }
    fn title(&self, _: Option<&bool>, cx: &App) -> SharedString {
        cx.text("agents.connect.title")
    }
    fn lead(&self, cx: &App) -> Option<SharedString> {
        Some(cx.text("agents.connect.lead"))
    }

    fn draw(
        board: &Board<Self>,
        accounts: &bool,
        _: &mut Window,
        cx: &mut Context<Board<Self>>,
    ) -> Body {
        let workspace = Workspace::of(cx);
        let origin = workspace.api.address().to_string();
        let origin = origin.trim_end_matches('/').to_owned();
        let administers = workspace.me.administers();
        let asked = match board.sheet.tools {
            "core" => String::new(),
            tools => format!("?toolsets={tools}"),
        };
        let address = format!("{origin}{ADDRESS}{asked}");
        let reach = column()
            .w_full()
            .gap(px(8.))
            .child(over("agents.connect.address", cx))
            .child(copied("address", address.clone(), cx))
            .child(over("agents.connect.tools", cx).pt(px(8.)))
            .child(tools(board.sheet.tools, cx))
            .child(quiet(cx.text("agents.connect.toolAccess"), cx))
            .child(examples(board.sheet.examples, &address, cx));

        let signs = if *accounts {
            "signInAccounts"
        } else {
            "signInLocal"
        };
        let mut sign_in = column()
            .w_full()
            .gap(px(8.))
            .child(over("agents.connect.signIn", cx))
            .child(cx.text(&format!("agents.connect.{signs}")));
        if *accounts {
            let scopes = [
                ("read", "agents.scopeCanRead"),
                ("write", "agents.scopeCanWrite"),
            ];
            let administers = administers.then_some(("administer", "agents.scopeCanAdminister"));
            sign_in = sign_in.children(scopes.into_iter().chain(administers).map(|(scope, id)| {
                let word = row().flex_none().w(px(112.)).child(
                    div()
                        .px(px(8.))
                        .py(px(1.))
                        .rounded(px(4.))
                        .bg(cx.paint().surface_container)
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(13.))
                        .child(scope),
                );
                row().gap(px(12.)).child(word).child(cx.text(id))
            }));
        }
        let mcp = subject(
            "link",
            cx.text("agents.connect.mcpTitle"),
            cx.text("agents.connect.mcpLead"),
            vec![reach.into_any_element(), sign_in.into_any_element()],
            cx,
        );

        let brought = command::is_brought(cx);
        let ows = if brought { "ows" } else { "pnpm cli" };
        let install = column()
            .w_full()
            .gap(px(8.))
            .child(over("agents.connect.install", cx))
            .child(if brought {
                quiet(cx.text("agents.own.command"), cx)
            } else {
                quiet(cx.text("agents.connect.installLater"), cx)
            })
            .children(brought.then(|| {
                let turn = press("computer", "agents.own.commandOpen", cx);
                let computer = Route::of(["settings", "computer"]);
                row().child(turn.on_click(move |_, window, cx| open(computer.clone(), window, cx)))
            }));
        let skills = format!("{ows} skills get core");
        let (install, skills) = if *accounts {
            let login = format!("{ows} login --server {origin} --scope read");
            let install = install
                .child(copied("login", login, cx))
                .child(cx.text("agents.connect.deviceCode"));
            (install, skills)
        } else if brought {
            let told = if cfg!(windows) {
                format!("$env:WORKSPACE_SERVER = '{origin}'")
            } else {
                format!("export WORKSPACE_SERVER='{origin}'")
            };
            let install = install
                .child(cx.text("agents.own.commandLocal"))
                .child(copied("login", told, cx));
            (install, skills)
        } else {
            let install = install.child(cx.text("agents.connect.localCli"));
            (install, format!("WORKSPACE_SERVER={origin} {skills}"))
        };
        let learned = column()
            .w_full()
            .gap(px(8.))
            .child(over("agents.connect.skills", cx))
            .child(cx.text("agents.connect.skillsLead"))
            .child(copied("skills", skills, cx));
        let program = subject(
            "keyboard",
            cx.text("agents.connect.cliTitle"),
            cx.text("agents.connect.cliLead"),
            vec![install.into_any_element(), learned.into_any_element()],
            cx,
        );

        let access = press("access", "agents.connect.agentsOpen", cx)
            .on_click(|_, window, cx| open(Route::of(["agents"]), window, cx));
        let access = accounts.then(|| row().child(access).into_any_element());
        let lead = if *accounts {
            "agents.connect.agentsLead"
        } else {
            "agents.connect.noTokens"
        };
        let may = subject(
            "key",
            cx.text("agents.connect.agentsTitle"),
            cx.text(lead),
            access.into_iter().collect(),
            cx,
        );
        Body::Parts(vec![
            mcp.relative().named("mcp").into_any_element(),
            program.relative().named("program").into_any_element(),
            may.relative().named("may").into_any_element(),
        ])
    }
}

/// What a part of a card is about.
fn over(id: &str, cx: &App) -> Div {
    div().font_weight(ows_ui::MEDIUM).child(cx.text(id))
}

/// Which tools the address lists.
fn tools(chosen: &str, cx: &mut Context<Board<Connect>>) -> Div {
    let one = |(tools, id): (&'static str, &str)| {
        let mark = Radio::new(tools)
            .checked(chosen == tools)
            .label(cx.text(id))
            .on_click(cx.listener(move |board, _, _, cx| {
                board.sheet.tools = tools;
                cx.notify();
            }));
        pointed(mark, format!("tools {tools}"))
    };
    row()
        .flex_wrap()
        .gap_x(px(24.))
        .gap_y(px(8.))
        .py(px(4.))
        .children(TOOLS.map(one))
}

/// What some assistants are told, for whoever asks for it.
fn examples(shown: bool, address: &str, cx: &mut Context<Board<Connect>>) -> Div {
    let icon = if shown {
        "keyboard_arrow_up"
    } else {
        "keyboard_arrow_down"
    };
    let turn = press("examples", "agents.connect.clientExamples", cx)
        .icon(glyph(icon))
        .on_click(cx.listener(|board, _, _, cx| {
            board.sheet.examples = !board.sheet.examples;
            cx.notify();
        }));
    let editor = json!({ "servers": { "workspace": { "type": "http", "url": address } } });
    let editor = serde_json::to_string_pretty(&editor).unwrap_or_default();
    let terminal = format!("claude mcp add --transport http workspace '{address}'");
    let all = shown.then(|| {
        column()
            .w_full()
            .gap(px(8.))
            .child(over("agents.connect.vscode", cx))
            .child(copied("editor", editor, cx))
            .child(over("agents.connect.claudeCode", cx).pt(px(4.)))
            .child(copied("terminal", terminal, cx))
    });
    column()
        .w_full()
        .gap(px(8.))
        .child(row().ml(px(-8.)).child(bare(turn, cx)))
        .children(all)
}

//! The accounts and services flows may use: the person's own, those shared with them, those they could connect, and the
//! data nodes the organization published. What only an administrator does stands in Admin.

pub mod data;
mod server;

use crate::{
    draw::{none_yet, place, typed},
    words,
};
use data::Data;
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, Image, ImageFormat,
    IntoElement, Render, SharedString, Subscription, Task, Window, div, img, prelude::*, px,
};
use gpui_component::{WindowExt, button::ButtonVariants, input::InputState};
use ows_api::automation::{
    ConnectionList, ConnectionListInput, ConnectorCheck, ConnectorCheckInput, ConnectorConnect,
    ConnectorConnectInput, ConnectorDelete, ConnectorDeleteInput, ConnectorDisconnect,
    ConnectorDisconnectInput, ConnectorList, ConnectorListInput, ConnectorListOutput, DatanodeList,
    DatanodeListInput, connection_list::Connection, connector_list::Connector, datanode_list::Node,
};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, SettingsPart, Sides, Words, open, open_link,
    parts::{
        Ask, Worded, bare, button, chip, column, confirm, failed, field, large, quiet, row,
        small_button, toast_problem, waiting_rows,
    },
    pieces::{page, tab, tabs},
};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
    time::Duration,
};

const TABS: [&str; 4] = ["mine", "shared", "catalog", "nodes"];
/// In place of a tab, over a flow: every service with its accounts, the person's own and the organization's.
const ALL: &str = "";
/// Personal settings show all offered services and personal data together, without Studio's tabs.
const SETTINGS: &str = "settings";

pub fn settings() -> SettingsPart {
    SettingsPart {
        id: "connections",
        name: "flows.connectors.title",
        icon: "link",
        module: "automation",
        view: |_, cx| cx.new(|cx| Connections::new(SETTINGS, cx)).into(),
    }
}

/// The list of services was read, also after something was done with one.
pub struct Listed;
impl EventEmitter<Listed> for Connections {}

/// Shows the accounts in a dialog, for a step that needs one: the person stays with their flow.
pub fn manage(window: &mut Window, cx: &mut App) -> Entity<Connections> {
    let view = cx.new(|cx| Connections::new(ALL, cx));
    let shown = view.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let close = bare(button("close-accounts"), cx)
            .label(cx.text("flows.connectors.close"))
            .on_click(|_, window, cx| window.close_dialog(cx));
        ows_ui::parts::framed(dialog, cx.text("flows.connectors.title"), 672.)
            .child(shown.clone())
            .child(row().justify_to_end().child(close.named("close-accounts")))
    });
    view
}
/// The tab an address names; the person's own otherwise.
pub fn known(name: &str) -> &'static str {
    let tab = TABS.into_iter().find(|tab| *tab == name);
    tab.unwrap_or("mine")
}

/// How long the page looks whether a sign-in that goes on in the browser has ended.
const SIGN_IN: Duration = Duration::from_secs(600);

pub struct Connections {
    tab: &'static str,
    listed: Loaded<ConnectorListOutput>,
    services: Loaded<Vec<Connection>>,
    nodes: Loaded<Vec<Node>>,
    /// The person's own databases and services, which stand under their accounts.
    data: Option<Entity<Data>>,
    checked: HashMap<String, SharedString>,
    busy: Option<String>,
    /// The connector that is signed in to in the browser now.
    signing_in: Option<(String, Task<()>)>,
    _changed: Subscription,
}

impl Connections {
    pub fn new(tab: &'static str, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            tab,
            listed: Loaded::Waiting,
            services: Loaded::Waiting,
            nodes: Loaded::Waiting,
            data: matches!(tab, "mine" | SETTINGS).then(|| cx.new(Data::new)),
            checked: HashMap::new(),
            busy: None,
            signing_in: None,
            _changed: cx.follow(&["automation."], Self::read),
        };
        this.read(cx);
        this
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        if self.tab != "nodes" {
            cx.read::<ConnectorList>("connectors", ConnectorListInput {}, |this, answer, cx| {
                this.listed.take(answer);
                this.settle(cx);
                cx.emit(Listed);
            });
        }
        if self.tab == "shared" {
            cx.read::<ConnectionList>("services", ConnectionListInput {}, |this, answer, _| {
                this.services.take(answer);
            });
        }
        if matches!(self.tab, "shared" | "nodes") {
            cx.read::<DatanodeList>("nodes", DatanodeListInput {}, |this, answer, _| {
                this.nodes.take(answer.map(|answer| answer.nodes));
            });
        }
    }
    /// Ends the wait for the browser once the service has answered.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let Some((id, _)) = &self.signing_in else {
            return;
        };
        let connectors = self
            .listed
            .ready()
            .into_iter()
            .flat_map(|listed| &listed.connectors);
        let state = connectors
            .filter(|connector| connector.id == *id)
            .find_map(|connector| Some(connector.connection.as_ref()?.state.as_str()));
        if state.is_some_and(|state| state != "pending") {
            self.signing_in = None;
            cx.notify();
        }
    }

    fn connect(&mut self, connector: &Connector, window: &mut Window, cx: &mut Context<Self>) {
        if connector.sign_in == "key" {
            return self.ask_key(connector, window, cx);
        }
        self.authorize(connector.id.clone(), window, cx);
    }
    /// The service asks the person to sign in on its own page, in their browser.
    fn authorize(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let return_to = if self.tab == SETTINGS {
            "/#/connections"
        } else {
            "/#/flows/connections"
        };
        let input = ConnectorConnectInput {
            connector: id.clone(),
            return_to: Some(return_to.into()),
            ..Default::default()
        };
        self.busy = Some(id.clone());
        cx.call_in::<ConnectorConnect>(window, input, move |this, answer, window, cx| {
            this.busy = None;
            match answer {
                Ok(answer) => {
                    if let Some(address) = answer.authorization_url {
                        open_link(&address, window, cx);
                        this.signing_in = Some((id, this.look(cx)));
                    }
                    this.read(cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        });
    }
    fn look(&self, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let pause = Duration::from_secs(2);
            for _ in 0..SIGN_IN.as_secs() / pause.as_secs() {
                cx.background_executor().timer(pause).await;
                if this.update(cx, Self::read).is_err() {
                    return;
                }
            }
            let ended = this.update(cx, |this, cx| {
                this.signing_in = None;
                cx.notify();
            });
            ended.ok();
        })
    }
    fn ask_key(&mut self, connector: &Connector, window: &mut Window, cx: &mut Context<Self>) {
        let key = cx.new(|cx| InputState::new(window, cx).masked(true));
        let title = cx.text_with(
            "flows.connectors.connectTo",
            &[("name", (&connector.name).into())],
        );
        let (lead, label) = (
            cx.text("flows.connectors.keyLead"),
            cx.text("flows.connectors.key"),
        );
        let (id, this, shown) = (connector.id.clone(), cx.entity(), key.clone());
        Ask::new(title, cx.text("flows.connectors.connect")).open(
            move |_, cx| {
                column()
                    .gap(px(12.))
                    .child(quiet(lead.clone(), cx))
                    .child(field(label.clone(), typed("key", &shown, cx), cx))
                    .into_any_element()
            },
            move |window, cx| {
                let key = key.read(cx).value().trim().to_owned();
                if key.is_empty() {
                    return false;
                }
                let input = ConnectorConnectInput {
                    connector: id.clone(),
                    key: Some(key),
                    ..Default::default()
                };
                this.update(cx, |_, cx| {
                    cx.call_in::<ConnectorConnect>(window, input, |this, answer, window, cx| {
                        if let Err(error) = answer {
                            toast_problem(&error, window, cx);
                        }
                        this.read(cx);
                    });
                });
                true
            },
            window,
            cx,
        );
    }
    fn check(
        &mut self,
        connector: String,
        connection: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = Some(connector.clone());
        self.checked.remove(&connector);
        let input = ConnectorCheckInput {
            connector: connector.clone(),
            connection: Some(connection),
        };
        cx.call_in::<ConnectorCheck>(window, input, move |this, answer, window, cx| {
            this.busy = None;
            match answer {
                Ok(answer) => {
                    let at = words::when(answer.checked_at as i64, cx);
                    let given = [("reads", answer.reads.into()), ("at", at.into())];
                    let said = cx.text_with("flows.connectors.checked", &given);
                    this.checked.insert(connector, said);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            this.read(cx);
            cx.notify();
        });
        cx.notify();
    }
    fn disconnect(&mut self, connector: &Connector, window: &mut Window, cx: &mut Context<Self>) {
        let given = [("name", (&connector.name).into())];
        let title = cx.text_with("flows.connectors.disconnectFrom", &given);
        let used = connector
            .connection
            .as_ref()
            .map(|connection| &connection.uses.flows);
        let used: Vec<_> = used
            .into_iter()
            .flatten()
            .map(|flow| flow.name.clone())
            .collect();
        let lead = if used.is_empty() {
            SharedString::default()
        } else {
            format!(
                "{}: {}",
                cx.text("flows.connectors.usedBy"),
                used.join(", ")
            )
            .into()
        };
        let (id, this) = (connector.id.clone(), cx.entity());
        confirm(
            title,
            lead,
            cx.text("flows.connectors.disconnect"),
            true,
            move |window, cx| {
                let input = ConnectorDisconnectInput {
                    connector: id.clone(),
                };
                this.update(cx, |_, cx| {
                    cx.call_in::<ConnectorDisconnect>(window, input, |this, answer, window, cx| {
                        if let Err(error) = answer {
                            toast_problem(&error, window, cx);
                        }
                        this.read(cx);
                    });
                });
            },
            window,
            cx,
        );
    }
    fn remove(&mut self, connector: &Connector, window: &mut Window, cx: &mut Context<Self>) {
        let given = [("name", (&connector.name).into())];
        let title = cx.text_with("flows.connectors.removeServerNamed", &given);
        let (id, this) = (connector.id.clone(), cx.entity());
        let (lead, action) = (
            cx.text("flows.connectors.removeLead"),
            cx.text("flows.connectors.removeServer"),
        );
        confirm(
            title,
            lead,
            action,
            true,
            move |window, cx| {
                let input = ConnectorDeleteInput { id: id.clone() };
                this.update(cx, |_, cx| {
                    cx.call_in::<ConnectorDelete>(window, input, |this, answer, window, cx| {
                        if let Err(error) = answer {
                            toast_problem(&error, window, cx);
                        }
                        this.read(cx);
                    });
                });
            },
            window,
            cx,
        );
    }

    fn actions(&self, connector: &Connector, cx: &mut Context<Self>) -> Div {
        let id = connector.id.clone();
        let own = connector
            .connection
            .as_ref()
            .filter(|_| self.tab != "shared");
        let state = own.map(|connection| connection.state.as_str());
        let is_server = connector.enabled && connector.kind == "mcp";
        let busy = self.busy.as_ref() == Some(&id);
        let mut actions = acts(cx);
        if self.tab != "shared" {
            if is_server
                && (state == Some("connected") || connector.sign_in == "none" && state.is_none())
            {
                let connection = own.map_or_else(|| id.clone(), |connection| connection.id.clone());
                let of = id.clone();
                actions = actions.child(
                    small_button(SharedString::from(format!("check {id}")))
                        .ghost()
                        .loading(busy)
                        .worded(cx.text("flows.connectors.checkConnection"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.check(of.clone(), connection.clone(), window, cx);
                        }))
                        .named(format!("check {}", connector.name)),
                );
            }
            if connector.enabled && connector.sign_in != "none" && state != Some("off") {
                let again = matches!(state, Some("connected" | "lapsed"));
                let words = if again {
                    "flows.connectors.signInAgain"
                } else {
                    "flows.connectors.connect"
                };
                let of = connector.clone();
                actions = actions.child(
                    small_button(SharedString::from(format!("connect {id}")))
                        .ghost()
                        .loading(busy)
                        .worded(cx.text(words))
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.connect(&of, window, cx)),
                        )
                        .named(format!("connect {}", connector.name)),
                );
            }
        }
        if is_server && self.tab != "mine" {
            for link in &connector.organization {
                let (of, connection) = (id.clone(), link.id.clone());
                let given = [("name", (&link.name).into())];
                actions = actions.child(
                    small_button(SharedString::from(format!("check {}", link.id)))
                        .ghost()
                        .loading(busy)
                        .worded(cx.text_with("flows.connectors.checkNamed", &given))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.check(of.clone(), connection.clone(), window, cx);
                        }))
                        .named(format!("check {}", link.name)),
                );
            }
        }
        if own.is_some() {
            let of = connector.clone();
            actions = actions.child(
                small_button(SharedString::from(format!("disconnect {id}")))
                    .ghost()
                    .worded(cx.text("flows.connectors.disconnect"))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.disconnect(&of, window, cx)),
                    )
                    .named(format!("disconnect {}", connector.name)),
            );
        }
        if connector.own && self.tab != "shared" {
            let of = connector.clone();
            actions = actions.child(
                small_button(SharedString::from(format!("remove {id}")))
                    .ghost()
                    .worded(cx.text("flows.connectors.removeServer"))
                    .on_click(cx.listener(move |this, _, window, cx| this.remove(&of, window, cx)))
                    .named(format!("remove {}", connector.name)),
            );
        }
        actions
    }

    fn connector(&self, connector: &Connector, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let own = connector
            .connection
            .as_ref()
            .filter(|_| self.tab != "shared");
        let shared = connector.organization.iter().map(|link| link.name.clone());
        let shared: Vec<_> = shared.filter(|_| self.tab != "mine").collect();
        let state = match own {
            _ if !connector.enabled => cx.text("flows.connectors.serverOff"),
            Some(connection) => cx.text(&format!("flows.connectors.state.{}", connection.state)),
            None if !connector.organization.is_empty() => cx.text("flows.connectors.orgReady"),
            None if connector.sign_in == "none" => cx.text("flows.connectors.signInKind.none"),
            None => cx.text("flows.connectors.notConnected"),
        };
        let bad = !connector.enabled
            || own.is_some_and(|connection| {
                matches!(connection.state.as_str(), "lapsed" | "refused" | "off")
            });
        let mut said = state.to_string();
        if let Some(account) = own.and_then(|connection| connection.account.as_ref()) {
            said = format!("{said} \u{b7} {account}");
        }
        if connector.own && self.tab != "shared" {
            said = format!("{said} \u{b7} {}", cx.text("flows.connectors.ownServer"));
        }
        let mark = connector.provider_id.as_deref();
        let mark = mark.and_then(|id| provider_mark(id, 28.));
        let head = heading(
            mark.unwrap_or_else(|| front_icon("link", cx)),
            connector.name.clone().into(),
        )
        .children(connector.description.clone().map(|text| quiet(text, cx)))
        .child(
            div()
                .text_color(paint.on_surface_variant)
                .when(bad, |line| line.text_color(paint.error))
                .says(said),
        );
        let reason = own.and_then(|connection| connection.reason.clone());
        let operations = connector.operations.iter().map(|operation| {
            let (words, ground, ink) = if operation.reads {
                (
                    "flows.connectors.reads",
                    paint.surface_container_high,
                    paint.on_surface_variant,
                )
            } else {
                (
                    "flows.connectors.writes",
                    paint.warning_container,
                    paint.on_warning_container,
                )
            };
            let name = operation.title.clone();
            let name = name.unwrap_or_else(|| operation.name.clone());
            row()
                .gap(px(6.))
                .child(div().font_family("Menlo").text_size(px(12.)).says(name))
                .child(chip(cx.text(words), ground, ink))
        });
        let part = |id: &str| {
            let title = div().font_weight(ows_ui::MEDIUM).says(cx.text(id));
            band(cx).child(title)
        };
        let operations =
            part("flows.connectors.operations").child(if connector.operations.is_empty() {
                div().says(cx.text("flows.connectors.noOperations"))
            } else {
                row().flex_wrap().gap(px(8.)).children(operations)
            });
        let uses = own.map(|connection| {
            let flows = connection.uses.flows.iter();
            let mut names: Vec<_> = flows.map(|flow| flow.name.clone()).collect();
            names.extend(connection.uses.assistant.map(|at| {
                let at = words::when(at as i64, cx);
                cx.text_with("flows.connectors.assistantAt", &[("at", at.into())])
                    .to_string()
            }));
            let names = if names.is_empty() {
                cx.text("flows.connectors.notUsed").to_string()
            } else {
                names.join(", ")
            };
            part("flows.connectors.usedBy").says(names)
        });
        framed(cx)
            .child(head)
            .children(
                reason.map(|reason| band(cx).text_color(paint.on_surface_variant).says(reason)),
            )
            .child(operations)
            .children(uses)
            .when(!shared.is_empty(), |card| {
                let given = [("names", shared.join(", ").into())];
                let names = cx.text_with("flows.connectors.organizationToo", &given);
                card.child(band(cx).says(names))
            })
            .children(
                self.checked
                    .get(&connector.id)
                    .cloned()
                    .map(|said| band(cx).says(said).named("checked")),
            )
            .child(self.actions(connector, cx))
            .named(format!("connector {}", connector.name))
    }

    /// A service or a data node the organization shares: what it is, and what may be asked of it.
    fn resource(
        &self,
        name: &str,
        line: String,
        about: &str,
        parts: Vec<String>,
        cx: &Context<Self>,
    ) -> Div {
        let head = heading(front_icon("link", cx), name.to_owned().into())
            .child(quiet(line, cx))
            .when(!about.is_empty(), |head| {
                head.child(quiet(about.to_owned(), cx))
            });
        framed(cx)
            .child(head)
            .when(!parts.is_empty(), |card| {
                card.child(band(cx).child(parts.join(" \u{b7} ")))
            })
            .named(format!("resource {name}"))
    }
    fn services(&self, cx: &mut Context<Self>) -> Div {
        let head = section(cx.text("flows.hub.http"));
        let services = match &self.services {
            Loaded::Waiting => return head.child(waiting_rows(2)),
            Loaded::Failed(error) => {
                return head.child(failed(
                    error,
                    cx.listener(|this, _, _, cx| this.read(cx)),
                    cx,
                ));
            }
            Loaded::Ready(services) => services,
        };
        if services.is_empty() {
            return head.child(none_yet(cx.text("flows.panel.noConnections"), cx));
        }
        head.children(services.iter().map(|service| {
            let line = cx.text(if service.needs_approval {
                "flows.panel.connectionApproval"
            } else {
                "flows.hub.http"
            });
            let parts = service
                .operations
                .iter()
                .map(|operation| operation.name.clone());
            let about = service.description.as_deref().unwrap_or_default();
            self.resource(&service.name, line.into(), about, parts.collect(), cx)
        }))
    }
    fn nodes(&self, cx: &mut Context<Self>) -> Div {
        let head = section(cx.text("flows.hub.nodes"));
        let nodes = match &self.nodes {
            Loaded::Waiting => return head.child(waiting_rows(2)),
            Loaded::Failed(error) => {
                return head.child(failed(
                    error,
                    cx.listener(|this, _, _, cx| this.read(cx)),
                    cx,
                ));
            }
            Loaded::Ready(nodes) => nodes,
        };
        if nodes.is_empty() {
            return head.child(none_yet(cx.text("flows.datasync.step.noNodes"), cx));
        }
        head.children(nodes.iter().map(|node| {
            let mode = cx.text(&format!("flows.datasync.accessMode.{}", node.access_mode));
            let line = format!("{mode} \u{b7} v{}", node.current_version);
            let parts = node.parameter_schema.iter();
            let parts = parts.map(|part| part.label.clone().unwrap_or_else(|| part.name.clone()));
            self.resource(&node.name, line, &node.description, parts.collect(), cx)
        }))
    }
}

/// The name of a group of cards.
fn section(title: SharedString) -> Div {
    let title = div()
        .pt(px(8.))
        .text_size(px(18.))
        .line_height(px(24.))
        .font_weight(ows_ui::MEDIUM)
        .says(title);
    column().gap(px(12.)).child(title)
}

/// A card of this page: its head, and under it lines with a rule over each.
fn framed(cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .relative()
        .rounded(px(12.))
        .overflow_hidden()
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
}
/// The head of such a card; what is said under the name comes after.
fn heading(icon: AnyElement, name: SharedString) -> Heading {
    Heading {
        icon,
        said: column().flex_1().min_w_0().child(
            div()
                .pb(px(4.))
                .text_size(px(22.))
                .line_height(px(28.))
                .says(name),
        ),
    }
}
#[derive(IntoElement)]
struct Heading {
    icon: AnyElement,
    said: Div,
}
impl ParentElement for Heading {
    fn extend(&mut self, said: impl IntoIterator<Item = AnyElement>) {
        self.said.extend(said);
    }
}
impl RenderOnce for Heading {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        row()
            .items_start()
            .gap(px(16.))
            .px(px(24.))
            .pt(px(24.))
            .pb(px(16.))
            .child(self.icon)
            .child(self.said)
    }
}
fn front_icon(icon: &str, cx: &App) -> AnyElement {
    let icon = large(icon).size(px(24.)).flex_none();
    icon.text_color(cx.paint().primary).into_any_element()
}
/// A line of such a card.
fn band(cx: &App) -> Div {
    column()
        .relative()
        .gap(px(8.))
        .px(px(24.))
        .py(px(16.))
        .border_t_1()
        .border_color(cx.paint().outline_variant)
}
/// Its last line, with what can be done.
fn acts(cx: &App) -> Div {
    row()
        .flex_wrap()
        .justify_to_end()
        .gap(px(8.))
        .px(px(16.))
        .py(px(8.))
        .border_t_1()
        .border_color(cx.paint().outline_variant)
}
/// A service's own mark, on the white it is made for. None where the workspace has none.
fn provider_mark(id: &str, size: f32) -> Option<AnyElement> {
    static MARKS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/providers.rs"));
    static MADE: LazyLock<HashMap<&str, Arc<Image>>> = LazyLock::new(|| {
        let made = |mark: &str| Image::from_bytes(ImageFormat::Svg, mark.into());
        let marks = MARKS.iter();
        marks
            .map(|(id, mark)| (*id, Arc::new(made(mark))))
            .collect()
    });
    let mark = img(MADE.get(id)?.clone()).size_full();
    let ground = div().flex_none().size(px(size)).p(px(3.)).rounded(px(4.));
    Some(ground.bg(gpui::white()).child(mark).into_any_element())
}

impl Render for Connections {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = cx.text("flows.connectors.title");
        let open_tab = self.tab;
        let room = window.viewport_size().height - px(240.);
        let tabs = tabs(cx).children(TABS.map(|name| {
            let label = cx.text(&format!("flows.hub.tabs.{name}"));
            let id = format!("tab connections/{name}");
            tab(id.clone(), label, name == open_tab, cx)
                .on_click(move |_, window, cx| {
                    open(Route::of(["flows", "connections", name]), window, cx)
                })
                .named(id)
        }));
        let lead = div()
            // It begins and ends where the cards under the tabs do.
            .max_w(px(992.))
            .px(px(16.))
            .pt(px(16.))
            .pb(px(12.))
            .text_size(px(16.))
            .line_height(px(24.))
            .text_color(cx.paint().on_surface_variant)
            .says(cx.text("flows.connectors.lead"));
        let shown = move |body: Div, cx: &mut Context<Self>| {
            if open_tab == SETTINGS {
                let content = page(832.).child(lead.px_0().pt_0().pb_0()).child(body);
                let scroll = div()
                    .id("personal-connections")
                    .relative()
                    .size_full()
                    .overflow_y_scroll()
                    .child(content)
                    .named("personal-connections");
                return column().size_full().child(scroll);
            }
            if open_tab != ALL {
                return place(title, Some(column().child(lead).child(tabs)), body, cx);
            }
            let lead = lead.px_0().pt_0().text_center();
            let all = column().id("accounts").max_h(room).overflow_y_scroll();
            column().child(all.child(lead).child(body))
        };
        let body = column().gap(px(16.));
        let body = body.when(self.signing_in.is_some(), |body| {
            body.child(
                ows_ui::parts::banner("open_in_new", cx.text("flows.connectors.inBrowser"), cx)
                    .named("signing-in"),
            )
        });
        if self.tab == "nodes" {
            let body = body.child(self.nodes(cx));
            return shown(body, cx);
        }
        let listed = match &self.listed {
            Loaded::Waiting => return shown(body.child(waiting_rows(5)), cx),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.read(cx);
                    // The card under the list failed with it, and has no button before the list is there.
                    if let Some(data) = &this.data {
                        data.update(cx, |data, cx| data.read(cx));
                    }
                });
                return shown(body.child(failed(error, again, cx)), cx);
            }
            Loaded::Ready(listed) => listed.clone(),
        };
        let connectors = listed.connectors.iter();
        let connectors = connectors.filter(|connector| match self.tab {
            "mine" => connector.own || connector.connection.is_some(),
            "shared" => !connector.organization.is_empty(),
            "catalog" => !connector.own,
            ALL => connector.kind == "mcp",
            _ => true,
        });
        let connectors: Vec<_> = connectors.map(|one| self.connector(one, cx)).collect();
        let is_told = self.tab != ALL || !listed.may_add;
        let none = (connectors.is_empty() && is_told).then(|| {
            let words = cx.text(match self.tab {
                "mine" => "flows.hub.emptyMine",
                "shared" => "flows.hub.emptyShared",
                _ => "flows.connectors.noneOffered",
            });
            none_yet(words, cx)
        });
        let offer = (listed.may_add && self.tab != "shared").then(|| self.providers(cx));
        let body = body
            .children(none)
            .children(connectors)
            .when(self.tab == "shared", |body| {
                body.child(self.services(cx)).child(self.nodes(cx))
            })
            .children(offer)
            .children(self.data.clone());
        shown(body, cx)
    }
}

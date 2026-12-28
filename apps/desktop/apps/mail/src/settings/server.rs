//! Where a mailbox is at another server: the fields that both ways of bringing its mail in ask for.

use gpui::{App, AppContext, Context, Div, Entity, Subscription, Window, div, prelude::*};
use gpui_component::input::InputState;
use ows_ui::{
    Named, Off, Words,
    parts::{field, input},
    pick::{choice_field, choice_line},
};

/// The mail services whose server is known, with it. Every one of them is reached at 993 over TLS.
const SERVICES: [(&str, &str, &str); 3] = [
    ("imap", "mail.import.customImap", ""),
    ("gmail", "mail.add.gmail", "imap.gmail.com"),
    ("microsoft", "mail.add.microsoft", "outlook.office365.com"),
];
/// The usual port of each kind of connection.
fn usual_port(security: &str) -> &'static str {
    if security == "tls" { "993" } else { "143" }
}

pub struct Server {
    /// What the names of its fields begin with.
    name: &'static str,
    /// `imap` for one that is none of the known services.
    pub service: &'static str,
    pub security: &'static str,
    address: Entity<InputState>,
    host: Entity<InputState>,
    port: Entity<InputState>,
}

/// What the fields say, once they say enough.
pub struct Written {
    pub address: String,
    pub host: String,
    pub port: i64,
}

impl Server {
    pub fn new<V: 'static>(name: &'static str, window: &mut Window, cx: &mut Context<V>) -> Self {
        let mut line =
            |value: &'static str| cx.new(|cx| InputState::new(window, cx).default_value(value));
        Self {
            name,
            service: "imap",
            security: "tls",
            address: line(""),
            host: line(""),
            port: line("993"),
        }
    }
    /// The server of a service that is known.
    pub fn given(&self) -> Option<&'static str> {
        let known = SERVICES.iter().find(|one| one.0 == self.service)?;
        Some(known.2).filter(|host| !host.is_empty())
    }
    /// A button that waits for the fields is drawn again as they are written in.
    pub fn follow<V: 'static>(&self, cx: &mut Context<V>) -> [Subscription; 3] {
        [&self.address, &self.host, &self.port]
            .map(|field| cx.observe(field, |_, _, cx| cx.notify()))
    }
    pub fn written(&self, cx: &App) -> Option<Written> {
        let say = |field: &Entity<InputState>| field.read(cx).value().trim().to_owned();
        let written = Written {
            address: say(&self.address),
            host: say(&self.host),
            port: say(&self.port).parse().ok()?,
        };
        let enough = !written.address.is_empty() && !written.host.is_empty();
        (enough && (1..=65535).contains(&written.port)).then_some(written)
    }
    pub fn clear(&self, window: &mut Window, cx: &mut App) {
        self.address
            .update(cx, |field, cx| field.set_value("", window, cx));
    }

    /// The fields. `of` finds the server again in the view that shows them.
    pub fn draw<V: 'static>(
        &self,
        off: bool,
        of: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Vec<Div> {
        let given = self.given().is_some();
        let view = cx.entity();
        let service = choice_field(
            format!("{}-service", self.name),
            &self.service,
            SERVICES.map(|(id, name, _)| (id, cx.text(name))).into(),
            move |service, window, cx| {
                view.update(cx, |view, cx| {
                    let this = of(view);
                    this.service = service;
                    let known = SERVICES.iter().find(|one| one.0 == service);
                    if let Some((_, _, host)) = known.filter(|one| !one.2.is_empty()) {
                        this.security = "tls";
                        this.host
                            .update(cx, |field, cx| field.set_value(*host, window, cx));
                        this.port
                            .update(cx, |field, cx| field.set_value("993", window, cx));
                    }
                    cx.notify();
                });
            },
        );
        let view = cx.entity();
        let kinds = [
            ("tls", "TLS".into()),
            ("starttls", "STARTTLS".into()),
            ("none", cx.text("mail.import.loopback")),
        ];
        // A service that is known has one way in.
        let security = choice_line(
            format!("{}-security", self.name),
            cx.text("mail.import.transport"),
            &self.security,
            kinds.map(|(kind, name)| (kind, name, false)).into(),
            given || off,
            move |security, window, cx| {
                view.update(cx, |view, cx| {
                    let this = of(view);
                    this.security = security;
                    this.port.update(cx, |field, cx| {
                        field.set_value(usual_port(security), window, cx)
                    });
                    cx.notify();
                });
            },
        );
        let line = |name: &str, words: &str, state: &Entity<InputState>, off: bool| {
            let name = format!("{}-{name}", self.name);
            let input = div().relative().child(input(state, cx).off(off, cx));
            field(cx.text(words), input.named(name), cx)
        };
        vec![
            field(cx.text("mail.import.imapProvider"), service, cx),
            line("address", "mail.import.oldAddress", &self.address, off),
            line("host", "mail.import.host", &self.host, off || given),
            field(cx.text("mail.import.transport"), security, cx),
            line("port", "mail.import.port", &self.port, off || given),
        ]
    }
}

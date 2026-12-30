//! The person's own settings of the chat. Each one holds as soon as it is changed.

use crate::{Chat, book::Book, style_panel::StylePanel};
use gpui::{
    AnyElement, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt};
use ows_api::{chat, translation};
use ows_ui::{
    Calls, Named, Paints, Sides, Words,
    parts::{column, quiet, row, switch, symbol, toast_problem},
    pieces,
};

impl Chat {
    pub fn settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let book = self.book.clone();
        let settings = cx.new(|cx| Settings::new(book, cx));
        let title = cx.text("chat.settings.title");
        window.open_dialog(cx, move |dialog, _, _| {
            ows_ui::parts::framed(dialog, title.clone(), 800.).child(settings.clone())
        });
    }
}

struct Settings {
    book: Entity<Book>,
    /// What of them is shown: how messages look, or the rest.
    style: bool,
    panel: Entity<StylePanel>,
    _follows: Subscription,
}
impl Settings {
    fn new(book: Entity<Book>, cx: &mut Context<Self>) -> Self {
        let follows = cx.observe(&book, |_, _, cx| cx.notify());
        let panel = cx.new(|cx| StylePanel::new(book.clone(), cx));
        Self {
            book,
            style: false,
            panel,
            _follows: follows,
        }
    }

    #[allow(clippy::too_many_arguments)] // A switch of the settings, with all that is said and done with it.
    fn line(
        &self,
        name: &'static str,
        label: SharedString,
        lead: SharedString,
        on: bool,
        fixed: bool,
        turn: impl Fn(&mut Self, bool, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let switch = switch(name, cx)
            .checked(on)
            .disabled(fixed)
            .accessibility_label(label.clone())
            .on_click(cx.listener(move |this, on: &bool, window, cx| turn(this, *on, window, cx)));
        let control = div().relative().child(switch).named(name);
        pieces::choice(label, Some(lead), control, cx).into_any_element()
    }
    fn prefer(&self, change: chat::PreferenceUpdateInput, window: &Window, cx: &mut Context<Self>) {
        self.book
            .update(cx, |book, cx| book.prefer(change, window, cx));
    }
}
impl Settings {
    /// What the page has under "Message & Media".
    fn media(&self, cx: &mut Context<Self>) -> Div {
        let own = self.book.read(cx).settings.clone();
        let policy = own.receipt_policy.as_deref().unwrap_or("personal");
        let receipts = self.line(
            "setting-receipts",
            cx.text("chat.receipts.title"),
            cx.text(match policy {
                "on" => "chat.receipts.forcedOn",
                "off" => "chat.receipts.forcedOff",
                _ => "chat.receipts.hint",
            }),
            own.read_receipts == Some(true),
            policy != "personal",
            |this, on, window, cx| {
                let change = chat::PreferenceUpdateInput {
                    read_receipts: Some(on),
                    ..Default::default()
                };
                this.prefer(change, window, cx);
            },
            cx,
        );
        let translation = self.book.read(cx).translation.clone();
        let automatic = translation.map(|status| status.automatic).map(|automatic| {
            let note = match &automatic.locked {
                Some(locked) => cx.text_with(
                    "chat.settings.locked",
                    &[
                        ("level", (&locked.level).into()),
                        ("reason", (&locked.reason).into()),
                    ],
                ),
                None => cx.text(match automatic.level.as_str() {
                    "deployment" => "chat.settings.fromDeployment",
                    "organization" => "chat.settings.fromOrganization",
                    "person" => "chat.settings.fromYou",
                    _ => "chat.settings.fromDefault",
                }),
            };
            let lead = cx.text("chat.settings.automaticTranslationHint");
            let lead = one_after_other(&lead, &note);
            let version = automatic.version;
            self.line(
                "setting-translation",
                cx.text("chat.settings.automaticTranslation"),
                lead,
                automatic.value,
                automatic.locked.is_some(),
                move |_, value, window, cx| {
                    let input = translation::AutomaticSetInput {
                        value: Some(value),
                        expected_version: version,
                    };
                    cx.call_in::<translation::AutomaticSet>(
                        window,
                        input,
                        |this, answer, window, cx| match answer {
                            Ok(_) => this.book.update(cx, |book, cx| book.read_translation(cx)),
                            Err(error) => toast_problem(&error, window, cx),
                        },
                    );
                },
                cx,
            )
        });
        let outside = self.line(
            "setting-previews",
            cx.text("chat.settings.outsideLinkPreviews"),
            cx.text("chat.settings.outsideLinkPreviewsHint"),
            own.outside_link_previews != Some(false),
            false,
            |this, on, window, cx| {
                let change = chat::PreferenceUpdateInput {
                    outside_link_previews: Some(on),
                    ..Default::default()
                };
                this.prefer(change, window, cx);
            },
            cx,
        );
        let lines = [receipts].into_iter().chain(automatic);
        let lines = lines.chain([outside]).enumerate().map(|(at, line)| {
            let edge = cx.paint().divider_soft;
            let between = move |line: gpui::Div| line.border_t_1().border_color(edge);
            div().when(at > 0, between).child(line)
        });
        column().children(lines.collect::<Vec<_>>())
    }
}
/// Two sentences as one text. A full-width stop brings its own room.
pub fn one_after_other(first: &str, then: &str) -> SharedString {
    let apart = if first.ends_with('\u{3002}') { "" } else { " " };
    format!("{first}{apart}{then}").into()
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = [
            (false, "image", "chat.settings.messageAndMedia"),
            (true, "chat", "chat.style.title"),
        ];
        let side = parts.map(|(style, icon, label)| {
            let label = cx.text(label);
            pieces::part(icon, label.clone(), self.style == style, cx)
                .child(symbol(icon).size(px(20.)))
                .says(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.style = style;
                    cx.notify();
                }))
                .named(format!("settings-{icon}"))
        });
        let title = if self.style {
            "chat.style.title"
        } else {
            "chat.settings.messageAndMedia"
        };
        let help = self.style.then(|| quiet(cx.text("chat.style.help"), cx));
        let body = if self.style {
            self.panel.clone().into_any_element()
        } else {
            self.media(cx).into_any_element()
        };
        let shown = column()
            .flex_1()
            .min_w_0()
            .gap(px(8.))
            .child(
                column()
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(ows_ui::MEDIUM)
                            .says(cx.text(title)),
                    )
                    .children(help),
            )
            .child(body);
        row()
            .items_start()
            .gap(px(24.))
            // It stays as high as the longer of the two, so that the dialog does not jump between them.
            .min_h(px(480.))
            .child(column().flex_none().w(px(190.)).gap(px(4.)).children(side))
            .child(shown)
    }
}

//! A link with which the text of a file is read without an account: the page's `PublicLink.tsx`. The workspace keeps
//! its hash alone, so the address is shown once, where it was made.

use super::{
    look::{lined, note, part, summary},
    rules::{DAY, Wrong, public_link},
};
use gpui::{
    AnyElement, AppContext, ClipboardItem, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window, div, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState},
};
use ows_api::drive::{
    PubliclinkCreate, PubliclinkCreateInput, PubliclinkCreateOutput, PubliclinkGet,
    PubliclinkGetInput, PubliclinkGetOutput, PubliclinkRevoke, PubliclinkRevokeInput,
    PubliclinkRevokeOutput,
};
use ows_client::token;
use ows_ui::{
    Calls, Language, Named, Paints, When, Words, Workspace,
    parts::{Off, bare, button, column, input, row},
};

/// What the organization allows, and the link there is.
#[derive(Clone, Default)]
struct State {
    enabled: bool,
    required: bool,
    days: i64,
    expires_at: Option<i64>,
    password: bool,
    active: bool,
}
macro_rules! state_of {
    ($($answer:ty),*) => {$(
        impl From<$answer> for State {
            fn from(answer: $answer) -> Self {
                Self {
                    enabled: answer.enabled,
                    required: answer.required,
                    days: answer.days,
                    expires_at: answer.expires_at,
                    password: answer.password == Some(true),
                    active: answer.active == Some(true),
                }
            }
        }
    )*};
}
state_of!(
    PubliclinkGetOutput,
    PubliclinkCreateOutput,
    PubliclinkRevokeOutput
);

pub struct Public {
    file: String,
    state: Option<State>,
    pub open: bool,
    days: Entity<InputState>,
    password: Entity<InputState>,
    address: Entity<InputState>,
    url: String,
    /// The field that keeps the link from being made.
    wrong: Option<Wrong>,
    failed: Option<&'static str>,
    copied: bool,
    busy: bool,
    _heard: [Subscription; 2],
}
impl Public {
    pub fn new(file: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let days = cx.new(|cx| InputState::new(window, cx).default_value("1"));
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        let address = cx.new(|cx| InputState::new(window, cx));
        let hears = |input: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>| {
            cx.subscribe_in(input, window, |this, _, event, window, cx| match event {
                InputEvent::Change => {
                    this.wrong = None;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.create(window, cx),
                _ => {}
            })
        };
        let heard = [hears(&days, window, cx), hears(&password, window, cx)];
        let mut this = Self {
            file,
            state: None,
            open: false,
            days,
            password,
            address,
            url: String::new(),
            wrong: None,
            failed: None,
            copied: false,
            busy: false,
            _heard: heard,
        };
        this.read(cx);
        this
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let id = self.file.clone();
        cx.call::<PubliclinkGet>(PubliclinkGetInput { id }, |this, answer, _| match answer {
            Ok(answer) => this.state = Some(answer.into()),
            Err(_) => this.failed = Some("drive.share.public.failed"),
        });
    }
    fn begin(&mut self, cx: &mut Context<Self>) {
        (self.busy, self.failed, self.copied) = (true, None, false);
        cx.notify();
    }
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self
            .state
            .as_ref()
            .filter(|state| state.enabled && !self.busy)
        else {
            return;
        };
        let password = self.password.read(cx).value().to_string();
        let days = self.days.read(cx).value();
        let days = match public_link(&days, &password, state.days, state.required) {
            Ok(days) => days,
            Err(wrong) => {
                let field = match wrong {
                    Wrong::Days => &self.days,
                    Wrong::Password => &self.password,
                };
                field.update(cx, |field, cx| field.focus(window, cx));
                self.wrong = Some(wrong);
                return cx.notify();
            }
        };
        let (token, hash) = token::pair();
        let input = PubliclinkCreateInput {
            id: self.file.clone(),
            hash,
            expires_at: jiff::Timestamp::now().as_millisecond() + days * DAY,
            password: (!password.is_empty()).then_some(password),
        };
        self.begin(cx);
        cx.call_in::<PubliclinkCreate>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => {
                    this.state = Some(answer.into());
                    let origin = Workspace::of(cx).api.address().to_string();
                    this.url = format!("{origin}/#/public-files/{token}");
                    let url = this.url.clone();
                    this.address
                        .update(cx, |address, cx| address.set_value(url, window, cx));
                    this.password
                        .update(cx, |password, cx| password.set_value("", window, cx));
                }
                Err(_) => this.failed = Some("drive.share.public.failed"),
            }
        });
    }
    fn revoke(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.file.clone();
        self.begin(cx);
        let input = PubliclinkRevokeInput { id };
        cx.call_in::<PubliclinkRevoke>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => {
                    this.state = Some(answer.into());
                    this.url.clear();
                    this.password
                        .update(cx, |password, cx| password.set_value("", window, cx));
                }
                Err(_) => this.failed = Some("drive.share.public.failed"),
            }
        });
    }

    fn draw_open(&self, state: &State, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = vec![];
        let explained = if state.enabled {
            "drive.share.public.explain"
        } else {
            "drive.share.public.disabled"
        };
        let explained = note(cx.text(explained), cx).mt(px(6.)).mb(px(12.));
        parts.push(
            explained
                .relative()
                .named("public-explained")
                .into_any_element(),
        );
        if let Some(until) = state.expires_at {
            let clock = cx.clock();
            let join = match cx.language() {
                Language::English => ", ",
                _ => " ",
            };
            let day = clock.dated(clock.at(until).date());
            let date = format!("{day}{join}{}", clock.time(until));
            let ends = if state.active {
                "drive.share.public.active"
            } else {
                "drive.share.public.inactive"
            };
            let ends = cx.text_with(ends, &[("date", date.into())]);
            let kept = cx.text(if state.password {
                "drive.share.public.protected"
            } else {
                "drive.share.public.noPassword"
            });
            let revoke = bare(button("public-revoke"), cx)
                .px(px(16.))
                .label(cx.text("drive.share.public.revoke"))
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.revoke(window, cx)))
                .named("public-revoke");
            let line = row()
                .justify_between()
                .gap(px(12.))
                .flex_wrap()
                .mb(px(if self.url.is_empty() { 8. } else { 12. }))
                .child(div().min_w_0().child(format!("{ends} \u{b7} {kept}")))
                .child(revoke);
            parts.push(line.relative().named("public-state").into_any_element());
        }
        if !self.url.is_empty() && state.active {
            let url = self.url.clone();
            let copy = cx.text(if self.copied {
                "drive.linkCopied"
            } else {
                "drive.share.public.copy"
            });
            let copy =
                lined("public-copy", "", copy).on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                    this.copied = true;
                    cx.notify();
                }));
            parts.push(
                column()
                    .items_start()
                    .gap(px(12.))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .child(input(&self.address, cx))
                            .named("public-address"),
                    )
                    .child(copy.named("public-copy"))
                    .into_any_element(),
            );
        } else if state.enabled {
            let most = [("max", state.days.into())];
            // What keeps the link from being made is said by the label of its field, in the color of a refusal.
            let named = |words: SharedString, wrong: Wrong, input: gpui::AnyElement| {
                let paint = cx.paint();
                let ink = if self.wrong == Some(wrong) {
                    paint.error
                } else {
                    paint.on_surface_variant
                };
                let words = div().text_size(px(13.)).text_color(ink).child(words);
                column().gap(px(4.)).child(words).child(input)
            };
            let field =
                |state: &Entity<InputState>| input(state, cx).off(self.busy, cx).into_any_element();
            let days = cx.text_with("drive.share.public.days", &most);
            let days = named(days, Wrong::Days, field(&self.days));
            let password = cx.text(if state.required {
                "drive.share.public.password"
            } else {
                "drive.share.public.optional"
            });
            let password = named(password, Wrong::Password, field(&self.password));
            let has_one = state.expires_at.is_some();
            let label = cx.text(if has_one {
                "drive.share.public.replace"
            } else {
                "drive.share.public.create"
            });
            let make = lined("public-create", "", label)
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.create(window, cx)))
                .named("public-create");
            let half = |part: gpui::Div, name: &'static str| {
                part.relative().flex_1().min_w(px(185.)).named(name)
            };
            parts.push(
                column()
                    .gap(px(12.))
                    .child(
                        row()
                            .items_start()
                            .flex_wrap()
                            .gap(px(12.))
                            .child(half(days, "public-days"))
                            .child(half(password, "public-password")),
                    )
                    .children(
                        has_one.then(|| note(cx.text("drive.share.public.warning"), cx).my_0()),
                    )
                    .child(row().child(make))
                    .into_any_element(),
            );
        }
        parts
    }
}
impl Render for Public {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let title = cx.text("drive.share.public.title");
        let known = state.as_ref().filter(|state| state.expires_at.is_some());
        let title = match known.filter(|_| !self.open) {
            None => title,
            Some(state) => {
                let now = cx.text(if state.active {
                    "drive.share.public.enabled"
                } else {
                    "drive.share.public.stopped"
                });
                format!("{title} \u{b7} {now}").into()
            }
        };
        let view = cx.entity();
        let toggle = move |_: &mut Window, cx: &mut gpui::App| {
            view.update(cx, |this, cx| {
                this.open = !this.open;
                this.failed = None;
                this.read(cx);
                cx.notify();
            });
        };
        let head = summary("public", title, None, self.open, (6., 9.), cx, toggle);
        let body = self.open.then(|| {
            let mut parts = match &state {
                Some(state) => self.draw_open(state, cx),
                None => vec![],
            };
            // Here a refusal is words alone, and no strip on a ground of its own as in the rest of the dialog.
            parts.extend(self.failed.map(|failed| {
                div()
                    .id("problem")
                    .role(Role::Alert)
                    .relative()
                    .mt(px(6.))
                    .mb(px(12.))
                    .line_height(px(21.))
                    .text_color(cx.paint().error)
                    .child(cx.text(failed))
                    .named("problem")
                    .into_any_element()
            }));
            parts
        });
        part(head, body, cx).mt(px(14.)).py(px(8.))
    }
}

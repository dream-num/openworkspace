//! Who has a file, and sending it: the page's Share dialog, `platform/client-core/src/sharing/ShareDialog.tsx`. It
//! opens over whatever is shown, in every app, through `ows_ui::share`.

mod adding;
mod field;
mod found;
mod general;
mod look;
mod names;
mod panel;
mod people;
mod public;
mod rules;
mod send;
mod settings;

use crate::{Drive, file::File, place::Place};
use gpui::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Window, div, px,
};
use gpui_component::{Disableable, WindowExt, dialog::DialogEntrance};
use ows_client::CallError;
use ows_ui::{
    Answer, Calls, Named, Paints, Sides, Words,
    parts::{bare, button, column, icon_button, row, symbol, waiting},
    share::{Action, Delivery, Shared, delivery, dialog_ground, manage},
    written::{self, Keeps},
};
use panel::{Leave, Share, View};
use send::Send;

/// How wide the dialog is, and how much of the window it leaves free.
const WIDE: f32 = 560.;
const AROUND: f32 = 32.;
const ROOM: f32 = 24.;

/// What the dialog holds: nothing yet, a reason why there is nothing, who has the file, or whom it goes to.
enum Holds {
    Waiting,
    Failed(SharedString),
    Access(Entity<Share>),
    Send(Entity<Send>),
}

/// The dialog around it: its head, and what closes it.
struct Sheet {
    shared: Shared,
    sends: bool,
    holds: Holds,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _heard: Vec<Subscription>,
}

/// Opens the dialog over the window, to manage who has a file or to send it.
pub fn dialog(shared: Shared, action: Action, window: &mut Window, cx: &mut App) {
    let closed = shared.closed.clone();
    let sheet = cx.new(|cx| Sheet::new(shared, action == Action::Chat, window, cx));
    window.open_dialog(cx, move |dialog, window, cx| {
        let busy = sheet.read(cx).is_busy(cx);
        let room = ows_ui::frame::inner(window).size;
        let closed = closed.clone();
        dialog
            .centered()
            .entrance(DialogEntrance::Fade)
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                if let Some(closed) = &closed {
                    closed(window, cx);
                }
            })
            // What is on its way is waited for: whoever closes it now would not hear what came of it.
            .keyboard(!busy)
            .overlay_closable(!busy)
            .leaves(|_, _| true)
            .close_button(false)
            .w(px(WIDE).min(room.width - px(AROUND)))
            .p_0()
            .bg(dialog_ground(cx))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(sheet.clone())
    });
}

impl Sheet {
    fn new(shared: Shared, sends: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let delivers = delivery(&shared.kind);
        let id = shared.id.clone();
        cx.work_in(
            window,
            move |api| -> Answer<Delivery> {
                match delivers {
                    Some(delivers) => delivers(&api, &id),
                    None => {
                        // As the workspace has it now: what may be done with it can have changed since it was listed.
                        let file: serde_json::Value =
                            api.get(&format!("/workspace-api/files/{id}"))?;
                        Ok(Delivery {
                            title: file["name"].as_str().unwrap_or_default().into(),
                            file: Some(file),
                            ..Default::default()
                        })
                    }
                }
            },
            |this, answer, window, cx| this.take(answer, window, cx),
        );
        Self {
            shared,
            sends,
            holds: Holds::Waiting,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _heard: vec![],
        }
    }

    fn take(&mut self, answer: Answer<Delivery>, window: &mut Window, cx: &mut Context<Self>) {
        let delivery = match answer {
            Ok(delivery) => delivery,
            // A file that is kept from the person, or gone, is answered the same way.
            Err(CallError::Refused(refused))
                if ["not_found", "forbidden"].contains(&refused.code.as_str()) =>
            {
                Delivery::default()
            }
            Err(error) => {
                self.holds = Holds::Failed(cx.problem(&error));
                return;
            }
        };
        let file = delivery.file.clone();
        let file = file.and_then(|file| serde_json::from_value::<File>(file).ok());
        if !delivery.title.is_empty() {
            self.shared.name.clone_from(&delivery.title);
        }
        if self.sends && (file.is_some() || delivery.publication.is_some()) {
            let send = cx.new(|cx| Send::new(file, delivery, window, cx));
            self._heard = vec![
                cx.observe(&send, |_, _, cx| cx.notify()),
                cx.subscribe_in(&send, window, |this, _, _: &Leave, window, cx| {
                    this.leave(window, cx);
                }),
            ];
            self.holds = Holds::Send(send);
            return;
        }
        let Some(file) = file else {
            self.holds = Holds::Failed(cx.text("drive.share.noAccess"));
            return;
        };
        let shared = self.shared.clone();
        let publishes = delivery.publication.is_some();
        let share = cx.new(|cx| Share::new(file, &shared, delivery.policy, publishes, window, cx));
        self._heard = vec![
            cx.observe(&share, |_, _, cx| cx.notify()),
            cx.subscribe_in(&share, window, |this, _, _: &Leave, window, cx| {
                this.leave(window, cx);
            }),
        ];
        self.holds = Holds::Access(share);
    }

    fn is_busy(&self, cx: &App) -> bool {
        match &self.holds {
            Holds::Access(share) => share.read(cx).busy,
            Holds::Send(send) => send.read(cx).busy,
            _ => false,
        }
    }
    fn view(&self, cx: &App) -> Option<View> {
        match &self.holds {
            Holds::Access(share) => Some(share.read(cx).view),
            _ => None,
        }
    }
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        if let Some(closed) = self.shared.closed.clone() {
            window.defer(cx, move |window, cx| closed(window, cx));
        }
    }
    fn turn(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if let Holds::Access(share) = &self.holds {
            share.update(cx, |share, cx| share.turn(view, window, cx));
        }
    }

    fn draw_head(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = self.view(cx);
        let busy = self.is_busy(cx);
        let name = [("name", (&self.shared.name).into())];
        let title = match (&self.holds, view) {
            (Holds::Failed(_), _) => cx.text("drive.share"),
            (Holds::Waiting, _) if self.shared.name.is_empty() => cx.text("drive.share"),
            (_, Some(View::Settings)) => cx.text_with("drive.share.settingsFor", &name),
            _ if self.sends => cx.text_with("drive.share.send.chatTitle", &name),
            _ => cx.text_with("drive.share.shareName", &name),
        };
        let icon = |id: &'static str, sign: &str, label: SharedString| {
            let button = icon_button(id, sign, label).icon(symbol(sign).min_size(px(20.)));
            button.size(px(32.)).disabled(busy)
        };
        let back = view.is_some_and(|view| view != View::People).then(|| {
            icon("back", "arrow_back", cx.text("drive.back"))
                .on_click(cx.listener(|this, _, window, cx| this.turn(View::People, window, cx)))
                .named("back")
        });
        let settings = (view == Some(View::People)).then(|| {
            let label = cx.text("drive.share.settings");
            icon("settings", "settings", label)
                .on_click(cx.listener(|this, _, window, cx| this.turn(View::Settings, window, cx)))
                .named("share-settings")
        });
        let close = icon("close", "close", cx.text("ui.close"))
            .tab_index(100)
            .on_click(cx.listener(|this, _, window, cx| this.leave(window, cx)));
        row()
            .gap(px(6.))
            .mb(px(8.))
            .children(back)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(20.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::BOLD)
                    .line_clamp(2)
                    .text_ellipsis()
                    .says(title)
                    .named("share-title"),
            )
            .children(settings)
            .child(close.named("close"))
    }
}

impl Focusable for Sheet {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Render for Sheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let head = self.draw_head(cx);
        let body = match &self.holds {
            Holds::Waiting => column()
                .min_h(px(200.))
                .child(waiting(cx))
                .into_any_element(),
            Holds::Failed(reason) => column()
                .child(
                    div()
                        .relative()
                        .my(px(14.))
                        .text_color(cx.paint().on_surface_variant)
                        .says(reason.clone())
                        .named("problem"),
                )
                .child(
                    row().child(
                        bare(button("close-it"), cx)
                            .label(cx.text("ui.close"))
                            .on_click(cx.listener(|this, _, window, cx| this.leave(window, cx)))
                            .named("done"),
                    ),
                )
                .into_any_element(),
            Holds::Access(share) => share.clone().into_any_element(),
            Holds::Send(send) => send.clone().into_any_element(),
        };
        let most = ows_ui::frame::inner(window).size.height - px(AROUND);
        div()
            .id("sheet")
            .relative()
            .track_focus(&self.focus)
            .track_scroll(&self.scroll)
            .max_h(most)
            .overflow_y_scroll()
            .p(px(ROOM))
            .child(written::Mark)
            .child(head)
            .child(body)
            .named("sheet")
    }
}

impl Drive {
    /// Goes to where a file lies, and shows who has it. Who has a shared drive are its members, and what was thrown
    /// away is shared with nobody new.
    pub fn share_where_it_lies(
        &mut self,
        file: &File,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let thrown_away = self.files().is_some_and(|files| files.in_trash(&file.id));
        let place = if thrown_away {
            Place::Trash
        } else {
            self.place_of(file)
        };
        self.show(place, window, cx);
        self.wanted = Some(file.id.clone());
        self.arrange(cx);
        if thrown_away {
            self.say("drive.share.restoreFirst", window, cx);
        } else if file.is_drive() {
            self.manage(file, window, cx);
        } else {
            self.share(file, window, cx);
        }
    }

    pub fn share(&mut self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        manage(Self::shared(file), window, cx);
    }
    /// The file as `ows_ui::share` takes it.
    pub fn shared(file: &File) -> Shared {
        Shared::new(&file.id, &file.kind, &file.name)
    }
}

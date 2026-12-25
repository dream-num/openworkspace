//! How the person looks and sounds: their picture with what can be done to it, and the devices under it.

use super::Lobby;
use crate::call::{
    Desk, devices,
    effects::{Backgrounds, told},
    look::{CONTROL, Tone, dark, filled, icon_of, round},
    network::check,
};
use gpui::{Anchor, App, Context, Div, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_component::{
    Sizable,
    button::ButtonVariants,
    menu::{DropdownMenu, PopupMenu},
};
use ows_calls::{
    engine::{Device, DeviceKind},
    local::Control,
};
use ows_ui::{
    Named, Paints, Words, Workspace,
    parts::{button, column, glyph, menu_item, row, small_button, symbol},
    people::person,
};

impl Lobby {
    pub(super) fn preview(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let paint = dark(cx);
        let me = &Workspace::of(cx).me.user;
        let (id, name) = (me.id.clone(), me.name.clone());
        let height = width * 9. / 16.;
        let shows = self
            .picture
            .as_ref()
            .filter(|picture| picture.read(cx).shows());
        let face = person(&id, name.clone(), me.picture.clone(), height * 0.32, cx);
        let camera = self.camera.on;
        let level = self.microphone.track.as_ref().map(|track| track.level());
        let says = self.draw_told(cx);
        div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .rounded(px(12.))
            .overflow_hidden()
            .bg(paint.surface_container)
            .text_color(paint.on_surface)
            .map(|frame| match shows {
                Some(picture) => frame
                    .child(div().absolute().size_full().child(picture.clone()))
                    .named("seen myself"),
                None => frame.child(
                    column()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .gap(px(12.))
                        .child(face)
                        .child(cx.text(if camera {
                            "meet.lobby.cameraStarts"
                        } else {
                            "meet.lobby.cameraOff"
                        })),
                ),
            })
            .child(
                row()
                    .absolute()
                    .bottom(px(12.))
                    .left(px(12.))
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(8.))
                    .rounded(px(4.))
                    .bg(gpui::black().opacity(0.6))
                    .text_color(gpui::white())
                    .font_weight(FontWeight::MEDIUM)
                    .children(
                        level.map(|level| meter(level, paint.primary, gpui::white().opacity(0.3))),
                    )
                    .child(name),
            )
            .children(says)
            .child(self.draw_effects(cx))
            .child(self.draw_more(cx))
    }

    /// How the effect goes, where the panel beside the picture does not say so.
    fn draw_told(&self, cx: &mut Context<Self>) -> Option<Div> {
        let seen = self.camera.on && self.effects.is_none();
        let what = Backgrounds::of(cx).read(cx).told().filter(|_| seen)?;
        let wrong = dark(cx).error;
        let line = told(what, gpui::white(), wrong, cx);
        // Beside the menu at the right.
        let place = row().absolute().top(px(12.)).left(px(12.)).right(px(60.));
        Some(
            place.child(
                line.min_h(px(32.))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(px(8.))
                    .bg(gpui::black().opacity(0.6)),
            ),
        )
    }

    /// What one does to the picture, in its corner: the room is blurred with one press, or something else is chosen.
    fn draw_effects(&self, cx: &mut Context<Self>) -> Div {
        let backgrounds = Backgrounds::of(cx);
        let mode = backgrounds.read(cx).mode();
        let blurs = mode == "blur";
        let blur = cx.text(if blurs {
            "meet.effects.off"
        } else {
            "meet.effects.blur"
        });
        let all = cx.text("meet.panel.effects");
        let tone = |on| if on { Tone::On } else { Tone::Plain };
        let shown = self.effects.is_some() || !matches!(mode, "off" | "blur");
        let blur = round("quick-blur", "blur_on", blur, tone(blurs), CONTROL, cx)
            .on_click(move |_, _, cx| backgrounds.update(cx, Backgrounds::turn_blur));
        let all = round(
            "effects",
            "background_replace",
            all,
            tone(shown),
            CONTROL,
            cx,
        )
        .on_click(cx.listener(|lobby, _, window, cx| lobby.turn_effects(window, cx)));
        row()
            .absolute()
            .bottom(px(12.))
            .right(px(12.))
            .gap(px(8.))
            .child(div().relative().child(blur.named(if blurs {
                "quick-blur on"
            } else {
                "quick-blur off"
            })))
            .child(div().relative().child(all.named("effects")))
    }

    fn draw_more(&self, cx: &mut Context<Self>) -> Div {
        let lobby = cx.entity();
        let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            let lobby = lobby.clone();
            let effects = cx.text("meet.panel.effects");
            let network = cx.text("meet.network.checkButton");
            menu.item(
                menu_item("lobby effects", "background_replace", effects).on_click(
                    move |_, window, cx| {
                        lobby.update(cx, |lobby, cx| lobby.turn_effects(window, cx));
                    },
                ),
            )
            .item(
                menu_item("lobby network", "network_check", network)
                    .on_click(|_, window, cx| check(window, cx)),
            )
        };
        let label = cx.text("meet.control.more");
        let more = round("lobby-more", "more_vert", label, Tone::Plain, CONTROL, cx);
        div()
            .absolute()
            .top(px(12.))
            .right(px(12.))
            .child(more.dropdown_menu_with_anchor(Anchor::TopRight, menu))
            .named("lobby-more")
    }

    /// A device with what turns it on and what it is: one group for each, under the picture.
    pub(super) fn device(
        &self,
        id: &'static str,
        icon: &'static str,
        kind: DeviceKind,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let now = match kind {
            DeviceKind::Microphone => &self.choice.microphone,
            DeviceKind::Camera => &self.choice.camera,
            DeviceKind::Speaker => &self.choice.speaker,
        }
        .clone();
        let desk = Desk::of(cx);
        let chosen = |device: &&Device| Some(&device.id) == now.as_ref();
        let name = desk.read(cx).devices(kind).find(chosen);
        let name = name.map(|device| device.name.clone().into());
        let name: SharedString = name.unwrap_or_else(|| cx.text("meet.devices.system"));
        let turns = match kind {
            DeviceKind::Microphone => {
                Some(self.draw_toggle(Control::Microphone, self.microphone.on, cx))
            }
            DeviceKind::Camera => Some(self.draw_toggle(Control::Camera, self.camera.on, cx)),
            DeviceKind::Speaker => None,
        };
        let front = turns.unwrap_or_else(|| {
            row()
                .size(px(40.))
                .justify_center()
                .text_color(paint.on_surface_variant)
                .child(symbol(icon).size(px(20.)))
        });
        let lobby = cx.entity();
        let choice = div()
            .relative()
            .child(
                small_button(id)
                    .ghost()
                    .label(name)
                    .dropdown_caret(true)
                    .max_w(px(160.))
                    .dropdown_menu(move |menu, _, cx| {
                        let lobby = lobby.clone();
                        let chosen = move |device, cx: &mut App| {
                            lobby.update(cx, |lobby, cx| lobby.choose(kind, device, cx));
                        };
                        devices::list(menu, kind, now.as_deref(), chosen, cx)
                    }),
            )
            .named(id);
        row()
            .flex_none()
            .h(px(48.))
            .pl(px(4.))
            .pr(px(8.))
            .gap(px(4.))
            .rounded_full()
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .child(front)
            .child(choice)
    }

    fn draw_toggle(&self, control: Control, on: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (icon, text, id) = match (control, on) {
            (Control::Camera, true) => ("videocam-fill", "meet.control.cameraOff", "camera"),
            (Control::Camera, false) => ("videocam_off-fill", "meet.control.cameraOn", "camera"),
            (_, true) => ("mic-fill", "meet.control.micOff", "microphone"),
            (_, false) => ("mic_off-fill", "meet.control.micOn", "microphone"),
        };
        let (ground, ink) = if on {
            (paint.primary_container, paint.on_primary_container)
        } else {
            (paint.error_container, paint.on_error_container)
        };
        let label = cx.text(text);
        div().relative().child(
            filled(button(id), ground, ink, cx)
                .with_size(icon_of(20.))
                .icon(glyph(icon))
                .p_0()
                .size(px(40.))
                .rounded_full()
                .accessibility_label(label.clone())
                .tooltip(label)
                .on_click(cx.listener(move |lobby, _, _, cx| lobby.toggle(control, cx)))
                .named(id),
        )
    }
}

/// How loud somebody is: a few bars that fill from the left.
fn meter(level: f32, on: gpui::Hsla, off: gpui::Hsla) -> Div {
    // The ear hears a tenth of the loudest as about half of it.
    let filled = (level.clamp(0., 1.).sqrt() * 5.).ceil() as usize;
    row().gap(px(2.)).children((0..5).map(|at| {
        div()
            .w(px(3.))
            .h(px(12.))
            .rounded_full()
            .bg(if at < filled { on } else { off })
    }))
}

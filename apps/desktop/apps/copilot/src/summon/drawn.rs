//! How the capsule looks: the measures and the motion of the page's `voice-summon.css`. The renderer scales no text and
//! has no filter: what the page blurs is a shadow here, and the capsule comes up without growing.

use super::{Capsule, Phase, seconds};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, BoxShadow, Context, Corners, Div, ElementId,
    FontWeight, Hsla, IntoElement, ParentElement, Pixels, Role, SharedString, Styled, Window,
    canvas, deferred, div, linear_color_stop, linear_gradient, point, prelude::*, px, size,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    cut::cut,
    parts::{column, icon_button, row, shade, symbol},
    pieces::is_dark,
    tip::Tip,
    voice::rim::{self, Colors, Rim, mix, there_and_back},
};
use std::time::Duration;

const WIDE: f32 = 560.;
const ROUND: f32 = 28.;
/// How high each bar of the wave is beside the others.
const WAVE: [f32; 7] = [0.42, 0.78, 1., 0.84, 0.94, 0.68, 0.44];
/// Over dialogs too: nobody is listened to without seeing it.
const OVER: usize = usize::MAX / 4 + 1;

/// `--ow-motion-easing`, `cubic-bezier(.2, 0, 0, 1)`.
fn eased(at: f32) -> f32 {
    let curve = |one: f32, two: f32, t: f32| {
        3. * (1. - t).powi(2) * t * one + 3. * (1. - t) * t * t * two + t.powi(3)
    };
    let (mut low, mut high) = (0., 1.);
    for _ in 0..16 {
        let middle = f32::midpoint(low, high);
        match curve(0.2, 0., middle) < at {
            true => low = middle,
            false => high = middle,
        }
    }
    curve(0., 1., low)
}
fn between(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}
/// The value at a moment of a way whose stops are given with theirs, softly from each to the next.
fn along(stops: &[(f32, f32)], way: f32) -> f32 {
    let next = stops
        .iter()
        .position(|(at, _)| *at >= way)
        .unwrap_or(0)
        .max(1);
    let ((from, last), (to, value)) = (stops[next - 1], stops[next]);
    let share = ((way - from) / (to - from)).clamp(0., 1.);
    between(last, value, there_and_back(share / 2.))
}

/// `draw` at every moment of a time that comes again, or at its beginning where nothing is to move.
fn moves(
    id: &'static str,
    millis: u64,
    cx: &App,
    draw: impl Fn(f32) -> AnyElement + 'static,
) -> AnyElement {
    let place = || div().absolute().inset_0();
    if cx.reduce_motion() {
        return place().child(draw(0.)).into_any_element();
    }
    let time = Animation::new(Duration::from_millis(millis)).repeat();
    place()
        .with_animation(id, time, move |place, way| place.child(draw(way)))
        .into_any_element()
}
/// Something painted in the place it is given.
fn painted(paint: impl FnOnce(Bounds<Pixels>, &mut Window) + 'static) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| paint(bounds, window),
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// The light around the capsule: a band of colors, blurred. Each part of it is a shadow without anything that casts it.
fn halo(rim: Rim, share: f32, level: f32) -> AnyElement {
    const PARTS: usize = 16;
    let grows = (1. + level * 0.45).min(1.08);
    painted(move |bounds, window| {
        let around = bounds.dilate(px(12.));
        let wide = around.size.width * grows;
        let high = around.size.height * grows;
        let begins = around.center() - point(wide / 2., high / 2.);
        let colors = [rim.aqua, rim.blue, rim.lilac, rim.tertiary];
        let part = wide / PARTS as f32;
        for at in 0..PARTS {
            let far = (at as f32 + 0.5) / PARTS as f32 * 3.;
            let first = (far as usize).min(2);
            let color = mix(colors[first], colors[first + 1], far - first as f32);
            let place = Bounds::new(begins + point(part * at as f32, px(0.)), size(part, high));
            // The standard deviation of the page's blur.
            let light = BoxShadow::new(px(0.), px(0.), color.opacity(share)).blur_radius(px(20.));
            window.paint_drop_shadows(place, Corners::default(), &[light]);
        }
    })
}

/// The star between its bubbles.
fn orb(phase: Phase, rim: Rim, cx: &App) -> Div {
    let paint = cx.paint();
    let (dark, busy) = (is_dark(cx), phase.is_busy());
    let core = if dark {
        paint.surface_container_high
    } else {
        paint.surface
    };
    let ring = move |way: f32| {
        painted(move |bounds, window| {
            let colors: Colors = vec![
                (0., rim.blue),
                (0.25, rim.aqua),
                (0.5, rim.lilac),
                (0.75, rim.tertiary),
                (1., rim.blue),
            ];
            // Soft drops side by side around the core.
            for at in 0..24 {
                let turn = at as f32 / 24.;
                let angle = turn * std::f32::consts::TAU;
                let far = point(px(15. * angle.sin()), px(-15. * angle.cos()));
                let drop = Bounds::centered_at(bounds.center() + far, size(px(12.), px(12.)));
                let color = rim::color_at(&colors, turn - way).opacity(0.24);
                let light = BoxShadow::new(px(0.), px(0.), color).blur_radius(px(5.));
                window.paint_drop_shadows(drop, Corners::all(px(6.)), &[light]);
            }
        })
    };
    let ripple = move |way: f32| {
        // `cubic-bezier(.2, .6, .3, 1)`, which is close to this.
        let way = 1. - (1. - way).powf(2.4);
        let wide = 40. * between(0.84, 1.75, way);
        let place = (44. - wide) / 2.;
        div()
            .absolute()
            .left(px(place))
            .top(px(place))
            .size(px(wide))
            .rounded_full()
            .border(px(1.5))
            .border_color(rim.blue.opacity(0.65 * (1. - way)))
            .into_any_element()
    };
    let star = move |way: f32| {
        let (grows, turns) = match busy {
            true if way < 0.5 => (eased(way * 2.), 180. * eased(way * 2.)),
            true => (
                1. - eased(way * 2. - 1.),
                180. + 180. * eased(way * 2. - 1.),
            ),
            false => (there_and_back(way), 12. * there_and_back(way)),
        };
        let most = if busy { 0.22 } else { 0.12 };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(rim::star(22. * (1. + most * grows), turns))
            .into_any_element()
    };
    let bubble = |id,
                  millis,
                  wide: f32,
                  at: (f32, f32),
                  colors: (Hsla, Hsla),
                  way: [&'static [(f32, f32)]; 4]| {
        let glass = paint.surface;
        moves(id, millis, cx, move |now| {
            let [x, y, grows, seen] = way.map(|stops| along(stops, now));
            let wide = wide * grows;
            div()
                .absolute()
                .left(px(at.0 + x - wide / 2.))
                .top(px(at.1 + y - wide / 2.))
                .size(px(wide))
                .rounded_full()
                .opacity(seen)
                .bg(linear_gradient(
                    135.,
                    linear_color_stop(mix(glass, colors.0, 0.25).opacity(0.85), 0.),
                    linear_color_stop(mix(colors.0, colors.1, 0.4).opacity(0.62), 0.85),
                ))
                .into_any_element()
        })
    };
    div()
        .relative()
        .flex_none()
        .size(px(44.))
        .children((!cx.reduce_motion()).then(|| moves("ripple", 1800, cx, ripple)))
        .child(moves("orb-ring", 3400, cx, ring))
        .child(bubble(
            "bubble-a",
            2900,
            10.,
            (41., 3.),
            (rim.blue, rim.aqua),
            [
                &[(0., 0.), (0.35, 8.), (0.7, -7.), (1., 0.)],
                &[(0., 0.), (0.35, -9.), (0.7, -6.), (1., 0.)],
                &[(0., 0.92), (0.35, 1.12), (0.7, 0.96), (1., 0.92)],
                &[(0., 0.72), (0.35, 0.96), (0.7, 0.8), (1., 0.72)],
            ],
        ))
        .child(bubble(
            "bubble-b",
            3400,
            8.,
            (2., 42.),
            (rim.lilac, rim.tertiary),
            [
                &[(0., 0.), (0.45, -9.), (0.78, 7.), (1., 0.)],
                &[(0., 0.), (0.45, 7.), (0.78, 6.), (1., 0.)],
                &[(0., 1.), (0.45, 1.15), (0.78, 0.9), (1., 1.)],
                &[(0., 0.68), (0.45, 0.94), (0.78, 0.74), (1., 0.68)],
            ],
        ))
        .child(bubble(
            "bubble-c",
            2500,
            6.,
            (-1., 7.),
            (rim.aqua, rim.blue),
            [
                &[(0., 0.), (0.5, 9.), (1., 0.)],
                &[(0., 0.), (0.5, 6.), (1., 0.)],
                &[(0., 0.86), (0.5, 1.16), (1., 0.86)],
                &[(0., 0.56), (0.5, 0.9), (1., 0.56)],
            ],
        ))
        .child(
            div()
                .absolute()
                .starts_at(px(4.))
                .top(px(4.))
                .size(px(36.))
                .rounded_full()
                .bg(core)
                .shadow(vec![shade(1., 2., gpui::black().opacity(0.12))])
                .child(match busy {
                    true => moves("star-busy", 700, cx, star),
                    false => moves("star", 1600, cx, star),
                }),
        )
}

fn wave(busy: bool, level: f32, rim: Rim, cx: &App) -> Div {
    let primary = cx.paint().primary;
    let bars = WAVE.map(|weight| {
        let high = match busy {
            true => 0.24,
            false => (0.2 + level * 4.8 * weight).min(1.),
        };
        // The page's gradient has its middle at 55 of 100.
        let half = |from: Hsla, to: Hsla, share: f32| {
            let colors =
                linear_gradient(180., linear_color_stop(from, 0.), linear_color_stop(to, 1.));
            div().w_full().h(px(20. * high * share)).bg(colors)
        };
        column()
            .w(px(3.))
            .child(half(rim.aqua, primary, 0.55).rounded_t(px(1.5)))
            .child(half(primary, rim.lilac, 0.45).rounded_b(px(1.5)))
    });
    row().h(px(20.)).gap(px(3.)).children(bars)
}

/// A round button at the capsule's end.
fn round(id: &'static str, icon: &str, label: SharedString) -> Button {
    icon_button(id, icon, label)
        .size(px(36.))
        .icon(symbol(icon).min_size(px(16.)))
        .rounded(px(18.))
}
fn colored(button: Button, ground: Hsla, over: Hsla, ink: Hsla, cx: &App) -> Button {
    let look = ButtonCustomVariant::new(cx)
        .color(ground)
        .foreground(ink)
        .hover(over)
        .active(over);
    button.custom(look).bg(ground)
}

impl Capsule {
    pub(super) fn draw(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let phase = self.phase;
        let status = div()
            .id("voice-summon-said")
            .role(Role::Status)
            .aria_label(self.said.clone())
            .absolute()
            .size(px(0.));
        let whole = ows_ui::frame::inner(window).size.width;
        let wide = px(WIDE).min(whole - px(24.));
        let left = (whole - wide) / 2.;
        let shown = match (&self.notice, phase) {
            (Some((text, is_trouble)), Phase::Idle) => self.noted(text, *is_trouble, cx),
            (None, Phase::Idle) => return status.into_any_element(),
            _ => self.speaks(wide, cx),
        };
        let place = div().absolute().w(wide).occlude().child(shown);
        // Where it is and how much of it is seen: it comes up from the foot, and goes to the panel.
        let at = move |place: Div, right: f32, up: f32, seen: f32| {
            place
                .left(left + px(right))
                .bottom(px(24. + up))
                .opacity(seen)
        };
        let time = |millis| Animation::new(Duration::from_millis(millis)).with_easing(eased);
        let place = if cx.reduce_motion() {
            at(place, 0., 0., 1.).into_any_element()
        } else if phase == Phase::Handoff {
            place
                .with_animation("handoff", time(240), move |place, way| {
                    at(place, 120. * way, 48. * way, 1. - way)
                })
                .into_any_element()
        } else {
            let id = match phase {
                Phase::Idle => "notice-comes",
                _ => "capsule-comes",
            };
            place
                .with_animation(id, time(200), move |place, way| {
                    at(place, 0., -14. * (1. - way), way)
                })
                .into_any_element()
        };
        let whole = div()
            .absolute()
            .at_start()
            .bottom_0()
            .w_full()
            .child(status)
            .child(place);
        deferred(whole).with_priority(OVER).into_any_element()
    }

    fn speaks(&self, wide: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let (paint, dark, rim) = (cx.paint(), is_dark(cx), Rim::of(cx));
        let (phase, busy) = (self.phase, self.phase.is_busy());
        let ground = match dark {
            true => paint.surface_tonal.opacity(0.94),
            false => paint.surface.opacity(0.92),
        };
        let level = if busy { 0. } else { self.ear.level };
        let turns = match phase {
            Phase::Transcribing | Phase::Polishing => ("rim-busy", 1050),
            _ => ("rim", 3200),
        };
        let colors: Colors = vec![
            (0., rim.blue),
            (0.22, rim.aqua),
            (0.46, rim.lilac),
            (0.68, rim.tertiary),
            (0.86, paint.primary),
            (1., rim.blue),
        ];
        let wheel = moves(turns.0, turns.1, cx, move |way| {
            rim::wheel(ROUND, None, colors.clone(), way).into_any_element()
        });
        let inner = row()
            .relative()
            .gap(px(14.))
            .px(px(16.))
            .py(px(12.))
            .rounded(px(ROUND - 2.))
            .bg(ground)
            .child(orb(phase, rim, cx))
            .child(self.body(rim, level, cx))
            .child(self.buttons(cx));
        let shadow = |down, blur, share| shade(down, blur, gpui::black().opacity(share));
        div()
            .id("voice-summon")
            .role(Role::Region)
            .aria_label(cx.text("copilot.voiceSummon.title"))
            .relative()
            .w(wide)
            .child(halo(rim, if dark { 0.34 } else { 0.44 }, level))
            .child(
                div()
                    .relative()
                    .p(px(2.))
                    .rounded(px(ROUND))
                    .shadow(vec![shadow(6., 18., 0.24), shadow(0., 1., 0.12)])
                    .child(wheel)
                    .child(inner),
            )
            .named("voice-summon")
            .into_any_element()
    }

    fn body(&self, rim: Rim, level: f32, cx: &App) -> Div {
        let paint = cx.paint();
        let (phase, busy) = (self.phase, self.phase.is_busy());
        let second = seconds(self.ear.heard) as u64;
        let time = format!("{}:{:02}", second / 60, second % 60);
        let about = (!self.about.is_empty()).then(|| {
            let (ground, line) = match is_dark(cx) {
                true => (paint.surface_container_high, paint.divider_soft),
                false => (paint.surface_container_low, paint.outline_variant),
            };
            row()
                .id("voice-summon-about")
                .max_w(px(210.))
                .min_w_0()
                .px(px(8.))
                .py(px(1.))
                .rounded_full()
                .border_1()
                .border_color(line)
                .bg(ground)
                .text_color(paint.on_surface_variant)
                .child(div().min_w_0().truncate().child(cut(self.about.clone())))
                .tip(self.about.clone())
        });
        let agent = self.who.read(cx).agent.as_ref();
        let hint = match (phase, agent) {
            _ if busy => cx.text("copilot.voiceSummon.handoffHint"),
            (Phase::Locked, _) => cx.text("copilot.voiceSummon.lockedHint"),
            (_, Some(agent)) if !agent.name.is_empty() => cx.text_with(
                "copilot.voiceSummon.holdHintNamed",
                &[("name", (&agent.name).into())],
            ),
            _ => cx.text("copilot.voiceSummon.holdHint"),
        };
        column()
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .text_size(px(12.))
            .line_height(px(16.))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        div()
                            .font_weight(MEDIUM)
                            .text_color(paint.primary)
                            .says(cx.text(phase.text())),
                    )
                    .child(wave(busy, level, rim, cx))
                    .child(
                        div()
                            .font_weight(MEDIUM)
                            .text_color(paint.on_surface_variant)
                            .says(time),
                    )
                    .children(about),
            )
            .children((!self.words.is_empty()).then(|| {
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(paint.on_surface)
                    .says(self.words.clone())
            }))
            .child(div().text_color(paint.on_surface_variant).says(hint))
    }

    fn buttons(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (busy, locked) = (self.phase.is_busy(), self.phase == Phase::Locked);
        let plain = |button: Button, cx: &App| {
            let clear = gpui::transparent_black();
            colored(
                button,
                clear,
                paint.state_hover,
                paint.on_surface_variant,
                cx,
            )
            .border_1()
            .border_color(paint.outline_variant)
        };
        let lock = (!busy).then(|| {
            let icon = if locked { "lock" } else { "lock_open" };
            let button = round("voice-lock", icon, cx.text("copilot.voiceSummon.lock"));
            let button = match locked {
                true => {
                    let (ground, ink) = (paint.primary_container, paint.on_primary_container);
                    colored(button, ground, ground, ink, cx)
                }
                false => plain(button, cx),
            };
            button
                .toggled(locked)
                .on_click(cx.listener(|this, _, _, _| this.summon.lock()))
                .named("voice-lock")
        });
        let cancel = round("voice-cancel", "close", cx.text("copilot.hear.cancel"));
        let cancel = plain(cancel, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.summon.reset();
                this.cancel(cx);
            }))
            .named("voice-cancel");
        let send = round("voice-send", "send", cx.text("copilot.hear.send"));
        let darker = mix(paint.primary, gpui::black(), 0.08);
        let send = colored(send, paint.primary, darker, paint.on_primary, cx)
            .disabled(busy)
            .on_click(cx.listener(|this, _, window, cx| {
                this.summon.reset();
                this.finish(true, window, cx);
            }));
        let send = div()
            .relative()
            .when(busy, |place| place.opacity(0.45))
            .child(send)
            .named("voice-send");
        row()
            .flex_none()
            .gap(px(6.))
            .children(lock)
            .child(cancel)
            .child(send)
    }

    /// What is said afterwards, for a moment or until it is closed.
    fn noted(&self, text: &SharedString, is_trouble: bool, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let ink = match is_trouble {
            true => paint.on_error_container,
            false => paint.on_surface,
        };
        // In the dark a trouble has the ground of any other, as on the page.
        let (ground, line) = match (is_dark(cx), is_trouble) {
            (true, _) => (paint.surface_tonal, paint.divider_soft),
            (_, true) => (paint.error_container, paint.error),
            _ => (paint.surface, paint.outline_variant),
        };
        let close = round("voice-dismiss", "close", cx.text("copilot.dismiss"));
        let close = colored(close, gpui::transparent_black(), paint.state_hover, ink, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.notice = None;
                cx.notify();
            }))
            .named("voice-dismiss");
        let shadow = |down, blur, share| shade(down, blur, gpui::black().opacity(share));
        row()
            .id(ElementId::from("voice-summon-notice"))
            .role(if is_trouble {
                Role::Alert
            } else {
                Role::Status
            })
            .relative()
            .gap(px(10.))
            .py(px(10.))
            .ps(px(16.))
            .pe(px(10.))
            .rounded(px(24.))
            .border_1()
            .border_color(line)
            .bg(ground)
            .text_color(ink)
            .text_size(px(13.))
            .line_height(px(18.))
            .shadow(vec![shadow(6., 18., 0.24), shadow(0., 1., 0.12)])
            .child(div().flex_1().min_w_0().says(text.clone()))
            .child(close)
            .named("voice-summon-notice")
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_goes_through_its_stops() {
        let stops = [(0., 0.), (0.35, 8.), (0.7, -7.), (1., 0.)];
        for (at, value) in stops {
            assert!((along(&stops, at) - value).abs() < 0.001, "{at}");
        }
        assert!((along(&stops, 0.175) - 4.).abs() < 0.001);
        assert!(eased(0.).abs() < 0.001 && (eased(1.) - 1.).abs() < 0.001);
        assert!(eased(0.3) > 0.6);
    }
}

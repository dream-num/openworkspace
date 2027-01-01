//! The menu under the person's picture: who they are here, do not disturb, the settings, light or dark, their other
//! organizations and workspaces, help and signing out. The page's is `AccountPanel` of `platform/client-core`.

use crate::{
    feedback,
    settings::{Invitation, Settings, Standing},
    shell::{Appearance, Elsewhere},
};
use gpui::{
    App, ClickEvent, Context, Entity, FontWeight, Pixels, Role, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::{
    button::{ButtonCustomVariant, ButtonVariants},
    popover::{Popover, PopoverState},
};
use ows_client::{Known, workspaces};
use ows_ui::{
    Named, Paints, Route, Sides, When, Words, Workspace,
    brand::{self, Which},
    open,
    parts::{
        Pressed, Worded, base_button, column, quiet as small, row, shade, small_button, symbol,
    },
    people::person,
    pieces,
    quiet::{self, Quiet},
    tip::Tip,
    workspace::open_in_browser,
};

/// How far the menu stands from the rail, whose places stay in sight.
const AWAY: f32 = 8.;

/// The person's picture at the foot of the rail, with a moon on it while nothing disturbs them. It is `wide` where the
/// person's name stands beside it.
pub fn account_button(
    own: &Entity<Settings>,
    administers: bool,
    wide: Option<Pixels>,
    rail: Pixels,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let own = own.clone();
    let me = Workspace::of(cx).me.user.clone();
    let quiet = Quiet::of(cx);
    let until = quiet.read(cx).until(cx.clock());
    let paint = cx.paint();
    let label = match until {
        Some(_) => format!("{}, {}", me.name, cx.text("ui.quiet.on")),
        None => me.name.clone(),
    };
    let moon = until.map(|_| {
        row()
            .justify_center()
            .absolute()
            .ends_at(px(-3.))
            .bottom(px(-3.))
            .size(px(14.))
            .rounded_full()
            .bg(paint.chrome)
            .text_color(paint.on_chrome)
            .child(symbol("bedtime").size(px(11.)))
            .named("quiet-moon")
    });
    let on = paint.on_chrome;
    let keys = own.read(cx).menu.clone();
    let size = if wide.is_some() { 26. } else { 30. };
    let picture = person(&me.id, me.name.clone(), me.picture, size, cx);
    let picture = picture.plain().square();
    let picture = div().relative().child(picture).children(moon);
    // It stands in the middle of the rail.
    let away = (rail - wide.unwrap_or(px(36.))) / 2. + px(AWAY);
    let button = base_button("me")
        .custom(
            ButtonCustomVariant::new(cx)
                .foreground(on)
                .hover(on.opacity(0.14))
                .active(on.opacity(0.24)),
        )
        .h(px(36.))
        .w(wide.unwrap_or(px(36.)))
        .p(px(3.))
        .rounded(px(8.))
        .accessibility_label(SharedString::from(label))
        .child(match wide {
            None => picture,
            Some(wide) => row().w(wide - px(14.)).gap(px(8.)).child(picture).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14.))
                    .child(ows_ui::cut::cut(me.name)),
            ),
        });
    div().relative().named("me").child(
        Popover::new("me-menu")
            .anchor(gpui::Anchor::LeftCenter)
            .offset(away)
            .p(px(0.))
            .rounded(px(10.))
            // In the dark a shadow alone does not end it.
            .border_1()
            .border_color(cx.paint().outline_variant)
            .shadow(vec![
                shade(8., 32., gpui::black().opacity(0.3)),
                shade(1., 4., gpui::black().opacity(0.18)),
            ])
            .trigger(button)
            .track_focus(&keys)
            .on_open_change({
                let own = own.clone();
                move |open, _, cx| {
                    // It may have been changed on another device, or on the page.
                    if *open {
                        Quiet::of(cx).update(cx, |quiet, cx| quiet.read(cx));
                        own.update(cx, |own, cx| own.read_standing(cx));
                    }
                }
            })
            .content(move |_, window, cx| menu(&own, administers, window, cx)),
    )
}

/// What stands in the menu. The arrows go from line to line, as in every menu.
fn menu(
    own: &Entity<Settings>,
    administers: bool,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> impl IntoElement + use<> {
    let line = |id: &'static str, icon: &str, label: &str, cx: &App| {
        let paint = cx.paint();
        plain(icon, label, cx)
            .id(id)
            .role(Role::MenuItem)
            .aria_label(cx.text(label))
            .relative()
            .min_h(px(40.))
            .px(px(14.))
            .gap(px(12.))
            .rounded(px(8.))
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.state_hover))
    };
    let own = own.clone();
    let (keys, standing) = (own.read(cx).menu.clone(), own.read(cx).standing.clone());
    let person = who(&standing, window, cx);
    let quiets = Workspace::of(cx).has("notifications").then(|| {
        let left = disturb(cx);
        let (label, name) = match left {
            Some(_) => ("ui.quiet.on", "account-quiet on"),
            None => ("ui.quiet", "account-quiet"),
        };
        line("quiet", "bedtime", label, cx)
            .when_some(left, |line, left| {
                let said = format!("{}, {left}", cx.text(label));
                line.aria_label(said).child(small(left, cx))
            })
            // It opens a choice of how long.
            .child(onward(cx))
            .named(name)
            .on_click(cx.listener(|menu, _, window, cx| {
                menu.dismiss(window, cx);
                quiet::ask(window, cx);
            }))
    });
    // What the person has not done yet of what everyone is asked at first.
    let first = (standing.steps > 0).then(|| {
        let paint = cx.paint();
        let left = [("count", standing.steps.into())];
        let left = cx.text_with("shell.account.stepsLeft", &left);
        let count = row()
            .justify_center()
            .min_w(px(18.))
            .h(px(18.))
            .px(px(4.))
            .rounded_full()
            .bg(paint.primary_container)
            .text_color(paint.on_primary_container)
            .text_size(px(11.))
            .font_weight(ows_ui::MEDIUM)
            .says(standing.steps.to_string());
        let label = "shell.account.firstTime";
        line("first-time", "checklist", label, cx)
            .aria_label(format!("{}, {left}", cx.text(label)))
            .child(count)
            .child(onward(cx))
            .tip(left)
            .named("account-first-time")
            .on_click(cx.listener(|menu, _, window, cx| {
                menu.dismiss(window, cx);
                open(Route::of(["onboarding"]), window, cx);
            }))
    });
    let settings = line("settings", "settings", "shell.settings", cx)
        .child(onward(cx))
        .named("account-settings")
        .on_click(cx.listener(|menu, _, window, cx| {
            menu.dismiss(window, cx);
            open(Route::of(["settings", "personal"]), window, cx);
        }));
    // Assistants and programs of the person's own, where the workspace lets them in.
    let connect = Workspace::of(cx).has("identity") && !standing.is_guest;
    let connect = connect.then(|| {
        line("connect", "terminal", "shell.settings.connect", cx)
            .child(onward(cx))
            .named("account-connect")
            .on_click(cx.listener(|menu, _, window, cx| {
                menu.dismiss(window, cx);
                open(Route::of(["connect"]), window, cx);
            }))
    });
    // What is about the whole organization is done on its own page.
    let admin = administers.then(|| {
        line("admin", "admin_panel_settings", "shell.admin", cx)
            .child(away(cx))
            .named("account-admin")
            .on_click(cx.listener(|menu, _, window, cx| {
                menu.dismiss(window, cx);
                open_in_browser(&Route::of(["admin"]), cx);
            }))
    });
    let help = line("help", "help", "shell.help", cx)
        .child(onward(cx))
        .named("account-help")
        .on_click(cx.listener(|menu, _, window, cx| {
            menu.dismiss(window, cx);
            open(Route::of(["help"]), window, cx);
        }));
    let guide = line("guide", "explore", "shell.help.guide", cx)
        .child(onward(cx))
        .named("account-guide")
        .on_click(cx.listener(|menu, _, window, cx| {
            menu.dismiss(window, cx);
            open(Route::of(["help"]).with("tab", "guides"), window, cx);
        }));
    let feedback = line("feedback", "add_comment", "shell.feedback", cx)
        .named("account-feedback")
        .on_click(cx.listener(|menu, _, window, cx| {
            menu.dismiss(window, cx);
            feedback::ask(window, cx);
        }));
    let leaving = own.clone();
    let label = if here_is_personal(cx) {
        "shell.local.leave"
    } else {
        "shell.account.signOut"
    };
    let leave = line("leave", "logout", label, cx)
        .named("account-leave")
        .on_click(cx.listener(move |menu, _, window, cx| {
            menu.dismiss(window, cx);
            leaving.update(cx, |own, cx| own.sign_out(window, cx));
        }));
    let organizations = organizations(&own, window, cx);
    let workspaces = workspaces(&own, cx);
    let invitations = own.read(cx).elsewhere.invitations.clone();
    let invitations = invitations.into_iter();
    let invitations: Vec<_> = invitations.map(|one| invitation(one, &own, cx)).collect();
    let ink = cx.paint().divider_soft;
    let apart = || div().my(px(6.)).h(px(1.)).bg(ink);
    column()
        .id("account-menu")
        .role(Role::Menu)
        .track_focus(&keys)
        .w(px(360.))
        .max_h(window.viewport_size().height - px(24.))
        .overflow_y_scroll()
        .p(px(8.))
        .on_key_down(|event, window, cx| match event.keystroke.key.as_str() {
            "down" => window.focus_next(cx),
            "up" => window.focus_prev(cx),
            _ => {}
        })
        .child(person)
        .child(div().h(px(6.)))
        .children(quiets)
        .children(first)
        .child(settings)
        .children(connect)
        .child(modes(cx))
        .children(organizations)
        .children(invitations)
        .child(workspaces)
        .child(apart())
        .children(admin)
        .child(help)
        .child(guide)
        .child(feedback)
        .child(apart())
        .child(leave)
}

/// Whether the workspace that is open runs on this computer.
pub(crate) fn here_is_local(cx: &App) -> bool {
    let here = Workspace::of(cx);
    workspaces::of(&here.store, here.api.address()).is_some_and(|here| here.local)
}

/// Only legacy workspaces have no account to sign out of.
pub(crate) fn here_is_personal(cx: &App) -> bool {
    let here = Workspace::of(cx);
    workspaces::of(&here.store, here.api.address())
        .is_some_and(|known| known.local && known.account.is_none())
}

/// One of a list of places the person can work in.
fn place(icon: &str, ink: gpui::Hsla, name: String) -> gpui::Div {
    row()
        .min_h(px(36.))
        .px(px(14.))
        .gap(px(12.))
        .rounded(px(8.))
        .child(symbol(icon).size(px(20.)).text_color(ink))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(ows_ui::cut::cut(name)),
        )
}
fn places(title: SharedString, cx: &App) -> gpui::Div {
    let paint = cx.paint();
    column()
        .mt(px(6.))
        .pt(px(6.))
        .border_t_1()
        .border_color(paint.divider_soft)
        .child(
            div()
                .px(px(14.))
                .py(px(6.))
                .text_size(px(13.))
                .line_height(px(20.))
                .font_weight(ows_ui::MEDIUM)
                .text_color(paint.on_surface_variant)
                .says(title),
        )
}

fn goes(
    own: &Entity<Settings>,
    to: Elsewhere,
    cx: &mut Context<PopoverState>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
    let (own, menu) = (own.clone(), cx.entity());
    move |_, window, cx| {
        menu.update(cx, |menu, cx| menu.dismiss(window, cx));
        own.update(cx, |own, cx| own.go_elsewhere(to.clone(), window, cx));
    }
}

/// The workspaces the person is signed in to on this computer, and the way to another one. Each is a server of its own,
/// while the organizations over them are all in the one that is open.
fn workspaces(own: &Entity<Settings>, cx: &mut Context<PopoverState>) -> gpui::Div {
    let paint = cx.paint();
    let here = Workspace::of(cx);
    let (address, name) = (here.api.address().clone(), here.me.workspace.clone());
    let all = workspaces::all(&here.store);
    let named = |one: &Known, cx: &App| match one.local {
        true => cx.text("shell.local.title").to_string(),
        false => one.name(),
    };
    let pressed = |line: gpui::Div, id: String, label: String| {
        line.id(SharedString::from(id.clone()))
            .role(Role::MenuItem)
            .aria_label(label)
            .relative()
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.state_hover))
            .named(format!("account {id}"))
    };
    let add = cx.text("shell.account.addWorkspace");
    let add = pressed(
        place("add", paint.on_surface_variant, add.to_string()),
        "add workspace".into(),
        add.to_string(),
    )
    .on_click(goes(own, Elsewhere::New, cx));
    let others: Vec<_> = all.iter().filter(|one| one.address != address).collect();
    if others.is_empty() {
        return column()
            .mt(px(6.))
            .pt(px(6.))
            .border_t_1()
            .border_color(paint.divider_soft)
            .child(add.min_h(px(40.)));
    }
    let same = |name: &str| all.iter().filter(|one| one.name() == name).count() > 1;
    let others: Vec<_> = others
        .into_iter()
        .map(|one| {
            let name = named(one, cx);
            let icon = if one.local { "computer" } else { "language" };
            // Two organizations of one name are told apart by where they are.
            let address = (!one.local && same(&one.name()))
                .then(|| small(one.address.name(), cx).max_w(px(150.)).truncate());
            let line = place(icon, paint.on_surface_variant, name.clone()).children(address);
            pressed(line, format!("workspace {}", one.address.name()), name).on_click(goes(
                own,
                Elsewhere::Known(one.clone()),
                cx,
            ))
        })
        .collect();
    let open = all.iter().find(|one| one.address == address);
    let open = match open {
        Some(one) => named(one, cx),
        None => name.map_or_else(|| address.name(), |here| here.name),
    };
    places(cx.text("shell.account.workspaces"), cx)
        .child(place("check", paint.primary, open).font_weight(ows_ui::MEDIUM))
        .children(others)
        .child(add)
        .child(
            small(cx.text("shell.account.workspaces.lead"), cx)
                .px(px(14.))
                .pt(px(2.))
                .pb(px(6.)),
        )
}

/// The organizations of the person, where there is more than the one that is open.
fn organizations(
    own: &Entity<Settings>,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> Option<gpui::Div> {
    let others = own.read(cx).others(cx);
    let here = Workspace::of(cx).me.workspace.clone();
    let here = here.filter(|_| !others.is_empty())?;
    let paint = cx.paint();
    let mark = brand::mark(Which::Mark, 20., window, cx);
    let others = others.into_iter().map(|one| {
        let own = own.clone();
        place("corporate_fare", paint.on_surface_variant, one.name.clone())
            .id(SharedString::from(format!("organization {}", one.id)))
            .role(Role::MenuItem)
            .aria_label(one.name)
            .relative()
            .pressed(paint.focus_ring)
            .hover(|line| line.bg(paint.state_hover))
            .named(format!("account organization {}", one.id))
            .on_click(cx.listener(move |menu, _, window, cx| {
                menu.dismiss(window, cx);
                own.update(cx, |own, cx| own.work_in(one.id.clone(), window, cx));
            }))
    });
    let others: Vec<_> = others.collect();
    Some(
        places(cx.text("shell.account.organizations"), cx)
            .child(
                place("check", paint.primary, here.name)
                    .font_weight(ows_ui::MEDIUM)
                    .children(mark),
            )
            .children(others),
    )
}

/// An organization that invites the person, and the two answers.
fn invitation(
    invited: Invitation,
    own: &Entity<Settings>,
    cx: &mut Context<PopoverState>,
) -> impl IntoElement + use<> {
    let paint = cx.paint();
    let names = [
        ("name", invited.invited_by_name.clone().into()),
        ("organization", invited.workspace_name.clone().into()),
    ];
    let text = cx.text_with("shell.account.invitedBy", &names);
    let key = |what: &str| SharedString::from(format!("{what} {}", invited.id));
    let decline = small_button(key("decline"))
        .ghost()
        .worded(cx.text("shell.account.decline"))
        .named("account-decline")
        .on_click(cx.listener({
            let (own, invited) = (own.clone(), invited.clone());
            move |_, _, window, cx| {
                own.update(cx, |own, cx| own.decline(&invited, window, cx));
            }
        }));
    let join = small_button(key("join"))
        .primary()
        .worded(cx.text("shell.account.join"))
        .named("account-join")
        .on_click(cx.listener({
            let own = own.clone();
            move |menu, _, window, cx| {
                menu.dismiss(window, cx);
                let invited = invited.clone();
                own.update(cx, |own, cx| own.accept(invited, window, cx));
            }
        }));
    let words = column()
        .flex_1()
        .min_w_0()
        .gap(px(4.))
        .child(div().line_height(px(20.)).says(text))
        .child(
            row()
                .justify_to_end()
                .gap(px(8.))
                .child(decline)
                .child(join),
        );
    div()
        .along()
        .mt(px(12.))
        .p(px(14.))
        .gap(px(12.))
        .rounded(px(10.))
        .border_1()
        .border_color(paint.outline_variant)
        .child(
            symbol("forward_to_inbox")
                .size(px(20.))
                .text_color(paint.primary),
        )
        .child(words)
}

/// A line of the menu: its icon and its name.
fn plain(icon: &str, label: &str, cx: &App) -> gpui::Div {
    let ink = cx.paint().on_surface_variant;
    row()
        .child(symbol(icon).size(px(20.)).text_color(ink))
        .child(div().flex_1().min_w_0().says(cx.text(label)))
}
/// It leads to a place in the window.
fn onward(cx: &App) -> gpui_component::Icon {
    symbol("chevron_right")
        .size(px(16.))
        .text_color(cx.paint().on_surface_variant)
}
/// It leads to the page in the browser.
fn away(cx: &App) -> gpui_component::Icon {
    symbol("open_in_new")
        .size(px(16.))
        .text_color(cx.paint().on_surface_variant)
}

/// Light, dark, or as the system is. The menu stays open, so that both can be looked at.
fn modes(cx: &mut App) -> impl IntoElement + use<> {
    let kept = Appearance::kept(&Workspace::of(cx).store).dark;
    let modes = [
        ("shell.look.auto", "computer", None),
        ("shell.look.light", "light_mode", Some(false)),
        ("shell.look.dark", "bedtime", Some(true)),
    ];
    pieces::segments(cx)
        .mx(px(10.))
        .my(px(8.))
        .children(modes.map(|(label, icon, dark)| {
            let words = cx.text(label);
            pieces::segment(label, "", kept == dark, cx)
                // Each as wide as its words ask, with the same room around them.
                .flex_auto()
                .px(px(4.))
                .justify_center()
                .aria_label(words.clone())
                .child(symbol(icon).size(px(16.)))
                .says(words)
                .named(format!("account {label}"))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let store = Workspace::of(cx).store.clone();
                    let mut look = Appearance::kept(&store);
                    look.dark = dark;
                    look.keep(&store);
                    look.apply(cx);
                    cx.refresh_windows();
                })
        }))
}

/// What the person is in their organization, in words. A kind this version does not know is said by nobody.
fn role_of(role: &str) -> Option<&'static str> {
    Some(match role {
        "owner" => "shell.account.role.owner",
        "admin" => "shell.account.role.admin",
        "member" => "shell.account.role.member",
        "guest" => "shell.account.role.guest",
        _ => return None,
    })
}

/// Who is signed in, and where, on a card of the palette's color. It leads to the account.
fn who(
    standing: &Standing,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> impl IntoElement + use<> {
    let me = Workspace::of(cx).me.clone();
    let mark = brand::mark(Which::Mark, 16., window, cx);
    let name = brand::name(cx);
    let paint = cx.paint();
    let place = me.workspace.map(|here| {
        let role = role_of(&here.role).map(|role| {
            div()
                .flex_none()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(4.))
                .bg(paint.primary_container)
                .text_size(px(11.))
                .line_height(px(16.))
                .font_weight(ows_ui::MEDIUM)
                .text_color(paint.on_primary_container)
                .says(cx.text(role))
        });
        row()
            .gap(px(5.))
            .child(match mark {
                Some(mark) => mark,
                None => symbol("corporate_fare").size(px(14.)).into_any_element(),
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(ows_ui::cut::cut(name.unwrap_or(here.name.into()))),
            )
            .children(role.map(|role| div().ps(px(3.)).child(role)))
    });
    let details = standing.details.clone().map(|details| {
        div()
            .pt(px(2.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(paint.on_surface_variant)
            .says(details)
    });
    row()
        .id("person")
        .role(Role::MenuItem)
        .aria_label(me.user.name.clone())
        .relative()
        .w_full()
        .gap(px(12.))
        .p(px(14.))
        .rounded(px(8.))
        .bg(paint.primary.opacity(0.06))
        .pressed(paint.focus_ring)
        .hover(|card| card.bg(paint.primary.opacity(0.12)))
        .on_click(cx.listener(|menu, _, window, cx| {
            menu.dismiss(window, cx);
            open(Route::of(["settings", "personal"]), window, cx);
        }))
        .child(
            person(&me.user.id, me.user.name.clone(), me.user.picture, 52., cx)
                .plain()
                .square(),
        )
        .child(
            column()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(16.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::BOLD)
                        .child(ows_ui::cut::cut(me.user.name)),
                )
                .children(me.user.email.map(|email| small(email, cx).truncate()))
                .children(place.map(|place| {
                    place
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(paint.on_surface_variant)
                }))
                .children(details),
        )
        .named("account-person")
}

/// How long nothing disturbs the person yet, where that is so now.
fn disturb(cx: &mut App) -> Option<SharedString> {
    let quiet = Quiet::of(cx);
    let until = quiet.read(cx).until(cx.clock());
    until.map(|until| quiet::left(cx, until))
}

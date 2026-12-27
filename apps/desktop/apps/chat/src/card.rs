//! Files in messages and lists: pictures as they are, everything else as a card, and what can be done with them.

use crate::{capture::film, marks, resource, viewer, wire::Attachment};
use gpui::{
    AnyElement, App, ClickEvent, Div, Entity, Img, IntoElement, ParentElement, SharedString,
    Stateful, Styled, Window, div, prelude::*, px,
};
use gpui_component::tooltip::Tooltip;
use ows_api::chat;
use ows_client::transfer;
use ows_ui::{
    Named, Paints, Route, Words, Workspace, files, open,
    parts::{column, large, lifted, quiet, row, symbol, tiny_icon_button, toast, toast_problem},
    picture::picture,
    voice::Player,
    when, work,
};
use std::{path::Path, rc::Rc};

/// Where a file opens: in the app that shows it.
pub fn route_of(file: &str, kind: &str) -> Route {
    if kind == "folder" {
        Route::of(["drive", "folder", file])
    } else {
        Route::of(["file", file])
    }
}
fn has(file: &chat::message_get::File) -> bool {
    file.state == "ok"
}
pub fn name_of(file: &chat::message_get::File, cx: &App) -> SharedString {
    let name = file.name.clone().map(SharedString::from);
    name.unwrap_or_else(|| cx.text("chat.file.unavailable"))
}
fn is_upload(file: &chat::message_get::File) -> bool {
    file.kind.as_deref() == Some("upload")
}
/// The path of a file's picture, where it is one.
pub fn picture_of(file: &chat::message_get::File) -> Option<String> {
    let kind = file.media_type.as_deref().unwrap_or_default();
    let is_picture = has(file) && is_upload(file) && kind.starts_with("image/");
    is_picture.then(|| {
        file.preview
            .clone()
            .unwrap_or_else(|| transfer::content_of(&file.id))
    })
}
/// Whether a file is sound that was attached, which is played where it stands.
pub fn is_sound(file: &chat::message_get::File) -> bool {
    let kind = file.media_type.as_deref().unwrap_or_default();
    has(file) && is_upload(file) && kind.starts_with("audio/")
}
fn is_video(file: &chat::message_get::File) -> bool {
    let kind = file.media_type.as_deref().unwrap_or_default();
    has(file) && is_upload(file) && kind.starts_with("video/")
}
/// What kind of file it is, and how large.
pub fn about(file: &chat::message_get::File, cx: &App) -> SharedString {
    if !has(file) {
        return cx.text("chat.file.noAccess");
    }
    let kind = format!("chat.kind.{}", file.kind.as_deref().unwrap_or("upload"));
    let kind = cx
        .language()
        .text_if(&kind)
        .unwrap_or_else(|| cx.text("chat.kind.upload"));
    match file.size {
        Some(size) if is_upload(file) => {
            format!("{kind} \u{b7} {}", when::size(size as i64)).into()
        }
        _ => kind,
    }
}

/// Saves a file on this computer, where the person says.
pub fn save(id: &str, name: &str, window: &mut Window, cx: &mut App) {
    let id = id.to_owned();
    let api = Workspace::of(cx).api.clone();
    // The question where to save belongs to a view of its own: a card has none. The answer holds on to it, for
    // nobody else does.
    let keeper = cx.new(|_| Keeper);
    let kept = keeper.clone();
    keeper.update(cx, |_, cx| {
        files::place(name, window, cx, move |_, to, window, cx| {
            let saved = work::aside(move || {
                let route = transfer::content_of(&id);
                transfer::download(&api, &route, Path::new(&to), |_, _| true)
            });
            cx.spawn_in(window, async move |_, cx| {
                let Ok(answer) = saved.await else { return };
                let _ = cx.update(|window, cx| match answer {
                    Ok(_) => toast(cx.text("chat.file.saved"), window, cx),
                    Err(error) => toast_problem(&error, window, cx),
                });
                drop(kept);
            })
            .detach();
        });
    });
}
struct Keeper;

/// What a click on a file does: a picture or a text is shown here, everything else opens in the app it belongs to.
fn open_file(file: &chat::message_get::File, window: &mut Window, cx: &mut App) {
    let name = name_of(file, cx);
    let kind = file.media_type.as_deref();
    if has(file) && is_upload(file) && viewer::shows(&name, kind) {
        viewer::show(&file.id, name, kind, window, cx);
    } else if has(file) {
        let kind = file.kind.as_deref().unwrap_or_default();
        if !kind.is_empty() && !is_upload(file) {
            Workspace::expect_file(&file.id, &name, kind, cx);
        }
        open(route_of(&file.id, kind), window, cx);
    }
}

/// A file as a line: its icon, its name and what is known of it. A click opens it.
pub fn line(file: &chat::message_get::File, lead: SharedString, cx: &App) -> Stateful<Div> {
    let name = name_of(file, cx);
    let opened = file.clone();
    let there = has(file);
    let icon = resource::icon(&card_of(file), 20., cx);
    let saves = (there && is_upload(file)).then(|| save_button(file, cx));
    row()
        .id(SharedString::from(format!("file {} {lead}", file.id)))
        .relative()
        .w_full()
        .gap(px(12.))
        .px(px(16.))
        .py(px(6.))
        .when(there, |line| {
            line.cursor_pointer()
                .hover(|line| line.bg(cx.paint().state_hover))
                .on_click(move |_: &ClickEvent, window, cx| open_file(&opened, window, cx))
        })
        .child(icon)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(ows_ui::cut::cut(name.clone())))
                .child(quiet(lead, cx).truncate()),
        )
        .children(saves)
}
fn save_button(file: &chat::message_get::File, cx: &App) -> AnyElement {
    let (saved, name) = (file.id.clone(), name_of(file, cx));
    let named = format!("save {name}");
    tiny_icon_button(
        SharedString::from(format!("save {}", file.id)),
        "download",
        cx.text("chat.media.download"),
    )
    .on_click(move |_, window, cx| {
        cx.stop_propagation();
        save(&saved, &name, window, cx);
    })
    .named(named)
    .into_any_element()
}

/// Says of a file that a model made something in it.
fn machine_mark(file: &Attachment, cx: &App) -> Option<AnyElement> {
    let means = cx.text("chat.aiDisclosure.fileMeans");
    file.machine_made().then(|| {
        let mark = marks::note(cx.text("chat.aiDisclosure.containsAi"), cx)
            .bg(cx.paint().secondary_container)
            .text_color(cx.paint().on_secondary_container)
            .id("machine-made")
            .relative()
            .tooltip(move |window, cx| Tooltip::new(means.clone()).build(window, cx))
            .named("machine-made");
        row().child(mark).into_any_element()
    })
}

/// A picture in its own proportions, as large as it is and no larger than `most`.
fn fitted(path: &str, most: (f32, f32), window: &mut Window, cx: &mut App) -> Option<Img> {
    let (wide, high) = resource::size_of(path, window, cx)?;
    let share = (most.0 / wide).min(most.1 / high).min(1.);
    let shown = picture(path, window, cx)?;
    Some(shown.w(px(wide * share)).h(px(high * share)))
}

/// What the card says of a file that has none of its own.
fn card_of(file: &chat::message_get::File) -> chat::message_get::Card {
    if let Some(card) = &file.card {
        return card.clone();
    }
    let mut card = chat::message_get::Card::default();
    card.r#ref.r#type = "drive.file".into();
    card.r#ref.id = file.id.clone();
    card.state = file.state.clone();
    card.name = file.name.clone();
    card.kind = file.kind.clone();
    card
}

/// A video: its first picture where the workspace has one, and the sign that it plays. It plays where it stands, and
/// opens as any other file where this computer cannot play it. One that was recorded for the conversation says so, and
/// how long it is.
fn film(
    file: &Attachment,
    clip: Option<f64>,
    access: Option<AnyElement>,
    among: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let paint = cx.paint();
    let name = name_of(file, cx);
    let label = cx.text_with(
        "chat.media.playVideo",
        &[("name", (&name.to_string()).into())],
    );
    let clip = clip.map(|seconds| {
        let time = [("time", (&when::length(seconds.round() as i64)).into())];
        row()
            .gap(px(6.))
            .child(symbol("videocam").size(px(16.)).flex_none())
            .child(quiet(cx.text_with("chat.video.label", &time), cx).text_size(px(12.)))
            .text_color(paint.on_surface_variant)
    });
    let poster = file.preview.as_ref();
    let poster = poster.and_then(|path| picture(path, window, cx));
    let poster = poster.map(|shown| {
        shown
            .absolute()
            .inset_0()
            .size_full()
            .rounded(px(12.))
            .object_fit(gpui::ObjectFit::Cover)
    });
    let play = row()
        .size(px(56.))
        .justify_center()
        .rounded_full()
        .bg(paint.primary)
        .shadow(lifted())
        .child(large("play_arrow-fill").size(px(24.)))
        .text_color(paint.on_primary);
    let size = file.size.map(|size| {
        div()
            .absolute()
            .bottom(px(8.))
            .right(px(8.))
            .px(px(8.))
            .py(px(2.))
            .rounded_full()
            .bg(gpui::black().opacity(0.72))
            .text_color(gpui::white())
            .text_size(px(11.))
            .line_height(px(16.))
            .child(when::size(size as i64))
    });
    let tools = row()
        .absolute()
        .top(px(8.))
        .right(px(8.))
        .rounded(px(6.))
        .bg(paint.surface)
        .shadow(lifted())
        .opacity(0.)
        .group_hover("picture", |tools| tools.opacity(1.))
        .child(save_button(file, cx));
    let shown = film::of(&file.id, window, cx);
    let (player, coming) = (shown.read(cx).player(), shown.read(cx).progress(cx));
    let stage = row()
        .id(SharedString::from(format!("film {}", file.id)))
        .group("picture")
        .relative()
        .w_full()
        .rounded(px(12.))
        .overflow_hidden()
        .bg(paint.surface_container);
    let opened = file.clone();
    let stage = match player {
        Some(player) => stage.child(player),
        None => stage
            .aspect_ratio(16. / 9.)
            .justify_center()
            .cursor_pointer()
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .tab_index(0)
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
            .on_click(move |_, window, cx| {
                let (file, size) = (opened.clone(), opened.size.map(|size| size as i64));
                let otherwise = Rc::new(move |window: &mut Window, cx: &mut App| {
                    open_file(&file, window, cx);
                });
                film::play(&shown, &opened.id, size, otherwise, window, cx);
            })
            .children(poster)
            .child(coming.unwrap_or_else(|| play.into_any_element()))
            .children(size),
    };
    let stage = stage.child(tools);
    column()
        .relative()
        .map(|film| match among {
            true => film.w_full(),
            false => film.w(px(400.)),
        })
        .max_w_full()
        .gap(px(4.))
        .children(clip)
        .child(stage)
        .children(machine_mark(file, cx))
        .children(access.map(|access| row().child(access)))
        .named(format!("film {name}"))
        .into_any_element()
}

/// What the message knows of a file beside what the file says.
pub struct Beside {
    /// How long a video is that was recorded for the message.
    pub clip: Option<f64>,
    pub access: Option<AnyElement>,
    /// It is one of several, which stand side by side.
    pub among: bool,
    /// How wide it may be.
    pub room: f32,
    /// What plays it, if it is a recording.
    pub player: Option<Entity<Player>>,
}

/// What plays a recording, on a ground of its own. Before it was fetched nobody knows how loud it is where.
fn deck(player: Entity<Player>, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let dots = (0..150).map(|_| {
        div()
            .size(px(3.))
            .flex_none()
            .rounded_full()
            .bg(paint.outline)
    });
    let line = (!player.read(cx).is_there()).then(|| {
        row()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .gap(px(3.))
            .children(dots)
    });
    row()
        // To play it is not to open the file.
        .id("deck")
        .on_click(|_, _, cx| cx.stop_propagation())
        .cursor_default()
        .mx(px(12.))
        .mb(px(10.))
        .min_h(px(40.))
        .px(px(6.))
        .gap(px(8.))
        .rounded(px(8.))
        .bg(paint.surface_container)
        .child(player)
        .children(line)
        .into_any_element()
}

/// A file as it stands in a message, alone or among others.
pub fn draw(file: &Attachment, more: Beside, window: &mut Window, cx: &mut App) -> AnyElement {
    let Beside {
        clip,
        access,
        among,
        room,
        player,
    } = more;
    let paint = cx.paint();
    let name = name_of(file, cx);
    let opened = file.clone();
    if is_video(file) {
        return film(file, clip, access, among, window, cx);
    }
    if let Some(path) = picture_of(file) {
        let shown = fitted(&path, (room.min(400.), 240.), window, cx);
        let shown = match shown {
            Some(picture) => div().child(picture.rounded(px(12.))),
            None => div()
                .w(px(240.))
                .h(px(160.))
                .rounded(px(12.))
                .bg(paint.surface_container),
        };
        // What can be done with it lies on it, and is seen while the pointer is there.
        let tools = row()
            .absolute()
            .top(px(8.))
            .right(px(8.))
            .rounded(px(6.))
            .bg(paint.surface)
            .shadow(lifted())
            .opacity(0.)
            .group_hover("picture", |tools| tools.opacity(1.))
            .child(save_button(file, cx));
        let notes = machine_mark(file, cx);
        return column()
            .id(SharedString::from(format!("picture {}", file.id)))
            .relative()
            .items_start()
            .gap(px(4.))
            .child(
                div()
                    .id("grow")
                    .group("picture")
                    .relative()
                    .cursor_pointer()
                    .child(shown)
                    .child(tools)
                    .tooltip({
                        let name = name.clone();
                        move |window, cx| Tooltip::new(name.clone()).build(window, cx)
                    })
                    .on_click(move |_, window, cx| open_file(&opened, window, cx)),
            )
            .children(notes)
            .children(access)
            .named(format!("picture {name}"))
            .into_any_element();
    }
    let card = card_of(file);
    let id = SharedString::from(format!("file {}", file.id));
    let named = format!("file {name}");
    if !has(file) {
        return div()
            .relative()
            .child(resource::shut(&card, id, None, cx))
            .named(named)
            .into_any_element();
    }
    let size = file.size.filter(|_| is_upload(file));
    let more = resource::Beside {
        among,
        access,
        player: player.map(|player| deck(player, cx)),
        notes: machine_mark(file, cx).into_iter().collect(),
        tools: is_upload(file)
            .then(|| save_button(file, cx))
            .into_iter()
            .collect(),
        size: size.map(|size| when::size(size as i64).into()),
    };
    resource::draw(
        &card,
        id,
        named,
        more,
        move |_, window, cx| open_file(&opened, window, cx),
        window,
        cx,
    )
}

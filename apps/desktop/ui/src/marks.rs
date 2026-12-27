//! The mark of each app, which is the page's own artwork (`interfaces/google/product-marks.svg` and the modules'
//! `product-mark.svg`) in the page's color. An app looks the same in the browser and here.

use crate::{
    look::{Look, Paints, hsla, over},
    parts::{row, sized, symbol},
};
use gpui::{AnyElement, App, Div, Hsla, IntoElement, Resource, Styled, img, prelude::*, px};

/// The mark of the agents in its own colors: the star the page has on its button and on "My agents".
pub const STAR: &str = "app-agent-color";

/// What an app is drawn with: the name of its shape, and its color. An app is asked for by its own id or by the one of
/// a module it is made of.
fn art(app: &str) -> (&'static str, u32) {
    match app {
        "admin" => ("app-admin", 0x465979ff),
        "agent" | "agents" | "copilot" | "models" => (STAR, 0x9a86fcff),
        "approvals" => ("app-approvals", 0x148b5bff),
        "base" => ("app-tables", 0xb37af6ff),
        "board" => ("app-whiteboard", 0xfd8b3fff),
        "calendar" => ("app-calendar", 0x3267daff),
        "chat" => ("app-chat", 0x1aab73ff),
        "company" | "knowledge" => ("app-company", 0x5069caff),
        "connect" => ("app-connect", 0x7746c0ff),
        "connections" => ("app-connections", 0x097f96ff),
        "contacts" => ("app-contacts", 0x4f89faff),
        "doc" | "office" => ("description-fill", 0x5c99ffff),
        "drive" | "files" | "exchange" => ("app-drive", 0x22a2b2ff),
        "flows" | "automation" => ("app-flows", 0xb37af6ff),
        "forms" => ("app-forms", 0x7746c0ff),
        "groups" | "organization" => ("app-groups", 0x7746c0ff),
        "mail" => ("app-mail", 0xf56858ff),
        "media" => ("app-media", 0xe878abff),
        "meet" | "minutes" | "recording" | "rtc" | "transcription" => ("app-meet", 0x097f96ff),
        "my-learning" => ("app-my-learning", 0x98602dff),
        "notifications" => ("app-notifications", 0xbc7510ff),
        "pdf" => ("picture_as_pdf-fill", 0xf56858ff),
        "projects" => ("app-projects", 0x3267daff),
        "requests" => ("app-requests", 0xbe8b4fff),
        "security" | "identity" => ("app-security", 0x148b5bff),
        "settings" => ("app-settings", 0x69799cff),
        "sheet" => ("app-sheets", 0x33ba70ff),
        "sites" => ("app-sites", 0x5069caff),
        "slide" => ("app-slides", 0xf0b211ff),
        "smartdoc" => ("app-smartdoc", 0x02b6caff),
        "sync" => ("cloud_sync-fill", 0x22a2b2ff),
        "tasks" | "todos" => ("app-tasks", 0x3267daff),
        "workbench" => ("space_dashboard-fill", 0x1a73e8ff),
        _ => ("apps", 0x69799cff),
    }
}
pub fn app_symbol(app: &str) -> &'static str {
    art(app).0
}
/// The same for a place that draws every app in one color, such as the rail: the agents' star has its own otherwise.
pub fn app_shape(app: &str) -> &'static str {
    match app_symbol(app) {
        STAR => "app-agent",
        name => name,
    }
}
/// An app's own color: apps are told apart at a glance.
pub fn app_color(app: &str) -> Hsla {
    hsla(art(app).1)
}

/// Whether artwork has colors of its own, and is no shape to be drawn in one.
fn is_colored(name: &str) -> bool {
    name == STAR || name.starts_with("file-")
}
/// The star of the agents by itself, as the button that opens the assistant has it.
pub fn star(size: f32) -> AnyElement {
    colored(STAR, size)
}
fn colored(name: &str, size: f32) -> AnyElement {
    let path = format!("symbols/{name}.svg");
    img(gpui::ImageSource::Resource(Resource::Embedded(path.into())))
        .size(px(size))
        .flex_none()
        .into_any_element()
}

/// The mark of a chat outside the workspace, such as Slack, in its own colors, and nothing for one that has none.
pub fn chat(platform: &str, size: f32) -> Option<AnyElement> {
    let name = match platform {
        "slack" => "chat-slack",
        "feishu" | "lark" => "chat-feishu",
        "dingtalk" => "chat-dingtalk",
        "discord" => "chat-discord",
        "teams" => "chat-teams",
        "googlechat" => "chat-googlechat",
        "wecom" => "chat-wecom",
        _ => return None,
    };
    Some(colored(name, size))
}

/// Artwork by itself, as it stands before a name: in its own colors, or as a shape in the color that is given.
pub fn mark(name: &str, color: Hsla, size: f32, cx: &App) -> AnyElement {
    if is_colored(name) {
        return colored(name, size);
    }
    symbol(name)
        .size(px(size))
        .flex_none()
        .text_color(shaded(color, 0.88, cx))
        .into_any_element()
}
pub fn app_mark(app: &str, size: f32, cx: &App) -> AnyElement {
    mark(app_symbol(app), app_color(app), size, cx)
}

/// Artwork on a tint of its color: what stands at the head of a row or of a card. The mixes are those of the page's
/// `.product-icon`. The mark of an uploaded file is a picture of a page already, and has no ground.
pub fn soft_tile(name: &str, color: Hsla, size: f32, cx: &App) -> Div {
    if name.starts_with("file-") {
        return square(size).child(colored(name, size));
    }
    let paint = cx.paint();
    square(size)
        .bg(over(color, 0.14, paint.surface))
        .border_1()
        .border_color(color.opacity(0.16))
        .text_color(shaded(color, 0.82, cx))
        .child(glyph(
            name,
            match size {
                ..=26. => 16.,
                ..=34. => 20.,
                ..=44. => 24.,
                ..=64. => 32.,
                _ => 48.,
            },
        ))
}
pub fn app_tile(app: &str, size: f32, cx: &App) -> Div {
    soft_tile(app_symbol(app), app_color(app), size, cx)
}
/// White on the full color: a small badge on a face, or what stands for an app where a tint would be lost.
pub fn tile(name: &str, color: Hsla, size: f32) -> Div {
    let name = if name == STAR { "app-agent" } else { name };
    square(size)
        .bg(color)
        .text_color(gpui::white())
        .child(glyph(name, (size * 0.6).round()))
}
fn glyph(name: &str, size: f32) -> AnyElement {
    if is_colored(name) {
        return colored(name, size);
    }
    sized(name, size).into_any_element()
}
fn square(size: f32) -> Div {
    let corner = match size {
        ..=28. => 6.,
        ..=48. => 8.,
        _ => 16.,
    };
    row()
        .flex_none()
        .justify_center()
        .size(px(size))
        .rounded(px(corner))
}
/// A color that is told from the ground in light and in dark: the page mixes black into it, or white.
fn shaded(color: Hsla, share: f32, cx: &App) -> Hsla {
    let shade = if cx.global::<Look>().dark {
        gpui::white()
    } else {
        gpui::black()
    };
    over(color, share, shade)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Assets;
    use gpui::AssetSource;

    /// The colors are the pack's: they change there, and this says that they did.
    #[test]
    fn the_colors_are_the_pages() {
        let pack = include_str!("../../../../interfaces/google/index.ts");
        let colors = pack.split("colors: {").nth(1).unwrap().split('}').next();
        let mut seen = 0;
        for one in colors.unwrap().split(',') {
            let Some((app, color)) = one.split_once(':') else {
                continue;
            };
            let app = app.trim().trim_matches('"');
            let color = color.trim().trim_matches('"').trim_start_matches('#');
            let (shape, own) = art(app);
            if shape == "apps" {
                continue;
            }
            assert_eq!(own >> 8, u32::from_str_radix(color, 16).unwrap(), "{app}");
            assert_eq!(shape, format!("app-{app}"));
            seen += 1;
        }
        assert!(seen > 14, "{seen}");
    }
    #[test]
    fn every_mark_is_drawn() {
        for app in [
            "agent",
            "files",
            "forms",
            "office",
            "sync",
            "workbench",
            "nothing",
        ] {
            let path = format!("symbols/{}.svg", app_symbol(app));
            assert!(Assets.load(&path).unwrap().is_some(), "{app}");
        }
    }
}

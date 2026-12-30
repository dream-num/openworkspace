//! What a project kept of a file, and what became of the file beside it: `MaterialPreview` of the page. Words and
//! pictures are drawn here. A PDF and what an editor keeps are left to the browser, which has the viewers for them.

use std::{io::Read, sync::Arc};

use gpui::{
    AnyElement, App, AppContext, Context, Div, Image, IntoElement, Render, SharedString, Window,
    div, img, prelude::*, px,
};
use gpui_component::{ActiveTheme, WindowExt, scroll::ScrollableElement};
use ows_api::{Value, projects::project_get::Binding};
use ows_client::{Api, steps};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, Sides, Words,
    capture::{Capture, capture},
    kind::{Viewer, viewer},
    parts::{bare, button, column, empty, framed, glyph, quiet, row, waiting},
    picture,
    workspace::open_in_browser,
};

use crate::files::Source;

/// How much of a long text is shown, as in Drive, Chat and Mail.
const TEXT: usize = 2 * 1024 * 1024;
/// The largest file that is taken into memory.
const WHOLE: u64 = 200 * 1024 * 1024;
/// Under this both versions stand below each other.
const BESIDE: f32 = 720.;

/// Whether both versions of such a file are drawn here.
pub fn is_drawn(name: &str) -> bool {
    matches!(viewer("", name), Viewer::Text | Viewer::Image)
}

/// Shows what the project kept of a file, and beside it the file as it is `now` where they are compared.
pub fn show(binding: &Binding, now: Option<&Source>, window: &mut Window, cx: &mut App) {
    let title = cx.text(match now {
        Some(_) => "projects.compare",
        None => "projects.pinned",
    });
    let kept = cx.new(|cx| Kept::new(binding.clone(), now, cx));
    let compares = now.is_some();
    window.open_dialog(cx, move |dialog, window, cx| {
        let room = ows_ui::frame::inner(window).size;
        let (wide, high) = (f32::from(room.width), f32::from(room.height));
        let below = compares && wide <= BESIDE;
        let body = div()
            .flex()
            .when(below, |body| body.flex_col())
            .gap(px(12.))
            .w_full()
            // The title, the button and the space around them stay in the window too.
            .h(px((high * 0.72).min(760.).min(high - 200.)))
            .child(kept.clone());
        let leave = bare(button("close-kept"), cx)
            .label(cx.text("ui.close"))
            .on_click(|_, window, cx| window.close_dialog(cx))
            .named("close-kept");
        framed(dialog, title.clone(), (wide - 32.).min(1120.))
            .child(body)
            .footer(row().w_full().justify_to_end().child(leave))
    });
}

/// What is seen of a version. Nothing where there is no viewer for it here.
enum Seen {
    Words(SharedString, bool),
    Picture(Arc<Image>),
    Nothing,
}
fn seen(name: &str, media: &str, mut bytes: Vec<u8>, system: Option<&dyn Capture>) -> Seen {
    match viewer(media, name) {
        Viewer::Text => {
            let more = bytes.len() > TEXT;
            bytes.truncate(TEXT);
            let words = String::from_utf8_lossy(&bytes);
            let words = words.trim_start_matches('\u{feff}').to_owned();
            Seen::Words(words.into(), more)
        }
        Viewer::Image => {
            let is_svg = name.to_lowercase().ends_with(".svg");
            let media = if is_svg { "image/svg+xml" } else { media };
            let picture = picture::drawn(media, bytes, system);
            picture.map_or(Seen::Nothing, |picture| Seen::Picture(Arc::new(picture)))
        }
        _ => Seen::Nothing,
    }
}

/// One version, or none where it is gone, was changed meanwhile or may not be read.
struct Version {
    name: SharedString,
    seen: Option<Seen>,
}
impl Version {
    fn kept(api: &Api, of: &Binding, system: Option<&dyn Capture>) -> Self {
        use base64::Engine;
        let input = serde_json::json!({ "projectId": of.project_id, "bindingId": of.id });
        let id = format!("{}.read", concat!("projects", ".material"));
        let kept = api.call_value(&id, &input).unwrap_or(Value::Null);
        let word = |key: &str| kept[key].as_str().unwrap_or_default().to_owned();
        let is_it = word("fileId") == of.resource.id
            && of
                .pinned_revision
                .as_ref()
                .is_none_or(|pin| *pin == word("revision"));
        let name = word("name");
        let seen = is_it.then(|| {
            let data = kept["dataBase64"].as_str();
            let bytes =
                data.and_then(|data| base64::engine::general_purpose::STANDARD.decode(data).ok());
            bytes.map_or(Seen::Nothing, |bytes| {
                seen(&name, &word("mediaType"), bytes, system)
            })
        });
        Self {
            name: name.into(),
            seen,
        }
    }
    fn now(api: &Api, file: &str, source: &Source, system: Option<&dyn Capture>) -> Self {
        let read = || {
            let content = steps::content(api, file, 0).ok()??;
            // The file may have gone on since the comparison was asked for.
            if content.revision != Some(source.current) {
                return None;
            }
            let most = match viewer("", &source.name) {
                Viewer::Text => TEXT as u64 + 1,
                _ => WHOLE,
            };
            let mut bytes = vec![];
            content.bytes.take(most).read_to_end(&mut bytes).ok()?;
            Some(seen(&source.name, "", bytes, system))
        };
        Self {
            name: source.name.clone().into(),
            seen: read(),
        }
    }
}

struct Kept {
    of: Binding,
    kept: Loaded<Version>,
    now: Option<Loaded<Version>>,
}
impl Kept {
    fn new(of: Binding, now: Option<&Source>, cx: &mut Context<Self>) -> Self {
        let (wanted, system) = (of.clone(), capture(cx));
        cx.work(
            move |api| Version::kept(&api, &wanted, system.as_deref()),
            |this: &mut Self, kept, _| this.kept = Loaded::Ready(kept),
        );
        let now = now.cloned().map(|source| {
            let (file, system) = (of.resource.id.clone(), capture(cx));
            cx.work(
                move |api| Version::now(&api, &file, &source, system.as_deref()),
                |this: &mut Self, now, _| this.now = Some(Loaded::Ready(now)),
            );
            Loaded::Waiting
        });
        Self {
            of,
            kept: Loaded::Waiting,
            now,
        }
    }

    fn draw(&self, version: &Loaded<Version>, side: &'static str, cx: &App) -> Div {
        let paint = cx.paint();
        let said = |words: SharedString| {
            row()
                .size_full()
                .justify_center()
                .child(div().px(px(16.)).says(words))
        };
        let inside: AnyElement = match version.ready().map(|version| &version.seen) {
            None => waiting(cx).into_any_element(),
            Some(None) => said(cx.text("projects.unavailable")).into_any_element(),
            Some(Some(Seen::Words(words, more))) => column()
                .size_full()
                .overflow_y_scrollbar()
                .child(
                    column()
                        .p(px(16.))
                        .gap(px(12.))
                        .child(
                            div()
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_size(px(13.))
                                .says(words.clone()),
                        )
                        .children(more.then(|| quiet(cx.text("projects.previewLimited"), cx))),
                )
                .into_any_element(),
            Some(Some(Seen::Picture(picture))) => row()
                .size_full()
                .justify_center()
                .child(img(picture.clone()).max_w_full().max_h_full())
                .into_any_element(),
            Some(Some(Seen::Nothing)) => {
                let project = Route::of(["projects", "p", &self.of.project_id]);
                let at = project.with("material", &self.of.id);
                column()
                    .size_full()
                    .justify_center()
                    .gap(px(12.))
                    .child(
                        empty("description", cx.text("projects.noPreview"), None, cx).h(px(140.)),
                    )
                    .child(
                        row().justify_center().child(
                            button("kept-in-browser")
                                .icon(glyph("open_in_new").size(px(16.)))
                                .label(cx.text("projects.openInBrowser"))
                                .on_click(move |_, _, cx| open_in_browser(&at, cx))
                                .named("kept-in-browser"),
                        ),
                    )
                    .into_any_element()
            }
        };
        let name = version.ready().map(|version| version.name.clone());
        let title = match self.now {
            Some(_) => cx.text(side),
            None => name.unwrap_or_default(),
        };
        column()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap(px(8.))
            .child(div().h(px(20.)).truncate().font_weight(MEDIUM).says(title))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(paint.outline_variant)
                    .bg(paint.page)
                    .child(inside),
            )
    }
}
impl Render for Kept {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = f32::from(ows_ui::frame::inner(window).size.width);
        let kept = self.draw(&self.kept, "projects.linkedSide", cx);
        let now = self.now.as_ref();
        let now = now.map(|now| self.draw(now, "projects.latestSide", cx));
        div()
            .relative()
            .size_full()
            .flex()
            .when(wide <= BESIDE, |both| both.flex_col())
            .gap(px(12.))
            .child(kept.named("kept-side"))
            .children(now.map(|now| now.named("now-side")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_says_how_a_version_is_seen() {
        // Who sent it gave no type.
        let rules = b"\xef\xbb\xbfNo cranes".to_vec();
        let Seen::Words(words, more) = seen("Rules.TXT", "application/octet-stream", rules, None)
        else {
            panic!("these are words");
        };
        assert_eq!((&*words, more), ("No cranes", false));
        let long = vec![b'a'; TEXT + 1];
        assert!(
            matches!(seen("a.log", "", long, None), Seen::Words(words, true) if words.len() == TEXT)
        );
        let png = b"\x89PNG\r\n".to_vec();
        assert!(matches!(seen("a.png", "", png, None), Seen::Picture(_)));
        for name in ["a.zip", "a.pdf", "a.docx"] {
            assert!(
                matches!(seen(name, "", vec![1], None), Seen::Nothing),
                "{name}"
            );
        }
    }
}

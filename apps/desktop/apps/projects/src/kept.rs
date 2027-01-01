//! What a project kept of a file, and what became of the file beside it: `MaterialPreview` of the page. Words and
//! pictures are drawn here. A PDF and what an editor keeps are left to the browser, which has the viewers for them.

use std::{io::Read, sync::Arc};

use gpui::{
    AnyElement, App, AppContext, Context, Div, Image, IntoElement, Render, SharedString, Window,
    div, img, prelude::*, px,
};
use gpui_component::WindowExt;
use ows_api::projects::{
    MaterialRead, MaterialReadInput, MaterialReadOutput, project_get::Binding,
};
use ows_client::{Api, CallError, steps};
use ows_ui::markdown::{AttachmentPart, Document, RANGE_LENGTH};
use ows_ui::{
    Calls, Loaded, MEDIUM, Named, Paints, Route, Sides, Words,
    capture::{Capture, capture},
    kind::{Viewer, viewer},
    parts::{bare, button, column, empty, framed, glyph, row, waiting},
    picture,
    workspace::open_in_browser,
};

use crate::files::Source;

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
    Text(ows_ui::markdown::Document),
    Picture(Arc<Image>),
    Nothing,
}
fn seen(name: &str, media: &str, bytes: Vec<u8>, system: Option<&dyn Capture>) -> Seen {
    match viewer(media, name) {
        Viewer::Text => Seen::Text(ows_ui::markdown::Document::attachment(
            bytes,
            ows_ui::kind::is_markdown(media, name),
        )),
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
        let project = of.project_id.clone();
        let binding = of.id.clone();
        let file = of.resource.id.clone();
        let revision = of.pinned_revision.clone();
        let read = move |api: &Api, range: Option<(i64, i64)>| {
            let (offset, length) = range.unzip();
            let value = api.call::<MaterialRead>(&MaterialReadInput {
                project_id: project.clone(),
                binding_id: binding.clone(),
                offset,
                length,
            })?;
            if value.file_id != file || revision.as_ref().is_some_and(|pin| *pin != value.revision)
            {
                return Err(CallError::Unreadable(file.clone()));
            }
            Ok(value)
        };
        let Ok(first) = read(api, Some((0, RANGE_LENGTH))) else {
            return Self {
                name: SharedString::default(),
                seen: None,
            };
        };
        let name = first.name.clone().unwrap_or_default();
        let media = first.media_type.clone().unwrap_or_default();
        let seen = match viewer(&media, &name) {
            Viewer::Text => {
                let part = |value: MaterialReadOutput| AttachmentPart {
                    size: value.size.unwrap_or(-1),
                    offset: value.offset,
                    content: value.data_base64.unwrap_or_default(),
                };
                let pinned = first.revision.clone();
                Document::ranged(
                    part(first),
                    ows_ui::kind::is_markdown(&media, &name),
                    move |api, offset, length| {
                        let next = read(api, Some((offset, length)))?;
                        if next.revision != pinned {
                            return Err(CallError::Unreadable(next.file_id));
                        }
                        Ok(part(next))
                    },
                )
                .ok()
                .map(Seen::Text)
            }
            Viewer::Image => {
                let image = if first.size.is_some_and(|size| size > RANGE_LENGTH) {
                    read(api, None).ok()
                } else {
                    Some(first)
                };
                image
                    .and_then(|value| value.data_base64)
                    .and_then(|data| base64::engine::general_purpose::STANDARD.decode(data).ok())
                    .map(|bytes| seen(&name, &media, bytes, system))
            }
            _ => Some(Seen::Nothing),
        };
        Self {
            name: name.into(),
            seen,
        }
    }
    fn now(api: &Api, file: &str, source: &Source, system: Option<&dyn Capture>) -> Self {
        let read = || {
            if viewer("", &source.name) == Viewer::Text {
                return ows_ui::markdown::Document::upload(
                    api,
                    file,
                    None,
                    Some(source.current),
                    ows_ui::kind::is_markdown("", &source.name),
                )
                .ok()
                .map(Seen::Text);
            }
            let content = steps::content(api, file, 0).ok()??;
            // The file may have gone on since the comparison was asked for.
            if content.revision != Some(source.current) {
                return None;
            }
            let mut bytes = vec![];
            content.bytes.take(WHOLE).read_to_end(&mut bytes).ok()?;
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
            Some(Some(Seen::Text(document))) => document.view(side).into_any_element(),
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
        for (name, bytes) in [
            ("Rules.TXT", rules),
            ("notes.MD", b"# Heading".to_vec()),
            ("a.log", vec![b'a'; 2 * 1024 * 1024 + 1]),
        ] {
            assert!(
                matches!(seen(name, "application/octet-stream",bytes,None), Seen::Text(doc) if !doc.is_empty())
            );
        }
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

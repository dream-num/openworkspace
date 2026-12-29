//! A picture that is drawn from words, and the subject of a picture cut out of its background. Both go into the
//! document or onto a slide. The page's are `IllustrationDraft.tsx` and `ImageIsolate.tsx`.

use super::{
    Desk, Trouble, Work, act, acts, asks, asks_at_length, deck::Slides, line, lines, notices,
    one_of, preview, run, said, small, some, taken, tells, told, version,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::{
    App, Context, Div, Entity, IntoElement, ParentElement, Styled, Window, div, fill, point, px,
    size,
};
use gpui_component::{
    Disableable,
    input::{InputState, TextareaState},
};
use ows_api::office::{
    DocIllustrate, DocIllustrateInput, DocImagePlace, DocImagePlaceInput, ImageIsolate,
    ImageIsolateInput, SlideIllustrate, SlideIllustrateInput, SlideImagePlace,
    SlideImagePlaceInput,
};
use ows_client::Api;
use ows_ui::{
    Named, Paints, Sides, Words,
    board::{press, press_first, press_said},
    fields::tick,
    files::choose,
    parts::{Parts, glyph, row},
    picture::picture,
};
use std::path::{Path, PathBuf};

/// A picture that was made, before it is put in.
struct Made {
    data: String,
    kind: String,
    wide: i64,
    high: i64,
    alt: String,
    notices: Option<Vec<String>>,
    /// The version of the file, and the slide, that it was made for.
    at: i64,
    slide: Option<String>,
}
impl Made {
    fn put(
        &self,
        slides: bool,
    ) -> impl FnOnce(&Api, String) -> Result<(), Trouble> + Send + 'static {
        let (at, data, kind) = (self.at, self.data.clone(), self.kind.clone());
        let (alt, slide) = (some(self.alt.clone()), self.slide.clone());
        move |api, id| {
            if slides {
                let input = SlideImagePlaceInput {
                    id,
                    slide_id: slide,
                    expected_revision: at,
                    data,
                    media_type: kind,
                    alt,
                    ..Default::default()
                };
                api.call::<SlideImagePlace>(&input)?;
                return Ok(());
            }
            let input = DocImagePlaceInput {
                id,
                expected_revision: at,
                data,
                media_type: kind,
                alt,
                ..Default::default()
            };
            api.call::<DocImagePlace>(&input)?;
            Ok(())
        }
    }
    fn picture(&self, window: &mut Window, cx: &mut App) -> Div {
        let address = format!("data:{};base64,{}", self.kind, self.data);
        let share = self.wide.max(1) as f32 / self.high.max(1) as f32;
        let shown = picture(&address, window, cx);
        let shown = shown.map(|it| it.size_full().rounded(px(6.)));
        // Not higher than the window beside it lets one see.
        let wide = (HIGHEST * share).min(self.wide as f32);
        let frame = div().w_full().max_w(px(wide)).aspect_ratio(share);
        row().w_full().justify_center().child(frame.children(shown))
    }
}
const HIGHEST: f32 = 360.;

/// Draws a picture from words, on a slide or for a document.
pub struct Drawn<const SLIDE: bool> {
    about: Entity<TextareaState>,
    style: Entity<InputState>,
    shape: String,
    /// Whether the model reads the slide or the document too.
    reads: bool,
    slides: Slides,
    made: Option<Made>,
}
impl<const SLIDE: bool> Work for Drawn<SLIDE> {
    const TITLE: &'static str = match SLIDE {
        true => "copilot.illustration.slide.title",
        false => "copilot.illustration.doc.title",
    };
    const MAKES: Option<&'static str> = Some("generated_image");

    fn new(file: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        let example = match SLIDE {
            true => "copilot.illustration.slide.example",
            false => "copilot.illustration.doc.example",
        };
        if SLIDE {
            Slides::read(file, |work: &mut Self| &mut work.slides, cx);
        }
        Self {
            about: lines(example, window, cx),
            style: line("copilot.illustration.styleExample", "", window, cx),
            shape: if SLIDE { "landscape" } else { "square" }.into(),
            reads: false,
            slides: Slides::default(),
            made: None,
        }
    }
    fn waits(does: &str) -> &'static str {
        match does {
            "ask" => "copilot.illustration.drawing",
            _ => "copilot.illustration.placing",
        }
    }
    fn has_made(&self) -> bool {
        self.made.is_some()
    }
    fn draw(&self, desk: &Desk<Self>, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let made = self.made.as_ref().map(|made| {
            preview("made", "copilot.illustration.preview", cx)
                .child(made.picture(window, cx))
                .child(small(&made.alt, cx))
                .children(notices(made.notices.as_ref(), cx))
                .named("made")
                .into_any_element()
        });
        let words = match made {
            Some(_) => "copilot.illustration.again",
            None => "copilot.illustration.create",
        };
        let ask = press("ask-picture", words, cx);
        let ask = act(
            desk,
            "ask",
            ask,
            !told(&self.about, cx).is_empty(),
            draw_it,
            cx,
        );
        let put = made.is_some().then(|| {
            let put = press_first("put-picture", "copilot.illustration.insert", cx);
            act(desk, "put", put, true, put_it, cx)
        });
        let shapes = [
            ("landscape", "copilot.illustration.shape.landscape"),
            ("square", "copilot.illustration.shape.square"),
            ("portrait", "copilot.illustration.shape.portrait"),
        ];
        let shapes = shapes.map(|(value, words)| (value.to_owned(), cx.text(words)));
        let words = "copilot.illustration.shape";
        let set = |work: &mut Self, shape| work.shape = shape;
        let shape = one_of("shape", words, &self.shape, shapes.into(), busy, set, cx);
        let slide = self
            .slides
            .draw(busy, |work: &mut Self| &mut work.slides, cx);
        let words = match SLIDE {
            true => "copilot.illustration.slide.useContext",
            false => "copilot.illustration.doc.useContext",
        };
        let on = cx.entity().downgrade();
        let reads = tick(
            "reads",
            cx.text(words),
            self.reads,
            busy,
            move |reads, _, cx| {
                let _ = on.update(cx, |desk, cx| {
                    desk.sheet.change(|work| work.reads = reads);
                    cx.notify();
                });
            },
        );
        [
            asks_at_length("about", "copilot.illustration.about", &self.about, busy, cx),
            asks("style", "copilot.illustration.style", &self.style, busy, cx),
            shape,
        ]
        .into_iter()
        .chain(slide)
        .chain([reads.into_any_element()])
        .chain(made)
        .chain([acts([Some(ask), put].into_iter().flatten())])
        .collect()
    }
}
fn draw_it<const SLIDE: bool>(
    desk: &mut Desk<Drawn<SLIDE>>,
    window: &mut Window,
    cx: &mut Context<Desk<Drawn<SLIDE>>>,
) {
    let Some(work) = &desk.sheet.work else { return };
    let again = work.made.is_some();
    let (prompt, style) = (told(&work.about, cx), some(said(&work.style, cx)));
    let (shape, reads, slide) = (work.shape.clone(), work.reads, work.slides.chosen());
    let ask = move |api: &Api, id: String| {
        let at = version(api, &id)?;
        let (image, notices) = if SLIDE {
            let made = api.call::<SlideIllustrate>(&SlideIllustrateInput {
                prompt,
                style,
                shape: Some(shape),
                id: Some(id),
                use_slide_context: slide.is_some().then_some(reads),
                slide_id: slide.clone(),
                expected_revision: Some(at),
            })?;
            (made.image, made.notices)
        } else {
            let made = api.call::<DocIllustrate>(&DocIllustrateInput {
                prompt,
                style,
                shape: Some(shape),
                id: Some(id),
                expected_revision: Some(at),
                use_doc_context: Some(reads),
            })?;
            (made.image, made.notices)
        };
        Ok(Made {
            data: image.data,
            kind: image.media_type,
            wide: image.width,
            high: image.height,
            alt: image.alt,
            notices,
            at,
            slide,
        })
    };
    run(desk, "ask", window, cx, ask, move |desk, made, _, cx| {
        desk.sheet.change(|work| work.made = Some(made));
        if again {
            tells(desk, "regenerated", cx);
        }
    });
}
fn put_it<const SLIDE: bool>(
    desk: &mut Desk<Drawn<SLIDE>>,
    window: &mut Window,
    cx: &mut Context<Desk<Drawn<SLIDE>>>,
) {
    let made = desk.sheet.work.as_ref().and_then(|work| work.made.as_ref());
    let Some(put) = made.map(|made| made.put(SLIDE)) else {
        return;
    };
    run(desk, "put", window, cx, put, |desk, _, _, cx| {
        desk.sheet.change(|work| work.made = None);
        tells(desk, "inserted", cx);
        desk.sheet.says(cx.text(is_in(SLIDE)));
    });
}
fn is_in(slide: bool) -> &'static str {
    match slide {
        true => "copilot.illustration.slide.inserted",
        false => "copilot.illustration.doc.inserted",
    }
}

/// The media type of a picture that can be cut out, by the name of its file.
fn kind_of(path: &Path) -> Option<&'static str> {
    let ending = path.extension()?.to_str()?.to_ascii_lowercase();
    match ending.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

/// Cuts the subject of a picture on this computer out of its background.
pub struct Cut<const SLIDE: bool> {
    from: Option<PathBuf>,
    subject: Entity<InputState>,
    slides: Slides,
    made: Option<(Made, bool)>,
}
impl<const SLIDE: bool> Work for Cut<SLIDE> {
    const TITLE: &'static str = "copilot.imageIsolate.title";

    fn new(file: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        if SLIDE {
            Slides::read(file, |work: &mut Self| &mut work.slides, cx);
        }
        Self {
            from: None,
            subject: line("copilot.imageIsolate.subjectExample", "", window, cx),
            slides: Slides::default(),
            made: None,
        }
    }
    fn waits(does: &str) -> &'static str {
        match does {
            "ask" => "copilot.imageIsolate.working",
            _ => "copilot.illustration.placing",
        }
    }
    fn draw(&self, desk: &Desk<Self>, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let from = match &self.from {
            Some(path) => {
                let leave = cx.listener(|desk: &mut Desk<Self>, _, _, cx| {
                    desk.sheet
                        .change(|work| (work.from, work.made) = (None, None));
                    cx.notify();
                });
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                taken(&name, busy, leave, cx).into_any_element()
            }
            None => {
                let words = cx.text("copilot.imageIsolate.file");
                let choose = press_said("picture", words)
                    .icon(glyph("image"))
                    .disabled(busy)
                    .on_click(cx.listener(|_, _, window, cx| {
                        choose(false, window, cx, |desk: &mut Desk<Self>, paths, _, cx| {
                            take(desk, paths, cx);
                        });
                    }));
                row().child(choose).into_any_element()
            }
        };
        let made = self.made.as_ref().map(|(made, clear)| {
            let words = match clear {
                true => cx.text("copilot.imageIsolate.transparentReady"),
                false => (&made.alt).into(),
            };
            let picture = made.picture(window, cx).p(px(16.));
            let ground = cx.paint().surface_container;
            let ground = gpui::canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    // As the ground of a picture that one sees through is drawn everywhere.
                    let (across, down) =
                        (bounds.size.width / px(TILE), bounds.size.height / px(TILE));
                    window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                        for y in 0..down.ceil() as usize {
                            for x in (y % 2..across.ceil() as usize).step_by(2) {
                                let at = point(px(x as f32 * TILE), px(y as f32 * TILE));
                                let tile =
                                    gpui::Bounds::new(bounds.origin + at, size(px(TILE), px(TILE)));
                                window.paint_quad(fill(tile, ground));
                            }
                        }
                    });
                },
            );
            let ground = ground.absolute().top_0().at_start().size_full();
            preview("made", "copilot.imageIsolate.preview", cx)
                .child(div().relative().w_full().child(ground).child(picture))
                .child(small(words, cx))
                .children(notices(made.notices.as_ref(), cx))
                .named("made")
                .into_any_element()
        });
        let words = match made {
            Some(_) => "copilot.illustration.again",
            None => "copilot.imageIsolate.run",
        };
        let ask = press("ask-cut", words, cx);
        let ask = act(desk, "ask", ask, self.from.is_some(), cut_it, cx);
        let put = made.is_some().then(|| {
            let put = press_first("put-picture", "copilot.illustration.insert", cx);
            act(desk, "put", put, true, put_cut, cx)
        });
        let slide = self
            .slides
            .draw(busy, |work: &mut Self| &mut work.slides, cx);
        [
            from,
            asks(
                "subject",
                "copilot.imageIsolate.subject",
                &self.subject,
                busy,
                cx,
            ),
        ]
        .into_iter()
        .chain(slide)
        .chain(made)
        .chain([acts([Some(ask), put].into_iter().flatten())])
        .collect()
    }
}
const TILE: f32 = 8.;
fn take<const SLIDE: bool>(
    desk: &mut Desk<Cut<SLIDE>>,
    paths: Vec<PathBuf>,
    cx: &mut Context<Desk<Cut<SLIDE>>>,
) {
    let Some(path) = paths.into_iter().next() else {
        return;
    };
    if kind_of(&path).is_none() {
        desk.sheet
            .fails(cx.text("copilot.imageIsolate.invalidData"));
        return cx.notify();
    }
    desk.sheet
        .change(|work| (work.from, work.made) = (Some(path), None));
    cx.notify();
}
fn cut_it<const SLIDE: bool>(
    desk: &mut Desk<Cut<SLIDE>>,
    window: &mut Window,
    cx: &mut Context<Desk<Cut<SLIDE>>>,
) {
    let Some(work) = &desk.sheet.work else { return };
    let from = work.from.clone();
    let Some((kind, path)) = from.and_then(|path| Some((kind_of(&path)?, path))) else {
        return;
    };
    let (subject, slide) = (some(said(&work.subject, cx)), work.slides.chosen());
    let ask = move |api: &Api, id: String| {
        let Ok(bytes) = std::fs::read(&path) else {
            return Err(Trouble::Text("copilot.imageIsolate.readError"));
        };
        let at = version(api, &id)?;
        let made = api.call::<ImageIsolate>(&ImageIsolateInput {
            data: Some(STANDARD.encode(bytes)),
            media_type: Some(kind.into()),
            subject,
            id: Some(id),
            expected_revision: Some(at),
            ..Default::default()
        })?;
        let image = made.image;
        let clear = image.has_transparency;
        let made = Made {
            data: image.data,
            kind: image.media_type,
            wide: image.width,
            high: image.height,
            alt: image.alt,
            notices: made.notices,
            at,
            slide,
        };
        Ok((made, clear))
    };
    run(desk, "ask", window, cx, ask, |desk, made, _, _| {
        desk.sheet.change(|work| work.made = Some(made));
    });
}
fn put_cut<const SLIDE: bool>(
    desk: &mut Desk<Cut<SLIDE>>,
    window: &mut Window,
    cx: &mut Context<Desk<Cut<SLIDE>>>,
) {
    let made = desk.sheet.work.as_ref().and_then(|work| work.made.as_ref());
    let Some(put) = made.map(|(made, _)| made.put(SLIDE)) else {
        return;
    };
    run(desk, "put", window, cx, put, |desk, _, _, cx| {
        desk.sheet.change(|work| work.made = None);
        desk.sheet.says(cx.text(is_in(SLIDE)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_the_workspace_takes_are_cut_out() {
        assert_eq!(kind_of(Path::new("/a/Part.PNG")), Some("image/png"));
        assert_eq!(kind_of(Path::new("part.jpeg")), Some("image/jpeg"));
        assert_eq!(kind_of(Path::new("part.webp")), Some("image/webp"));
        assert_eq!(kind_of(Path::new("part.gif")), None);
        assert_eq!(kind_of(Path::new("part")), None);
    }
}

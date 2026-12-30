//! What a form says, for its builder and for whoever fills it in: formatted texts, pictures, videos, files and the
//! fonts of its theme. `FormText.tsx`, `FormMedia.tsx` and `FormTypography.tsx` of the page.

use crate::{
    cover,
    model::{Attachment, Block, BlockKind, Letters, Line, Picture, Question, Section, Theme},
};
use gpui::{
    AnyElement, App, Div, ElementId, FontStyle, FontWeight, HighlightStyle, Hsla, Image,
    ImageSource, ObjectFit, Role as Aria, SharedString, UnderlineStyle, Window, div,
    http_client::Url, img, prelude::*, px, relative,
};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, Words,
    look::{over, pale},
    open, open_link,
    parts::{Pressed, column, large, lifted, row, symbol, tiny_icon_button},
    picture::{image, outside},
    prose::Prose,
};
use std::{ops::Range, rc::Rc, sync::Arc};

/// The colors of a form that has none of its own, as the page has them.
const ACCENT: u32 = 0x673a_b7ff;
/// Where the numbers and the dots of a list stand.
const LIST: f32 = 24.;

// ------------------------------------------------------------------------------------------------ the theme

/// Three kinds of text, each with a font and a size of its own in the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The titles of the form, of its sections and of what stands between questions.
    Header,
    Question,
    /// Descriptions and choices.
    Body,
}
impl Role {
    /// The size that the settings of the theme show where none was chosen. A place may draw it otherwise.
    pub fn usual(self) -> f32 {
        match self {
            Self::Header => 28.,
            Self::Question => 15.,
            Self::Body => 14.,
        }
    }
    fn of(self, theme: &Theme) -> Option<&Letters> {
        let kinds = theme.typography.as_ref()?;
        match self {
            Self::Header => kinds.header.as_ref(),
            Self::Question => kinds.question.as_ref(),
            Self::Body => kinds.body.as_ref(),
        }
    }
}

/// The family of `formal` or `playful`, and none for `default`, which is the client's own.
pub fn family(font: &str) -> Option<SharedString> {
    match font {
        "formal" => Some("Georgia".into()),
        // Windows and macOS have it both, and a system without it draws its own.
        "playful" => Some("Comic Sans MS".into()),
        _ => None,
    }
}
/// The font of a kind of text: its own, or the one of the whole form.
pub fn font(theme: &Theme, role: Role) -> Option<SharedString> {
    match role.of(theme).and_then(|letters| letters.font.as_deref()) {
        Some(own) => family(own),
        None => family(theme.font_style.as_deref().unwrap_or_default()),
    }
}
/// The size of a kind of text, or `usual` where the theme names none.
pub fn size(theme: &Theme, role: Role, usual: f32) -> f32 {
    let own = role.of(theme).and_then(|letters| letters.size);
    own.map_or(usual, |size| size as f32)
}
/// Puts the font and the size of a kind of text on what it is in, with the page's height of a line.
pub fn lettered<E: Styled>(part: E, theme: &Theme, role: Role, usual: f32) -> E {
    let size = size(theme, role, usual);
    let font = font(theme, role);
    // A title has the height its font gives a line.
    let high = match font.as_deref() {
        _ if role == Role::Body => 1.45,
        Some("Georgia") => 1.14,
        Some(_) => 1.39,
        None => 1.18,
    };
    let part = part
        .text_size(px(size))
        .line_height(px((size * high).round()));
    match font {
        Some(font) => part.font_family(font),
        None => part,
    }
}
/// The font of a whole form, for what has no kind of its own, such as a button.
pub fn dressed<E: Styled>(part: E, theme: &Theme) -> E {
    match family(theme.font_style.as_deref().unwrap_or_default()) {
        Some(font) => part.font_family(font),
        None => part,
    }
}

/// The page's color for a star that was given.
pub const STAR: &str = "#f59e0b";

/// `#rrggbb` or `#rgb`.
pub fn color(text: &str) -> Option<Hsla> {
    let digits = text.trim().strip_prefix('#')?;
    let digits = match digits.len() {
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    let value = u32::from_str_radix(&digits, 16).ok()?;
    Some(gpui::rgba(value << 8 | 0xff).into())
}
/// The form's own color, for what is chosen, for its lines and its main button.
pub fn accent(theme: &Theme) -> Hsla {
    color(&theme.accent_color).unwrap_or_else(|| gpui::rgba(ACCENT).into())
}
/// What is read on a color of the form: black or white, whichever stands out more.
pub fn ink_on(color: Hsla) -> Hsla {
    if pale(color) {
        gpui::black()
    } else {
        gpui::white()
    }
}
/// The ground a form lies on: the color its owner chose, or in the dark a little of its own color, where a pale ground
/// would not let what is on it be read.
pub fn ground(theme: &Theme, cx: &App) -> Hsla {
    let page = cx.paint().page;
    if !pale(page) {
        return over(accent(theme), 0.14, page);
    }
    color(&theme.background_color).unwrap_or_else(|| over(accent(theme), 0.1, page))
}

// ------------------------------------------------------------------------------------------------ texts

/// What was found in a text before it is drawn: plain lines in one piece, and each line of a list for itself.
#[derive(Debug, PartialEq)]
enum Piece {
    Lines(String, Vec<(Range<usize>, Look)>),
    /// The sign before it.
    Item(String, String, Vec<(Range<usize>, Look)>),
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Look {
    bold: bool,
    italic: bool,
    underline: bool,
    link: Option<String>,
}

/// Where a text of UTF-16 units ends in bytes, at the most at its end.
fn byte_at(text: &str, units: usize) -> usize {
    let mut before = 0;
    for (at, letter) in text.char_indices() {
        if before >= units {
            return at;
        }
        before += letter.len_utf16();
    }
    text.len()
}

/// The looks of one line, by its bytes.
fn looks(text: &str, line: Option<&Line>) -> Vec<(Range<usize>, Look)> {
    let mut found = vec![];
    let mut from = 0;
    for run in line.iter().flat_map(|line| &line.runs) {
        let to = byte_at(text, run.end);
        let look = Look {
            bold: run.bold == Some(true),
            italic: run.italic == Some(true),
            underline: run.underline == Some(true),
            link: run.link.clone().filter(|link| safe(link)),
        };
        if from < to && look != Look::default() {
            found.push((from..to, look));
        }
        from = from.max(to);
    }
    found
}

fn pieces(text: &str, format: Option<&[Line]>) -> Vec<Piece> {
    let format = format.unwrap_or_default();
    let mut found: Vec<Piece> = vec![];
    let mut kind: Option<&str> = None;
    let mut count = 0;
    for (at, words) in text.split('\n').enumerate() {
        let line = format.get(at);
        let looks = looks(words, line);
        let list = line
            .and_then(|line| line.list.as_deref())
            .filter(|list| matches!(*list, "ol" | "ul"));
        count = if list == kind { count + 1 } else { 1 };
        if let Some(list) = list {
            let sign = match list {
                "ol" => format!("{count}."),
                _ => "\u{2022}".to_owned(),
            };
            found.push(Piece::Item(sign, words.to_owned(), looks));
        } else if let (Some(Piece::Lines(all, styles)), true) = (found.last_mut(), kind == list) {
            all.push('\n');
            let from = all.len();
            all.push_str(words);
            styles.extend(
                looks
                    .into_iter()
                    .map(|(range, look)| (range.start + from..range.end + from, look)),
            );
        } else {
            found.push(Piece::Lines(words.to_owned(), looks));
        }
        kind = list;
    }
    found
}

fn prose(
    id: (SharedString, usize),
    text: String,
    looks: Vec<(Range<usize>, Look)>,
    star: Option<Hsla>,
    link: Hsla,
) -> Prose {
    let mut text = text;
    let links = looks.iter();
    let links = links.filter_map(|(range, look)| Some((range.clone(), look.link.clone()?.into())));
    let links: Vec<_> = links.collect();
    let looks = looks.into_iter().map(|(range, look)| {
        let line = (look.underline || look.link.is_some()).then(|| UnderlineStyle {
            thickness: px(1.),
            ..Default::default()
        });
        let style = HighlightStyle {
            color: look.link.is_some().then_some(link),
            font_weight: look.bold.then_some(FontWeight::BOLD),
            font_style: look.italic.then_some(FontStyle::Italic),
            underline: line,
            ..Default::default()
        };
        (range, style)
    });
    let mut styles: Vec<_> = looks.collect();
    if let Some(star) = star {
        let from = text.len();
        text.push_str(" *");
        let style = HighlightStyle {
            color: Some(star),
            ..Default::default()
        };
        styles.push((from..text.len(), style));
    }
    Prose::new(
        ElementId::NamedInteger(id.0, id.1 as u64),
        SharedString::from(text),
    )
    .styles(styles)
    .links(links)
}

/// A title or a description with its looks, its links and its lists. It can be selected. The font, the size and the
/// color come from what it is put into: see [`lettered`]. `id` is unique on the page.
pub fn text(id: impl Into<SharedString>, text: &str, format: Option<&[Line]>, cx: &App) -> Div {
    draw(id.into(), text, format, false, cx)
}
/// The same with the red star of a question that has to be answered behind its last word.
pub fn required(id: impl Into<SharedString>, text: &str, format: Option<&[Line]>, cx: &App) -> Div {
    draw(id.into(), text, format, true, cx)
}
fn draw(id: SharedString, text: &str, format: Option<&[Line]>, star: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let pieces = pieces(text, format);
    let last = pieces.len().saturating_sub(1);
    let pieces = pieces.into_iter().enumerate().map(|(at, piece)| {
        let star = (star && at == last).then_some(paint.error);
        let id = (id.clone(), at);
        match piece {
            Piece::Lines(words, looks) => {
                div()
                    .min_w_0()
                    .child(prose(id, words, looks, star, paint.primary))
            }
            Piece::Item(sign, words, looks) => row()
                .items_start()
                .min_w_0()
                .child(
                    row()
                        .flex_none()
                        .justify_to_end()
                        .w(px(LIST))
                        .pe(px(7.))
                        .says(sign),
                )
                .child(div().flex_1().min_w_0().child(prose(
                    id,
                    words,
                    looks,
                    star,
                    paint.primary,
                ))),
        }
    });
    column().min_w_0().children(pieces)
}

/// Whether a link leads to a page: nothing else is followed or fetched.
pub fn safe(link: &str) -> bool {
    Url::parse(link.trim()).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// Whether a section's own card is shown: a form of one page needs none, unless it says something there.
pub fn shows(section: &Section, count: usize) -> bool {
    let said = |text: &Option<String>| text.as_deref().is_some_and(|text| !text.is_empty());
    count > 1
        || said(&section.description)
        || section
            .attachments
            .as_ref()
            .is_some_and(|files| !files.is_empty())
        || (!section.title.is_empty() && section.title != "Section 1")
        || section.title_format.is_some()
}

/// What stands on a page: questions, and what was put between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item<'a> {
    Question(&'a Question),
    Block(&'a Block),
}
/// Questions with what stands between them. A block keeps its place when the questions are shuffled.
pub fn items<'a>(questions: &[&'a Question], blocks: Option<&'a [Block]>) -> Vec<Item<'a>> {
    let mut items: Vec<_> = questions.iter().map(|one| Item::Question(one)).collect();
    let mut blocks: Vec<_> = blocks.unwrap_or_default().iter().collect();
    blocks.sort_by(|a, b| a.order.total_cmp(&b.order));
    for block in blocks {
        let at = (block.order.max(0.) as usize).min(items.len());
        items.insert(at, Item::Block(block));
    }
    items
}

// ------------------------------------------------------------------------------------------------ pictures

/// Whether a picture is one that a form may carry in itself.
pub fn carried(data: &str) -> bool {
    let kinds = ["webp", "png", "jpeg"];
    let kind = |kind: &&str| data.strip_prefix(&format!("data:image/{kind};base64,"));
    let bytes = |letter: u8| letter.is_ascii_alphanumeric() || matches!(letter, b'+' | b'/');
    data.len() <= 512 * 1024
        && kinds.iter().find_map(kind).is_some_and(|carried| {
            let carried = carried.trim_end_matches('=');
            !carried.is_empty() && carried.bytes().all(bytes)
        })
}

/// A picture of a form: the one it carries, or the one at an address. None while it is fetched, and where it cannot be
/// had.
pub fn fetched(
    data: Option<&str>,
    url: Option<&str>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<Image>> {
    if let Some(data) = data.filter(|data| carried(data)) {
        return image(data, window, cx);
    }
    outside(url.filter(|url| safe(url))?.trim(), window, cx)
}
/// How wide and how high it is.
fn measured(image: &Arc<Image>, window: &mut Window, cx: &mut App) -> Option<(f32, f32)> {
    let size = image.clone().use_render_image(window, cx)?.size(0);
    let (wide, high) = (i32::from(size.width) as f32, i32::from(size.height) as f32);
    (wide > 0. && high > 0.).then_some((wide, high))
}

/// A picture at its own size, and smaller where there is less room or it is higher than `most`.
pub fn picture(
    from: &Picture,
    most: Option<f32>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    shown(
        from.data.as_deref(),
        from.url.as_deref(),
        from.alt.as_deref(),
        most,
        window,
        cx,
    )
}
fn shown(
    data: Option<&str>,
    url: Option<&str>,
    alt: Option<&str>,
    most: Option<f32>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let there = data.is_some_and(carried) || url.is_some_and(safe);
    if !there {
        return None;
    }
    let drawn = fetched(data, url, window, cx)
        .and_then(|image| Some((measured(&image, window, cx)?, image)));
    let Some(((wide, high), image)) = drawn else {
        let waiting = div()
            .h(px(most.unwrap_or(120.)))
            .w(px(most.unwrap_or(180.)))
            .rounded(px(8.))
            .bg(cx.paint().surface_container);
        return Some(waiting.into_any_element());
    };
    let scale = most.map_or(1., |most| (most / high).min(1.));
    let picture = div()
        .id("picture")
        .w(px(wide * scale))
        .max_w_full()
        .aspect_ratio(wide / high)
        .role(Aria::Image)
        .aria_label(alt.unwrap_or_default().to_owned())
        .child(
            img(ImageSource::Image(image))
                .size_full()
                .rounded(px(8.))
                .object_fit(ObjectFit::Fill),
        );
    Some(picture.into_any_element())
}

/// The round corners of a frame, in the color of what is around it. A picture that is larger than its frame has its own
/// corners outside.
fn corners(round: f32, ground: Hsla) -> Div {
    div()
        .absolute()
        .inset(px(-round))
        .border(px(round))
        .border_color(ground)
        .rounded(px(2. * round))
}

/// The picture over a form, three times as wide as it is high: the one at an address first, then one of its own, then
/// one of the page's. None where the form has none.
pub fn header(theme: &Theme, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let url = theme.header_image_url.as_deref().filter(|url| safe(url));
    let data = theme.header_image_data.as_ref().and_then(Option::as_deref);
    let data = data.filter(|data| url.is_none() && carried(data));
    let built = theme.header_artwork.as_ref().and_then(Option::as_deref);
    let built = built.and_then(cover::picture);
    if url.is_none() && data.is_none() && built.is_none() {
        return None;
    }
    let place = data.and(theme.header_position.as_ref().and_then(Option::as_ref));
    let (x, y) = place.map_or((50., 50.), |place| (place.x as f32, place.y as f32));
    let image = match (url, data) {
        (None, None) => built,
        _ => fetched(data, url, window, cx),
    };
    let drawn = image.and_then(|image| Some((measured(&image, window, cx)?, image)));
    let fits = |(wide, high): (f32, f32)| (wide / high / 3. - 1.).abs() < 0.005;
    let larger = drawn.as_ref().is_some_and(|(size, _)| !fits(*size));
    let corners = larger.then(|| corners(12., ground(theme, cx)));
    let drawn = drawn.map(|((wide, high), image)| {
        // It fills the frame, and what is too much of it lies outside, on both sides as the place says.
        let ratio = wide / high / 3.;
        let (wide, high) = (ratio.max(1.), (1. / ratio).max(1.));
        img(ImageSource::Image(image))
            .absolute()
            .w(relative(wide))
            .h(relative(high))
            .starts_at(relative((1. - wide) * x / 100.))
            .top(relative((1. - high) * y / 100.))
            .rounded(px(12.))
            .object_fit(ObjectFit::Fill)
    });
    let frame = div()
        .relative()
        .flex_none()
        .w_full()
        .aspect_ratio(3.)
        .rounded(px(12.))
        .overflow_hidden()
        .bg(over(accent(theme), 0.12, cx.paint().surface))
        .children(drawn)
        .children(corners);
    Some(frame.into_any_element())
}

// ------------------------------------------------------------------------------------------------ videos and files

/// The id of a video of YouTube.
fn youtube(link: &str) -> Option<String> {
    let url = Url::parse(link.trim()).ok()?;
    let host = url.host_str()?.to_lowercase();
    let known = [
        "youtube.com",
        "www.youtube.com",
        "m.youtube.com",
        "youtu.be",
        "www.youtube-nocookie.com",
    ];
    if !known.contains(&host.as_str()) {
        return None;
    }
    let mut parts = url.path_segments()?;
    let first = parts.next().map(str::to_owned);
    let id = if host == "youtu.be" {
        first
    } else if first.as_deref() == Some("watch") {
        let mut query = url.query_pairs();
        query
            .find(|(name, _)| name == "v")
            .map(|(_, id)| id.into_owned())
    } else {
        parts.next().map(str::to_owned)
    }?;
    let fits = |letter: u8| letter.is_ascii_alphanumeric() || matches!(letter, b'_' | b'-');
    (id.len() == 11 && id.bytes().all(fits)).then_some(id)
}

/// A video, as a card with its picture that opens it in the browser, and the link under it. The page plays it in
/// place; the client embeds no page for it. None where its address leads nowhere.
pub fn video(
    id: impl Into<SharedString>,
    block: &Block,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let link = SharedString::from(block.url.clone().filter(|url| safe(url))?);
    let id = id.into();
    let paint = cx.paint();
    let still = youtube(&link).and_then(|id| {
        outside(
            &format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
            window,
            cx,
        )
    });
    let said = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    let name = said(&block.title).map_or_else(|| cx.text("forms.builder.addVideo"), Into::into);
    let caption =
        said(&block.caption).map_or_else(|| cx.text("forms.builder.openVideo"), Into::into);
    let to = link.clone();
    let card = div()
        .id(ElementId::from(SharedString::from(format!("{id} card"))))
        .relative()
        .w_full()
        .aspect_ratio(16. / 9.)
        .rounded(px(8.))
        .overflow_hidden()
        .cursor_pointer()
        // Dark in both modes, as a screen is.
        .bg(if cx.global::<ows_ui::Look>().dark {
            paint.surface_container
        } else {
            paint.inverse_surface
        })
        .role(Aria::Button)
        .aria_label(name)
        .tab_index(0)
        .focus_visible(|card| card.border_2().border_color(paint.focus_ring))
        .children(still.map(|still| {
            img(ImageSource::Image(still))
                .size_full()
                .object_fit(ObjectFit::Cover)
        }))
        .child(corners(8., paint.surface))
        .child(
            row().absolute().inset_0().justify_center().child(
                row()
                    .justify_center()
                    .size(px(64.))
                    .rounded_full()
                    .bg(gpui::black().opacity(0.62))
                    .text_color(gpui::white())
                    .shadow(lifted())
                    .child(large("play_arrow-fill").size(px(36.))),
            ),
        )
        .on_click(move |_, window, cx| open_link(&to, window, cx))
        .named(format!("{id} card"));
    let under = div()
        .id(ElementId::from(SharedString::from(format!("{id} link"))))
        .text_size(px(14.))
        .text_color(paint.primary)
        .aria_label(caption.clone())
        .pressed(cx.paint().focus_ring)
        .hover(|link| link.underline())
        .says(caption)
        .on_click(move |_, window, cx| open_link(&link, window, cx));
    let video = column()
        .items_to_start()
        .gap(px(8.))
        .child(div().relative().w_full().child(card))
        .child(under);
    Some(video.into_any_element())
}

/// The picture or the video that stands between two questions. A title and a text have none.
pub fn media(
    id: impl Into<SharedString>,
    block: &Block,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    match block.kind {
        BlockKind::Image => shown(
            block.data.as_deref(),
            block.url.as_deref(),
            block.alt.as_deref(),
            None,
            window,
            cx,
        ),
        BlockKind::Video => video(id, block, window, cx),
        _ => None,
    }
}

/// Takes a file away again, by its id.
pub type Removes = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// The files that go with a title or a question. Each opens in the workspace. `removes` gives them a cross, for the
/// builder. None where there are none.
pub fn attachments(
    files: Option<&[Attachment]>,
    removes: Option<Removes>,
    cx: &App,
) -> Option<Div> {
    let files = files.filter(|files| !files.is_empty())?;
    let paint = cx.paint();
    let each = files.iter().map(|file| {
        let (id, name) = (file.id.clone(), file.name.clone());
        let press = div()
            .id(ElementId::from(SharedString::from(format!("file {id}"))))
            .along()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .min_h(px(32.))
            .px(px(10.))
            .py(px(5.))
            .rounded(px(7.))
            .cursor_pointer()
            .text_size(px(14.))
            .text_color(paint.primary)
            .role(Aria::Link)
            .aria_label(name.clone())
            .tab_index(0)
            .hover(|file| file.bg(paint.state_hover))
            .focus_visible(|file| file.bg(paint.state_hover))
            .child(symbol("attach_file").size(px(16.)))
            .child(div().min_w_0().says(name.clone()))
            .on_click(move |_, window, cx| open(Route::of(["file", &id]), window, cx))
            .named(format!("file {name}"));
        let cross = removes.clone().map(|removes| {
            let id = file.id.clone();
            let label = cx.text_with(
                "forms.media.removeFile",
                &[("name", file.name.as_str().into())],
            );
            let id_of = SharedString::from(format!("remove {id}"));
            tiny_icon_button(id_of, "close", label)
                .on_click(move |_, window, cx| removes(&id, window, cx))
        });
        row()
            .relative()
            .max_w_full()
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .child(press)
            .children(cross.map(|cross| div().pe(px(4.)).child(cross)))
    });
    let files = row().flex_wrap().gap(px(8.)).children(each);
    let note = div()
        .text_size(px(12.))
        .text_color(paint.on_surface_variant)
        .says(cx.text("forms.media.access"));
    Some(column().gap(px(6.)).child(files).child(note))
}

/// The number of a section on its card, such as "Section 2 of 3", in the form's color. The card under it has no
/// rounded corner there. It has a sign while the form is built.
pub fn tab(words: impl Into<SharedString>, sign: bool, theme: &Theme) -> Div {
    let accent = accent(theme);
    row()
        .gap(px(6.))
        .px(px(14.))
        .py(px(6.))
        .rounded_t(px(8.))
        .bg(accent)
        .text_color(ink_on(accent))
        .text_size(px(12.))
        .line_height(px(15.))
        .font_weight(MEDIUM)
        .children(sign.then(|| symbol("flip_to_front").size(px(14.))))
        .says(words.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};

    fn lines(format: serde_json::Value) -> Vec<Line> {
        from_value(format).unwrap()
    }

    #[test]
    fn looks_are_counted_as_the_page_counts_letters() {
        // The face takes two units of UTF-16 and four bytes, a Chinese letter one and three.
        let format =
            lines(json!([{ "runs": [{ "end": 2 }, { "end": 4, "bold": true }, { "end": 99 }] }]));
        let found = pieces("\u{1f600}\u{4f60}\u{597d}!", Some(&format));
        let bold = Look {
            bold: true,
            ..Look::default()
        };
        assert_eq!(
            found,
            [Piece::Lines(
                "\u{1f600}\u{4f60}\u{597d}!".into(),
                vec![(4..10, bold)]
            )]
        );
    }
    #[test]
    fn a_link_that_leads_to_no_page_is_text() {
        let format = lines(json!([{ "runs": [
            { "end": 1, "link": "javascript:alert(1)" }, { "end": 2, "link": "https://example.org" }] }]));
        let found = pieces("ab", Some(&format));
        let link = Look {
            link: Some("https://example.org".into()),
            ..Look::default()
        };
        assert_eq!(found, [Piece::Lines("ab".into(), vec![(1..2, link)])]);
    }
    #[test]
    fn a_list_begins_again_after_other_lines() {
        let format = lines(json!([
            { "list": "ol", "runs": [] }, { "list": "ol", "runs": [] }, { "runs": [] }, { "runs": [{ "end": 1, "italic": true }] },
            { "list": "ol", "runs": [] }, { "list": "ul", "runs": [] }]));
        let found = pieces("a\nb\nc\nd\ne\nf", Some(&format));
        let item = |sign: &str, text: &str| Piece::Item(sign.into(), text.into(), vec![]);
        let italic = Look {
            italic: true,
            ..Look::default()
        };
        assert_eq!(
            found,
            [
                item("1.", "a"),
                item("2.", "b"),
                Piece::Lines("c\nd".into(), vec![(2..3, italic)]),
                item("1.", "e"),
                item("\u{2022}", "f"),
            ]
        );
    }
    #[test]
    fn videos_of_youtube_are_known_by_their_ids() {
        let id = Some("dQw4w9WgXcQ".to_owned());
        assert_eq!(
            youtube("https://www.youtube.com/watch?t=1&v=dQw4w9WgXcQ"),
            id
        );
        assert_eq!(youtube("https://youtu.be/dQw4w9WgXcQ"), id);
        assert_eq!(youtube("https://m.youtube.com/shorts/dQw4w9WgXcQ"), id);
        assert_eq!(youtube("https://example.org/watch?v=dQw4w9WgXcQ"), None);
        assert_eq!(youtube("https://youtu.be/short"), None);
    }
    #[test]
    fn a_block_keeps_its_place_between_questions() {
        let questions: Vec<Question> =
            from_value(json!([{ "id": "a" }, { "id": "b" }, { "id": "c" }])).unwrap();
        let blocks: Vec<Block> =
            from_value(json!([{ "id": "y", "order": 9 }, { "id": "x", "order": 1 }])).unwrap();
        let all: Vec<_> = questions.iter().collect();
        let ids: Vec<_> = items(&all, Some(&blocks))
            .into_iter()
            .map(|item| match item {
                Item::Question(one) => one.id.clone(),
                Item::Block(one) => one.id.clone(),
            })
            .collect();
        assert_eq!(ids, ["a", "x", "b", "c", "y"]);
    }
    #[test]
    fn a_form_carries_only_pictures() {
        assert!(carried("data:image/png;base64,iVBORw0KGgo="));
        assert!(!carried("data:image/svg+xml;base64,PHN2Zz4="));
        assert!(!carried("data:image/png;base64,"));
        assert!(!carried("data:image/png;base64,a b"));
    }
    #[test]
    fn colors_are_read_and_what_is_on_them_is_seen() {
        assert_eq!(color("#fff"), Some(gpui::white()));
        assert_eq!(color("red"), None);
        assert_eq!(ink_on(color("#673ab7").unwrap()), gpui::white());
        assert_eq!(ink_on(color("#fdd835").unwrap()), gpui::black());
    }
}

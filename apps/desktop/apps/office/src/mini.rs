//! What a file looks like in its card, by `covers.tsx` and `Thumbnail.tsx` of the page: the picture the workspace keeps
//! of it, the sign of its kind until there is one, and its first words on white paper as long as nobody has written in
//! it. Paper is white in the dark as well.

use gpui::{App, Div, FontWeight, Hsla, Img, SharedString, div, prelude::*, px, relative};
use ows_ui::{
    Sides,
    cut::cut,
    kind::look,
    look::{hsla, over},
    parts::{column, row, sized},
};

/// The corners of a card and of the picture of a template, inside their line.
const ROUND: f32 = 7.;
/// The margins of a sheet of paper, as shares of its width.
const MARGINS: (f32, f32) = (0.083, 0.088);

/// What stands on paper and its lines, as `--ow-color-on-paper` and `--ow-color-paper-grid` of the page.
fn ink() -> Hsla {
    hsla(0x000000ff)
}
fn grid() -> Hsla {
    hsla(0xe1e3e1ff)
}

fn ground(margins: bool, width: f32) -> Div {
    let ground = div().relative().size_full().overflow_hidden();
    match margins {
        true => ground
            .rounded_t(px(ROUND))
            .bg(gpui::white())
            .px(px(width * MARGINS.0))
            .pt(px(width * MARGINS.1)),
        false => ground,
    }
}
/// The picture the workspace keeps: as wide as its frame, from its top, or `whole` in the middle of it.
pub fn kept(picture: Img, margins: bool, whole: bool, width: f32) -> Div {
    if whole {
        let picture = picture
            .size_full()
            .rounded_t(px(ROUND))
            .object_fit(gpui::ObjectFit::Contain);
        return ground(false, width)
            .rounded_t(px(ROUND))
            .bg(gpui::white())
            .child(picture);
    }
    let inner = width - if margins { 2. * width * MARGINS.0 } else { 0. };
    let round = if margins { 0. } else { ROUND };
    let picture = picture.w(px(inner)).flex_none().rounded_t(px(round));
    let cut = div().size_full().overflow_hidden().child(picture);
    ground(margins, width).child(cut)
}
/// The sign of its kind: somebody has written in it, and there is no picture of that yet.
pub fn sign(kind: &str, margins: bool, cx: &App) -> Div {
    let (icon, color) = look(kind, cx);
    // As a line, where the page has it so at this size.
    let icon = match icon {
        "app-smartdoc" => "app-smartdoc-line",
        icon => icon.trim_end_matches("-fill"),
    };
    let sign = row()
        .size_full()
        .justify_center()
        .child(sized(icon, 40.).text_color(color));
    sign.when(margins, |sign| sign.bg(gpui::white()))
}

/// The color of a sample's marks and that of its ground.
type Colors = (Hsla, Hsla);

/// The first words of a file. What has none is an empty page, and what is no page shows its kind.
pub fn drawn(
    kind: &str,
    margins: bool,
    words: &str,
    colors: Option<Colors>,
    width: f32,
    cx: &App,
) -> Div {
    let inner = width - if margins { 2. * width * MARGINS.0 } else { 0. };
    let one = inner / 100.;
    let paper = ground(margins, width)
        .rounded_t(px(ROUND))
        .bg(gpui::white());
    match kind {
        "doc" | "smartdoc" => paper.child(lines(words, one)),
        // The margin at the right stays free, over which the grid is wider than its page.
        "sheet" => {
            let cut = div().size_full().overflow_hidden();
            paper.child(cut.child(cells(words, colors, one)))
        }
        "slide" => paper.child(title(words, colors, one)),
        _ => paper.child(plain(kind, words, one, cx)),
    }
}
fn lines(words: &str, one: f32) -> Div {
    let mut all = words.split('\n');
    let title = all.next().unwrap_or_default().trim();
    let title = (!title.is_empty()).then(|| {
        div()
            .flex_none()
            .mb(px(one))
            .text_size(px(4.7 * one))
            .line_height(relative(1.3))
            .font_weight(FontWeight::BOLD)
            .child(SharedString::from(title.to_owned()))
    });
    let rest = all.take(12).map(|line| {
        div()
            .flex_none()
            .min_h(px(1.85 * 1.35 * one))
            .child(SharedString::from(line.trim().to_owned()))
    });
    column()
        .px(px(11.3 * one))
        .pt(px(11.5 * one))
        .text_size(px(1.85 * one))
        .line_height(relative(1.35))
        .text_color(ink())
        .children(title)
        .children(rest)
}
/// The grid goes on under the last row and over the right edge, as in a spreadsheet.
fn cells(words: &str, colors: Option<Colors>, one: f32) -> Div {
    let rows: Vec<Vec<&str>> = match words {
        "" => vec![],
        words => words
            .split('\n')
            .map(|row| row.split('\t').collect())
            .collect(),
    };
    let widest = rows.iter().map(Vec::len).max().unwrap_or(0).max(5);
    let shown = widest.min(6);
    let wide = 111. * one / shown as f32;
    let line = |at: usize| {
        let cells = (0..shown).map(|column| {
            let cell = rows.get(at).and_then(|row| row.get(column));
            let cell = cell.copied().unwrap_or_default().trim().to_owned();
            // The first line of a sample names its columns.
            let names = colors.filter(|_| at == 0 && !cell.is_empty());
            div()
                .flex_none()
                .w(px(wide))
                .h_full()
                .px(px(0.5 * one))
                .overflow_hidden()
                .whitespace_nowrap()
                .border_color(grid())
                .when(column > 0, |cell| cell.border_s_1())
                .when_some(names, |cell, (mark, _)| {
                    let cell = cell.bg(mark).border_color(mark).text_color(gpui::white());
                    cell.font_weight(FontWeight::BOLD)
                })
                .child(SharedString::from(cell))
        });
        row()
            .flex_none()
            .h(px(3.75 * one))
            .border_b_1()
            .border_color(grid())
            .children(cells)
    };
    column()
        .w(px(111. * one))
        .text_size(px(2.3 * one))
        .line_height(px(3.75 * one - 1.))
        .text_color(ink())
        .children((0..24).map(line))
}
/// The first slide with its title and what stands under it.
fn title(words: &str, colors: Option<Colors>, one: f32) -> Div {
    let mut words = words.split('\n').map(|line| line.trim().to_owned());
    let (title, under) = (words.next(), words.next());
    let line = |text: Option<String>, size: f32, high: f32| {
        let text = text.filter(|text| !text.is_empty())?;
        let line = div().w_full().truncate().text_size(px(size * one));
        Some(line.line_height(relative(high)).child(cut(text)))
    };
    column()
        .size_full()
        .justify_center()
        .gap(px(2.5 * one))
        .px(px(10. * one))
        .text_color(ink())
        .when_some(colors, |slide, (mark, ground)| {
            slide.rounded_t(px(ROUND)).bg(ground).text_color(mark)
        })
        .children(line(title, 8.6, 1.15))
        .children(line(under, 4.2, 1.3))
}
/// The sign of its kind on paper. The words of a smart table are the names of its tables, which stand under it as tabs.
fn plain(kind: &str, words: &str, one: f32, cx: &App) -> Div {
    let (icon, color) = look(kind, cx);
    let size = (28. * one).clamp(24., 56.);
    let icon = sized(icon, size).text_color(over(color, 0.55, gpui::white()));
    let names = words.split('\n').filter(|_| kind == "base");
    let names: Vec<_> = names.filter(|name| !name.is_empty()).take(3).collect();
    let tabs = (!names.is_empty()).then(|| {
        row()
            .absolute()
            .at_start()
            .at_end()
            .bottom_0()
            .gap(px(1.5 * one))
            .px(px(4. * one))
            .border_t_1()
            .border_color(grid())
            .bg(hsla(0xf8f8f8ff))
            .text_size(px(3.6 * one))
            .line_height(relative(1.))
            .text_color(hsla(0x4b4a4bff))
            .children(names.into_iter().map(|name| {
                div()
                    .max_w(px(34. * one))
                    .px(px(2. * one))
                    .py(px(2.4 * one))
                    .truncate()
                    .child(cut(name.to_owned()))
            }))
    });
    row()
        .relative()
        .size_full()
        .justify_center()
        .child(icon)
        .children(tabs)
}

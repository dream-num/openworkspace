//! A flowchart or a mind map in an answer, drawn from the code it was written as. The page's is
//! `modules/copilot/client/Diagram.tsx`.

mod plan;
mod read;

use crate::{panel::fold, prose::code, shown::framed};
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, PathBuilder, Pixels, Render, Role,
    SharedString, Styled, Window, canvas, div, point, prelude::*, px,
};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{Worded, bare, measured, row, small_button, tonal},
    sides,
};
use plan::{Place, Plan, plan};
use read::{Drawing, read};

/// How long the head of an arrow is, and how wide.
const HEAD: f32 = 9.;

pub struct Diagram {
    id: String,
    source: String,
    drawing: Drawing,
    plan: Plan,
    /// How much room there is, once that is known.
    room: Option<Pixels>,
    /// At its own size, and looked through.
    large: bool,
    shows_source: bool,
}
impl Diagram {
    /// Nothing where the source is more than can be drawn.
    pub fn new(id: String, source: &str) -> Option<Self> {
        let drawing = read(source)?;
        Some(Self {
            id,
            source: source.to_owned(),
            plan: plan(&drawing),
            drawing,
            room: None,
            large: false,
            shows_source: false,
        })
    }

    fn graph(&self, scale: f32, cx: &Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let ink = paint.on_surface_variant;
        let tree = self.drawing.tree;
        let at = move |(x, y): Place| point(px(x * scale), px(y * scale));
        let lines: Vec<Vec<Place>> = self
            .plan
            .edges
            .iter()
            .map(|(line, _)| line.clone())
            .collect();
        let lines = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let to = |place: Place| bounds.origin + at(place);
                for line in &lines {
                    let mut path = PathBuilder::stroke(px(1.5 * scale));
                    path.move_to(to(line[0]));
                    line[1..].iter().for_each(|place| path.line_to(to(*place)));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink);
                    }
                    let [.., before, end] = line[..] else {
                        continue;
                    };
                    let (dx, dy) = (end.0 - before.0, end.1 - before.1);
                    let length = dx.hypot(dy);
                    if tree || length < 0.1 {
                        continue;
                    }
                    let (dx, dy) = (dx / length * HEAD, dy / length * HEAD);
                    let foot = (end.0 - dx, end.1 - dy);
                    let mut head = PathBuilder::fill();
                    head.move_to(to(end));
                    head.line_to(to((foot.0 - dy / 2., foot.1 + dx / 2.)));
                    head.line_to(to((foot.0 + dy / 2., foot.1 - dx / 2.)));
                    head.close();
                    if let Ok(head) = head.build() {
                        window.paint_path(head, ink);
                    }
                }
            },
        );
        let nodes = self.drawing.nodes.iter().zip(&self.plan.nodes).enumerate();
        let nodes = nodes.map(|(place, (node, ((x, y), (width, height))))| {
            let stands_out = place == 0 || node.decision;
            let (ground, line, words) = match stands_out {
                true => (
                    paint.primary_container,
                    paint.primary_container,
                    paint.on_primary_container,
                ),
                false => (
                    paint.surface_container_low,
                    paint.outline_variant,
                    paint.on_surface,
                ),
            };
            let corner = at((x - width / 2., y - height / 2.));
            div()
                .absolute()
                .left(corner.x)
                .top(corner.y)
                .w(px(width * scale))
                .h(px(height * scale))
                .flex()
                .items_center()
                .justify_center()
                .p(px(4. * scale))
                .rounded(px(12. * scale))
                .border_1()
                .border_color(line)
                .bg(ground)
                .text_color(words)
                .text_size(px(13. * scale))
                .line_height(px(18. * scale))
                .text_center()
                .child(div().min_w_0().says(node.label.clone()))
        });
        let edges = self.drawing.edges.iter().zip(&self.plan.edges);
        let words = edges.filter(|(edge, _)| !edge.label.is_empty());
        // Of the card, `framed`.
        let ground = paint.surface;
        let words = words.map(|(edge, (_, (x, y)))| {
            // As wide as it may be, so that its middle is where it belongs.
            let (width, height) = (240., 18.);
            let corner = at((x - width / 2., y - height / 2.));
            div()
                .absolute()
                .left(corner.x)
                .top(corner.y)
                .w(px(width * scale))
                .flex()
                .justify_center()
                .text_center()
                .text_color(ink)
                .text_size(px(14. * scale))
                .line_height(px(height * scale))
                // The line stops before the words: they stand on the ground of the card.
                .child(
                    div()
                        .min_w_0()
                        .px(px(3. * scale))
                        .bg(ground)
                        .says(edge.label.clone()),
                )
        });
        let (width, height) = self.plan.size;
        div()
            .relative()
            .flex_none()
            .w(px(width * scale))
            .h(px(height * scale))
            .child(lines.absolute().top_0().at_start().size_full())
            .children(nodes)
            .children(words)
            .into_any_element()
    }
}

impl Render for Diagram {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match self.drawing.tree {
            true => cx.text("copilot.visual.map"),
            false => cx.text("copilot.visual.flow"),
        };
        let width = px(self.plan.size.0);
        let too_wide = self.room.is_some_and(|room| width > room + px(1.));
        let scale = match self.room {
            Some(room) if too_wide && !self.large => room / width,
            _ => 1.,
        };
        let turn = too_wide.then(|| {
            let words = match self.large {
                true => "copilot.visual.fit",
                false => "copilot.visual.actual",
            };
            let button = small_button("diagram-size").worded(cx.text(words));
            let button = match self.large {
                true => tonal(button, cx),
                false => bare(button, cx),
            };
            button
                .on_click(cx.listener(|this, _, _, cx| {
                    this.large = !this.large;
                    cx.notify();
                }))
                .named("diagram-size")
        });
        let head = row()
            .justify_between()
            .gap(px(8.))
            .child(div().font_weight(FontWeight::BOLD).says(title.clone()))
            .children(turn);
        let most = px(520.).min(ows_ui::frame::inner(window).size.height * 0.6);
        let view = div()
            .id(SharedString::from(format!("{} graph", self.id)))
            .role(Role::Group)
            .aria_label(title)
            .tab_index(0)
            .w_full()
            .max_h(most)
            .overflow_scroll()
            .child(
                div()
                    .flex()
                    .justify_center()
                    .min_w_full()
                    .w(width * scale)
                    .text_left()
                    .child({
                        let _fixed = sides::fixed();
                        self.graph(scale, cx)
                    }),
            );
        let measure = measured(
            |this: &mut Self, size, cx| {
                if this.room != Some(size.width) {
                    this.room = Some(size.width);
                    cx.notify();
                }
            },
            cx,
        );
        let open = self.shows_source;
        let source = fold("diagram-source", cx.text("copilot.visual.source"), open, cx)
            .text_color(cx.paint().on_surface_variant)
            .on_click(cx.listener(|this, _, _, cx| {
                this.shows_source = !this.shows_source;
                cx.notify();
            }));
        framed(cx)
            .gap(px(14.))
            .child(head)
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(view)
                    .child(measure)
                    .named("diagram"),
            )
            .child(source.named("diagram-source"))
            .children(open.then(|| code(&self.id, "mermaid", &self.source, true, cx)))
    }
}

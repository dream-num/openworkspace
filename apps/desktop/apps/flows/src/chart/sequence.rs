//! How the steps of a chart follow each other: the line between them with the places where one is put in, the paths of
//! a choice, and the frames around what repeats or may fail.

use super::{
    Act, Carried, Chart,
    cards::{Shown, WIDE},
};
use crate::{
    model::{
        ends::{End, last},
        tree::{Kind, Node, Path, ROOT, Slot},
    },
    words,
};
use gpui::{
    AnyElement, Context, Div, Hsla, Role, SharedString, div, prelude::*, px, relative,
    transparent_black,
};
use gpui_component::button::ButtonVariants;
use ows_ui::{
    Named, Paints, Sides, Words,
    look::over,
    parts::{Worded, column, icon_button, row, small_button, symbol},
    tip::Tip,
};

/// Where a part of the chart stands.
#[derive(Clone, Copy)]
pub(super) struct Within {
    /// How many choices it stands in, of those that are drawn.
    depth: usize,
    /// There is little room: what stands in a box has less around it.
    narrow: bool,
    /// How wide it is, measured as on the page.
    pub(super) wide: f32,
}
impl Within {
    fn inset(self) -> f32 {
        if self.narrow { 12. } else { 16. }
    }
    /// Inside the frame around steps.
    fn framed(self) -> Self {
        self.boxed(FRAME, self.inset(), 2.)
    }
    /// Inside a box as wide as this or as `most`, with this much around it and its line.
    fn boxed(self, most: f32, around: f32, line: f32) -> Self {
        let wide = self.wide.min(most) - 2. * (around + line);
        Self { wide, ..self }
    }
}
/// How wide the frame around steps gets.
const FRAME: f32 = 636.;
/// From how much room on the last steps of a flow stand two beside each other.
const BESIDE: f32 = 660.;

impl Chart {
    fn ink(&self, cx: &Context<Self>) -> Hsla {
        let paint = cx.paint();
        over(paint.outline, 0.38, paint.outline_variant)
    }
    fn at(&self, length: f32) -> gpui::Pixels {
        px(length * self.zoom)
    }
    /// The line from one part to the next.
    fn line(&self, high: f32, cx: &Context<Self>) -> Div {
        let line = div().flex_none().w(self.at(2.)).h(self.at(high));
        line.bg(self.ink(cx))
    }
    fn named_part(&self, label: &str, cx: &Context<Self>) -> Div {
        div()
            .w_full()
            .max_w(self.at(WIDE))
            .text_size(self.at(14.))
            .line_height(self.at(20.))
            .font_weight(ows_ui::MEDIUM)
            .text_color(cx.paint().on_surface_variant)
            .says(cx.text(label))
    }

    /// All of the chart, or the choice that is shown alone with the way that leads to it.
    pub(super) fn whole(&self, narrow: bool, wide: f32, cx: &mut Context<Self>) -> Div {
        const MOST: f32 = 800.;
        let root = column().w_full().max_w(self.at(MOST)).items_center();
        let within = Within {
            depth: 0,
            narrow,
            wide: wide.min(MOST),
        };
        if let Some(alone) = self.shown_alone().cloned() {
            let way = self.way(&alone, cx);
            return root.child(way).child(self.choice(&alone, true, within, cx));
        }
        let root = root
            .child(self.named_part("flows.chart.starter", cx).my(self.at(8.)))
            .child(self.start(within, cx))
            .child(self.named_part("flows.chart.actions", cx).mt(self.at(16.)));
        if self.nodes.is_empty() {
            return root.child(self.empty(cx));
        }
        root.child(self.sequence(&self.nodes, ROOT, within, cx))
    }

    /// The way to the choice that is shown alone: the whole flow, and the paths from choice to choice.
    fn way(&self, alone: &Node, cx: &mut Context<Self>) -> Div {
        let ink = cx.paint().on_surface;
        let word =
            |name: SharedString, words: SharedString| small_button(name).ghost().worded(words);
        let mut way = row()
            .w_full()
            .max_w(self.at(WIDE))
            .mb(px(12.))
            .flex_wrap()
            .gap(px(4.));
        for (at, (choice, path)) in self.trail(&alone.pointer).into_iter().enumerate() {
            let pointer = choice.pointer.clone();
            if at == 0 {
                let first = pointer.clone();
                let whole = word("whole-flow".into(), cx.text("flows.condition.whole"));
                way = way.child(
                    whole
                        .on_click(cx.listener(move |this, _, _, cx| this.enter(&first, true, cx)))
                        .named("whole-flow"),
                );
            }
            let label = match &path.when {
                Some(when) if path.label == cx.text("flows.panel.yesPath").as_ref() => {
                    words::condition(when, &self.asked, cx).into()
                }
                _ => SharedString::from(path.label.clone()),
            };
            let name = SharedString::from(format!("way {at}"));
            way = way
                .child(symbol("chevron_right").size(px(14.)).text_color(ink))
                .child(
                    word(name.clone(), label)
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.enter(&pointer, at == 0, cx)),
                        )
                        .named(name),
                );
        }
        way
    }

    /// Steps one under the other, with a place before, between and after them.
    fn sequence(&self, nodes: &[Node], at: &str, within: Within, cx: &mut Context<Self>) -> Div {
        let mut steps = column().w_full().min_w_0().items_center();
        let before = |index: usize, cx: &mut Context<Self>| match self.editable {
            true => self.place(at, index, false, cx),
            false => self.line(24., cx),
        };
        let ends = last(nodes).filter(|_| at == ROOT);
        let own = ends.as_ref().map_or(nodes.len(), |(index, _)| *index);
        for (index, node) in nodes[..own].iter().enumerate() {
            steps = steps.child(before(index, cx));
            steps = steps.child(self.part(node, within, cx));
        }
        if let Some((index, ends)) = ends {
            return steps.child(before(index, cx)).child(self.last_steps(
                &nodes[index],
                &ends,
                within,
                cx,
            ));
        }
        steps.when(self.editable, |steps| {
            steps.child(self.place(at, nodes.len(), true, cx))
        })
    }

    fn part(&self, node: &Node, within: Within, cx: &mut Context<Self>) -> Div {
        let part = column().w_full().min_w_0().items_center();
        match &node.kind {
            Kind::Branch(..) => self.choice(node, false, within, cx),
            Kind::Loop(steps) => {
                let at = format!("{}/do", node.pointer);
                let frame = self.frame(within, cx);
                let within = within.framed();
                let steps = self.sequence(steps, &at, within, cx);
                part.child(frame.child(self.step(node, true, within, cx)).child(steps))
                    .child(self.join("flows.step.afterLoop", 8., cx))
            }
            Kind::Group(steps) => {
                let at = format!("{}/do", node.pointer);
                let frame = self.frame(within, cx);
                let within = within.framed();
                let steps = self.sequence(steps, &at, within, cx);
                part.child(frame.child(self.step(node, true, within, cx)).child(steps))
            }
            Kind::Try(steps, rescue) => {
                let paint = cx.paint();
                let label = |id, ground, ink| self.label(cx.text(id), ground, ink);
                let tried = label(
                    "flows.chart.tryBody",
                    paint.secondary_container,
                    paint.on_secondary_container,
                );
                let caught = label(
                    "flows.chart.catchBody",
                    paint.error_container,
                    paint.on_error_container,
                );
                let frame = self.frame(within, cx);
                let within = within.framed();
                let body = self.sequence(steps, &format!("{}/try", node.pointer), within, cx);
                let at = format!("{}/catch/do", node.pointer);
                let rescue = self.sequence(rescue, &at, within, cx);
                let side = || column().w_full().items_center().mt(self.at(12.));
                let caught = side()
                    .pt(self.at(12.))
                    .border_t_2()
                    .border_dashed()
                    .border_color(paint.outline_variant)
                    .child(caught)
                    .child(rescue);
                part.child(
                    frame
                        .child(self.step(node, true, within, cx))
                        .child(side().child(tried).child(body))
                        .child(caught),
                )
            }
            _ => part.child(self.step(node, true, within, cx)),
        }
    }

    /// A choice: its card, its paths in boxes, and where they rejoin.
    fn choice(&self, node: &Node, alone: bool, within: Within, cx: &mut Context<Self>) -> Div {
        let part = column().w_full().min_w_0().items_center();
        let Kind::Branch(_, paths) = &node.kind else {
            return part;
        };
        let head = self.step(node, !alone, within, cx);
        if self.editable && within.depth >= 2 {
            let pointer = node.pointer.clone();
            let count = [("count", paths.len().into())];
            let enter = small_button(SharedString::from(format!("enter {pointer}")))
                .ghost()
                .worded(cx.text_with("flows.condition.enter", &count))
                .on_click(cx.listener(move |this, _, _, cx| this.enter(&pointer, false, cx)))
                .named(format!("enter {}", node.name));
            return part.child(head).child(div().my(self.at(8.)).child(enter));
        }
        let open = !self.folded.contains(&node.pointer);
        let fold = self.unfolds(node, open, cx);
        if !open {
            let count = paths.iter().map(|path| path.steps.len()).sum::<usize>();
            let count = [("count", count.into())];
            return part.child(head).child(
                column()
                    .relative()
                    .w_full()
                    .items_center()
                    .pt(self.at(24.))
                    .pb(self.at(8.))
                    .text_size(self.at(12.))
                    .text_color(cx.paint().on_surface_variant)
                    .says(cx.text_with("flows.chart.folded", &count))
                    .child(fold),
            );
        }
        let is_deep = |step: &Node| {
            matches!(
                step.kind,
                Kind::Branch(..) | Kind::Loop(_) | Kind::Try(..) | Kind::Group(_)
            )
        };
        let many = paths.len() > 2;
        let nested = paths.iter().any(|path| path.steps.iter().any(is_deep));
        let room = self.scroll.bounds().size.width;
        let beside = within.depth == 0 && !many && !nested && room >= px(580.);
        let gap = if within.depth > 0 || within.narrow {
            16.
        } else {
            20.
        };
        let most = match beside {
            true => (within.wide - gap) / 2.,
            false => WIDE,
        };
        let inner = Within {
            depth: within.depth + 1,
            ..within.boxed(most, within.inset(), 1.)
        };
        let taken = self.faces.get(&node.pointer);
        let taken = taken.map(|face| face.taken.clone()).unwrap_or_default();
        let paths: Vec<_> = paths
            .iter()
            .enumerate()
            .map(|(at, path)| self.path(node, path, many.then_some(at), &taken, inner, cx))
            .collect();
        let gap = self.at(gap);
        let (above, below) = match beside {
            true => (self.bracket(true, cx), self.bracket(false, cx)),
            false => (self.line(36., cx), self.line(20., cx)),
        };
        let above = column()
            .relative()
            .w_full()
            .h(self.at(36.))
            .justify_to_end()
            .items_center()
            .child(above)
            .child(fold);
        let ways = column()
            .w_full()
            .items_center()
            .when(!beside, |ways| ways.max_w(self.at(WIDE)))
            .child(above)
            .child(if beside {
                row().items_stretch().w_full().gap(gap).children(
                    paths
                        .into_iter()
                        .map(|path| div().along().flex_1().min_w_0().child(path)),
                )
            } else {
                column().w_full().gap(gap).children(paths)
            })
            .child(below);
        part.child(head)
            .child(ways)
            .child(self.join("flows.condition.merge", 4., cx))
    }

    /// The line that leads to two paths which stand side by side, or from both.
    fn bracket(&self, above: bool, cx: &Context<Self>) -> Div {
        let (ink, round) = (self.ink(cx), self.at(12.));
        let bracket = div()
            .absolute()
            .starts_at(relative(0.25))
            .ends_at(relative(0.25))
            .mx(self.at(-5.))
            .border_s(self.at(2.))
            .border_e(self.at(2.))
            .border_color(ink);
        let bracket = match above {
            true => bracket
                .bottom_0()
                .h(self.at(22.))
                .border_t(self.at(2.))
                .rounded_t(round),
            false => bracket
                .top_0()
                .h(self.at(20.))
                .border_b(self.at(2.))
                .rounded_b(round),
        };
        if above {
            return div().w_full().h_full().child(bracket);
        }
        div().relative().w_full().h(self.at(20.)).child(bracket)
    }

    fn unfolds(&self, node: &Node, open: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (icon, label) = match open {
            true => ("keyboard_arrow_down", "flows.chart.fold"),
            false => ("chevron_right", "flows.chart.unfold"),
        };
        let pointer = node.pointer.clone();
        let fold = icon_button(
            SharedString::from(format!("fold {pointer}")),
            icon,
            cx.text(label),
        )
        .w(self.at(30.))
        .h(self.at(30.))
        .rounded_full()
        .border_1()
        .border_color(paint.outline_variant)
        .bg(paint.surface)
        .on_click(cx.listener(move |this, _, _, cx| this.fold(&pointer, cx)))
        .named(format!("fold {}", node.name));
        row()
            .absolute()
            .top(self.at(-15.))
            .at_start()
            .at_end()
            .justify_center()
            .child(fold)
    }

    /// One path in its box: its name, when it is taken, and its steps.
    fn path(
        &self,
        node: &Node,
        path: &Path,
        number: Option<usize>,
        taken: &[String],
        within: Within,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let is_taken = taken.contains(&path.case);
        let slot = self.inserting.as_ref();
        let is_filled = slot.is_some_and(|slot| slot.sequence == path.sequence);
        let words: SharedString = match number {
            Some(at) => format!("{}. {}", at + 1, path.label).into(),
            None => path.label.clone().into(),
        };
        let (ground, ink) = match is_taken || is_filled {
            true => (paint.primary, paint.on_primary),
            false => (paint.secondary_container, paint.on_secondary_container),
        };
        let pointer = node.pointer.clone();
        let label = self
            .label(words, ground, ink)
            .id(SharedString::from(format!("path {}", path.sequence)))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Act::Select(pointer.clone()))))
            .named(format!("path {}", path.label));
        let rule = number.map(|_| {
            let rule = path.when.as_ref().map_or_else(
                || cx.text("flows.condition.fallback"),
                |when| words::condition(when, &self.asked, cx).into(),
            );
            self.small(rule, cx).py(self.at(4.))
        });
        let none = path.steps.is_empty();
        let skip = cx.text("flows.condition.skip");
        let none = none.then(|| self.small(skip, cx).py(self.at(12.)));
        self.way_box(is_taken || is_filled, !taken.is_empty() && !is_taken, cx)
            .p(self.at(within.inset()))
            .when(self.editable, |path| path.pb(self.at(8.)))
            .when(within.depth > 1, |path| path.bg(paint.surface_container))
            .child(self.way_head(label, is_taken, cx))
            .children(rule)
            .children(none)
            .child(self.sequence(&path.steps, &path.sequence, within, cx))
            .into_any_element()
    }

    /// The box around a path. One that a run did not take is pale beside the one it did.
    fn way_box(&self, is_lit: bool, is_pale: bool, cx: &Context<Self>) -> Div {
        let paint = cx.paint();
        column()
            .w_full()
            .min_w_0()
            .items_center()
            .border_1()
            .border_color(match is_lit {
                true => paint.primary,
                false => paint.outline_variant,
            })
            .rounded(self.at(16.))
            .bg(paint.surface_container_low)
            .when(is_pale, |path| path.opacity(0.65))
    }
    /// What a path is called, and whether a run took it.
    fn way_head(&self, label: impl IntoElement, is_taken: bool, cx: &Context<Self>) -> Div {
        // As wide as the box: only then is a name on two lines as high as it is.
        row()
            .w_full()
            .flex_wrap()
            .justify_center()
            .gap(self.at(6.))
            .child(label)
            .when(is_taken, |heading| {
                heading.child(
                    div()
                        .text_size(self.at(12.))
                        .line_height(self.at(16.))
                        .font_weight(ows_ui::MEDIUM)
                        .text_color(cx.paint().primary)
                        .says(cx.text("flows.condition.matched")),
                )
            })
    }
    /// What a path says of itself under its name.
    fn small(&self, words: SharedString, cx: &Context<Self>) -> Div {
        div()
            .max_w_full()
            .px(self.at(8.))
            .text_center()
            .text_size(self.at(12.))
            .line_height(self.at(16.))
            .text_color(cx.paint().on_surface_variant)
            .says(words)
    }

    /// The choice the flow ends with, and under it the last step of each of its paths. Nothing comes after them and
    /// nothing is put in, since every path ends the flow.
    fn last_steps(
        &self,
        choice: &Node,
        ends: &[End],
        within: Within,
        cx: &mut Context<Self>,
    ) -> Div {
        const GAP: f32 = 12.;
        const AROUND: f32 = 14.;
        let beside = self.scroll.bounds().size.width >= px(BESIDE);
        let taken = self.faces.get(&choice.pointer);
        let taken = taken.map(|face| face.taken.clone()).unwrap_or_default();
        let paint = cx.paint();
        let mut shown = Shown::of(choice, true, within, cx);
        let count = [("count", ends.len().into())];
        shown.icon = "call_split";
        shown.title = cx.text("flows.step.checkIf");
        shown.line = Some(cx.text_with("flows.condition.first", &count));
        shown.leads = true;
        let head = self.card(&choice.pointer, Some(choice), shown, cx);
        let boxes = ends.iter().enumerate().map(|(at, end)| {
            let is_taken = taken.iter().any(|name| name == end.name);
            let alone = !beside || at + 1 == ends.len() && at % 2 == 0;
            let wide = match alone {
                true => within.wide,
                false => (within.wide - GAP) / 2.,
            };
            let (ground, ink) = match is_taken {
                true => (paint.primary, paint.on_primary),
                false => (paint.secondary_container, paint.on_secondary_container),
            };
            let words = format!("{}. {}", at + 1, words::end_title(end, cx));
            let label = self.label(words.into(), ground, ink).text_center();
            let node = end.target;
            let mut shown = Shown::of(node, true, within.boxed(wide, AROUND, 1.), cx);
            let said = if end.approval.is_some() {
                let line = cx.text("flows.paths.human");
                Some(("admin_panel_settings", "flows.paths.submit", line))
            } else if end.review {
                let line = node.name.clone().into();
                Some(("back_hand", "flows.paths.stop", line))
            } else {
                None
            };
            if let Some((icon, title, line)) = said {
                (shown.icon, shown.title) = (icon, cx.text(title));
                (shown.app, shown.line) = (None, Some(line));
            }
            let rule = self.small(words::end_summary(end, cx), cx);
            let whole = self
                .way_box(is_taken, !taken.is_empty() && !is_taken, cx)
                .p(self.at(AROUND))
                .gap(self.at(6.))
                .child(self.way_head(label, is_taken, cx))
                .child(rule.py(self.at(4.)))
                .child(self.card(&node.pointer, Some(node), shown, cx).mt_auto())
                .named(format!("end {}", end.name));
            div()
                .along()
                .min_w_0()
                .map(|place| match alone {
                    true => place.w_full(),
                    false => place.flex_1(),
                })
                .child(whole)
        });
        let mut boxes = boxes.collect::<Vec<_>>().into_iter();
        let mut lines = vec![];
        while let Some(first) = boxes.next() {
            let second = beside.then(|| boxes.next()).flatten();
            let line = row().items_stretch().w_full().gap(self.at(GAP));
            lines.push(line.child(first).children(second));
        }
        let gap = if within.narrow { 16. } else { GAP };
        column()
            .w_full()
            .min_w_0()
            .items_center()
            .child(head)
            .child(self.line(36., cx))
            .child(column().w_full().gap(self.at(gap)).children(lines))
    }

    fn label(&self, words: SharedString, ground: Hsla, ink: Hsla) -> Div {
        div()
            .max_w_full()
            .px(self.at(12.))
            .py(self.at(4.))
            .rounded_full()
            .bg(ground)
            .text_color(ink)
            .text_size(self.at(12.))
            .line_height(self.at(16.))
            .font_weight(ows_ui::MEDIUM)
            .says(words)
    }

    /// Around steps that belong to the one at their top.
    fn frame(&self, within: Within, cx: &Context<Self>) -> Div {
        column()
            .w_full()
            .max_w(self.at(FRAME))
            .items_center()
            .p(self.at(within.inset()))
            .when(self.editable, |frame| frame.pb(self.at(8.)))
            .border_2()
            .border_dashed()
            .border_color(cx.paint().outline_variant)
            .rounded(self.at(16.))
    }

    /// Words in the line, where what came apart goes on as one.
    fn join(&self, label: &str, around: f32, cx: &Context<Self>) -> Div {
        let line = || {
            let line = div().flex_none().w(self.at(36.)).h(px(1.));
            line.bg(self.ink(cx))
        };
        row()
            .max_w_full()
            .my(self.at(around))
            .gap(self.at(8.))
            .text_size(self.at(12.))
            .line_height(self.at(16.))
            .text_color(cx.paint().on_surface_variant)
            .child(line())
            .child(div().min_w_0().text_center().says(cx.text(label)))
            .child(line())
    }

    /// Where a step is put in, or let go.
    fn place(&self, sequence: &str, index: usize, last: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let slot = Slot {
            sequence: sequence.to_owned(),
            index,
        };
        let open = self.inserting.as_ref() == Some(&slot);
        let ends = last && sequence == ROOT;
        let high = match (ends, last) {
            (true, _) => 60.,
            (_, true) => 36.,
            _ => 40.,
        };
        let label = cx.text(if ends {
            "flows.add.title"
        } else {
            "flows.chart.add"
        });
        let name = format!("place {sequence}#{index}");
        let group = SharedString::from(format!("over {name}"));
        let (ground, ink) = match open {
            true => (paint.primary, paint.on_primary),
            false if ends => (paint.page, paint.primary),
            false => (paint.page, paint.on_surface_variant),
        };
        let sign = row()
            .justify_center()
            .gap(self.at(6.))
            .h(self.at(if ends { 40. } else { 24. }))
            .map(|sign| match ends {
                true => sign.px(self.at(16.)),
                false => sign.w(self.at(24.)),
            })
            .rounded_full()
            .border_1()
            .border_color(match (open, ends) {
                (true, _) => paint.primary,
                (_, true) => transparent_black(),
                _ => paint.outline,
            })
            .when(cx.has_active_drag(), |sign| {
                sign.border_dashed().border_color(paint.outline)
            })
            .bg(ground)
            .text_color(ink)
            .when(open, |sign| {
                sign.shadow(vec![gpui::BoxShadow {
                    color: paint.primary_container,
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: self.at(4.),
                    inset: false,
                }])
            })
            .when(!open, |sign| {
                sign.group_hover(group.clone(), |sign| {
                    let sign = sign.bg(paint.primary_container).text_color(paint.primary);
                    if ends {
                        sign
                    } else {
                        sign.border_color(paint.primary)
                    }
                })
            })
            .group_drag_over::<Carried>(group.clone(), |sign| {
                sign.border_color(paint.primary)
                    .bg(paint.primary_container)
                    .text_color(paint.primary)
            })
            .child(symbol("add").size(self.at(16.)))
            .when(ends, |sign| {
                sign.child(
                    div()
                        .text_size(self.at(14.))
                        .line_height(self.at(20.))
                        .font_weight(ows_ui::MEDIUM)
                        .whitespace_nowrap()
                        .says(label.clone()),
                )
            });
        // The sign is small, but all of the gap takes a click and a step that is let go.
        let (put, dropped) = (slot.clone(), slot);
        // The last place says what it is by itself.
        let said = (!ends).then(|| label.clone());
        let place = row()
            .id(SharedString::from(name.clone()))
            .group(group)
            .role(Role::Button)
            .aria_label(label)
            .when_some(said, |place, said| place.tip(said))
            .absolute()
            .top_0()
            .h_full()
            .min_w(self.at(42.))
            .justify_center()
            .cursor_pointer()
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Act::Insert(put.clone()))))
            .on_drop(cx.listener(move |_, carried: &Carried, _, cx| {
                cx.emit(Act::Move(carried.pointer.clone(), dropped.clone()));
            }))
            .child(sign)
            .named(name);
        div()
            .relative()
            .flex_none()
            .w_full()
            .h(self.at(high))
            .flex()
            .justify_center()
            .child(self.line(high, cx))
            .child(place)
    }

    /// A flow without steps: the first is put in here.
    fn empty(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let slot = Slot {
            sequence: ROOT.to_owned(),
            index: 0,
        };
        let problem = self.faces.get(ROOT).and_then(|face| face.problem.clone());
        let wrong = problem.is_some();
        let card = row()
            .id("first-step")
            .w_full()
            .min_h(self.at(64.))
            .gap(self.at(12.))
            .px(self.at(16.))
            .py(self.at(12.))
            .font_weight(ows_ui::MEDIUM)
            .text_size(self.at(14.));
        let card = match self.editable {
            true => card
                .role(Role::Button)
                .aria_label(cx.text("flows.chart.chooseStep"))
                .text_color(paint.primary)
                .cursor_pointer()
                .child(
                    row()
                        .flex_none()
                        .justify_center()
                        .size(self.at(40.))
                        .rounded(self.at(8.))
                        .bg(paint.page)
                        .text_color(paint.on_surface_variant)
                        .child(symbol("add").size(self.at(20.))),
                )
                .says(cx.text("flows.chart.chooseStep"))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Act::Insert(slot.clone())))),
            false => card.says(cx.text("flows.chart.noSteps")),
        };
        let finding = problem.map(|problem| {
            div()
                .px(self.at(12.))
                .py(self.at(8.))
                .border_t_1()
                .border_color(paint.divider_soft)
                .text_size(self.at(14.))
                .line_height(self.at(20.))
                .text_color(paint.error)
                .says(problem.said)
        });
        let is_open = self.inserting.is_some();
        div()
            .w_full()
            .pt(self.at(24.))
            .flex()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(self.at(WIDE))
                    .rounded(self.at(12.))
                    .border_1()
                    .border_color(match (is_open, wrong) {
                        (true, _) => paint.primary,
                        (_, true) => paint.error,
                        _ => paint.outline_variant,
                    })
                    .bg(if wrong {
                        paint.error_container
                    } else {
                        paint.surface
                    })
                    .child(card)
                    .children(finding)
                    .named(format!("place {ROOT}#0")),
            )
    }
}

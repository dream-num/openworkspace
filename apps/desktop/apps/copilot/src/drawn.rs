//! How a turn looks: the person's words on the right, and under them what the assistant did and answered.

use crate::{
    acted,
    answer::{self, Piece},
    asked,
    order::Place,
    panel::fold,
    prose::{code, prose},
    rating::Rating,
    said::chip,
    shown::{Insert, Shown},
    talk::Talk,
    turn::{Part, Turn},
    visual::Visual,
};
use gpui::{
    AnyElement, AnyView, App, AppContext, ClipboardItem, Context, Entity, FontWeight,
    HighlightStyle, IntoElement, ParentElement, Render, Role, SharedString, Styled, Subscription,
    Window, div, prelude::*, px, relative,
};
use gpui_component::{ActiveTheme, Disableable, Sizable, spinner::Spinner};
use ows_api::copilot::run_read::Attachment;
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, Words,
    flow::Rich,
    open,
    parts::{column, glyph, icon_button, row, symbol, tiny_icon_button, toast},
    program,
};

/// How wide the conversation is at most: longer lines are hard to read.
pub const WIDTH: f32 = 680.;

/// The name of a capability: the page's, else the one it came with, else its id as words.
pub fn capability_title(id: &str, variant: &str, title: &str, cx: &gpui::App) -> SharedString {
    let language = cx.language();
    let named = |variant: &str| language.text_if(&format!("copilot.capability.{id}{variant}"));
    named(variant)
        .or_else(|| named(""))
        .or_else(|| (!title.is_empty()).then(|| title.to_owned().into()))
        .unwrap_or_else(|| id.replace('.', " ").into())
}

impl Talk {
    /// One entry of the list.
    pub fn draw(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let body = match (self.place(at), &self.pending, &self.notices) {
            (Some(Place::Told(at)), _, Some(notices)) => notices
                .clone()
                .update(cx, |notices, cx| notices.one(at, window, cx)),
            (Some(Place::Turn(at)), ..) if at < self.rows.len() => self.turn(at, window, cx),
            (Some(Place::Pending), Some(pending), _) => {
                let files = pending.files.iter().map(|file| Attachment {
                    id: file.id.clone(),
                    name: file.name.clone(),
                    kind: file.kind.clone(),
                    ..Default::default()
                });
                let files: Vec<_> = files.collect();
                asked::pending(&pending.prompt, &files, window, cx)
                    .child(activity(cx.text("copilot.activity.sending"), cx))
                    .into_any_element()
            }
            _ => div().into_any_element(),
        };
        let body = div().w_full().child(body);
        let body = body.when(!self.beside, |body| body.max_w(px(WIDTH)));
        div()
            .w_full()
            .flex()
            .justify_center()
            .px(px(self.margin()))
            .py(px(12.))
            .child(body)
            .into_any_element()
    }

    /// One turn, in the order of the page's `TurnView`.
    fn turn(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let turn = self.rows[at].turn.clone();
        let run = &turn.run;
        let working = !turn.ended();
        let said = self.recording(at, cx);
        let said = said.map(|said| row().justify_to_end().child(said));
        let target = run.target.as_ref().filter(|_| working);
        let target = target.and_then(|target| target.name.as_ref());
        let target = target.map(|name| works_on(name, cx));
        let mut body = column()
            // The turns of a conversation have parts of the same names.
            .id(SharedString::from(format!("turn {}", run.id)))
            .group("turn")
            .relative()
            .gap(px(12.))
            .child(self.asked(at, window, cx))
            .children(said)
            .children(target)
            .children(self.times(at, cx))
            .children(self.worked(at, &turn, window, cx));
        if let Some(flow) = run.flow_draft.clone() {
            let link = Route::of(["flows", "f", &flow]);
            let words = cx.text("copilot.flow.previewDraft");
            let look = chip("flow-draft", cx)
                .role(Role::Link)
                .aria_label(words.clone())
                .says(words)
                .on_click(move |_, window, cx| open(link.clone(), window, cx));
            body = body.child(look.named("flow-draft"));
        }
        if let Some(skills) = run.skills.as_ref().filter(|skills| !skills.is_empty()) {
            let names: Vec<_> = skills.iter().map(|skill| skill.name.as_str()).collect();
            let given = [
                ("count", names.len().into()),
                ("names", names.join(", ").into()),
            ];
            body = body.child(note(cx.text_with("copilot.skills.used", &given), cx));
        }
        body = body.children(self.cited(at, cx));
        if run.state == "running" && turn.ask().is_none() {
            body = body.child(activity(progress(&turn, cx), cx));
        }
        let proposal = self.proposals.get(&run.id);
        let dropped = proposal.is_some_and(|one| one.is_dropped());
        if !working && !dropped && !run.answer.trim().is_empty() {
            let rating = self.rating(&run.id, cx);
            let skill = run.skills.iter().flatten().next();
            let skill = skill.map(|skill| skill.id.clone());
            let wanted = self
                .is_latest(at, cx)
                .then(|| rating.update(cx, |rating, cx| rating.wanted("copilot", skill, cx)));
            body = body
                .child(self.after(at, &rating, cx))
                .children(self.read_of(at, cx))
                .children(wanted.flatten());
        }
        if let Some(ask) = turn.ask() {
            let step = run.steps.iter().find(|step| step.call == ask.call);
            let title = step.map_or("", |step| &step.title);
            body = body.child(self.ask(&run.id, ask, title, cx));
        }
        let failed = run.state == "failed" && turn.outputs().is_empty();
        let failed = failed.then(|| {
            // Keep the technical report with the failed step.
            let told = !turn.scoped() && turn.steps().any(|step| step.outcome == "failed");
            let why = run.error.clone().filter(|_| !told).unwrap_or_default();
            let details = told.then(|| self.details(at, cx)).flatten();
            broken(why.into(), cx).children(details).named("run-failed")
        });
        let kept = run.error.as_ref().filter(|_| run.state == "done");
        let kept = kept.map(|error| {
            // The sources are named by the person: a missing one is said to be so, and not what the check found.
            let chosen = run.source_selection.iter().flatten();
            let chosen = chosen.map(|source| source.kind.as_str());
            let mut cited = run.source_citations.iter().flatten();
            let missing = chosen.into_iter().any(|kind| kind == "project")
                && !cited.any(|citation| citation.kind == "project");
            match missing {
                true => cx.text("copilot.project.cannotVerify"),
                false => error.into(),
            }
        });
        let stopped = run.state == "cancelled";
        let stopped = stopped.then(|| {
            let words = note(cx.text("copilot.cancelled"), cx);
            words.relative().named("run-stopped")
        });
        body.children(failed)
            .children(kept.map(|words| note(words, cx)))
            .children(stopped)
            .named(format!("turn {}", run.id))
            .into_any_element()
    }

    /// What the assistant did and wrote, in order, and the files it made.
    fn worked(
        &mut self,
        at: usize,
        turn: &Turn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let run = &turn.run;
        let mut parts: Vec<AnyElement> = vec![];
        if let Some(card) = run.admin_review.clone() {
            parts.push(self.review(at, card, window, cx).into_any_element());
        } else {
            // Calls that followed each other stand together, in the order of everything else.
            let called = |part: &Part| matches!(part, Part::Step { .. });
            let mut next = 0;
            for these in turn
                .parts
                .chunk_by(|one, other| called(one) && called(other))
            {
                let place = next;
                next += these.len();
                match &these[0] {
                    // It is shown whole, as it will read in its place.
                    Part::Text { .. } if self.proposals.contains_key(&run.id) => {}
                    Part::Text { message, text } => {
                        let key = format!("{}-{message}", run.id);
                        parts.extend(self.answer(at, &key, text, turn.ended(), window, cx));
                    }
                    Part::Said(text) => {
                        let words = div().max_w(relative(0.85));
                        let words = words.child(asked::words(text, None, cx));
                        let line = row().w_full().justify_to_end().child(words);
                        parts.push(line.into_any_element());
                    }
                    Part::Step { .. } => parts.extend(self.steps(at, place..next, cx)),
                }
            }
        }
        parts.extend(self.proposed(at, cx));
        parts.extend(self.recovery(at, cx));
        let outputs = turn.outputs();
        if !outputs.is_empty() {
            parts.extend(self.made(at, turn, &outputs, cx));
        }
        // Before the first step, the progress line alone takes the space below the prompt.
        if run.state == "running" && parts.is_empty() {
            return None;
        }
        Some(column().gap(px(8.)).children(parts))
    }

    /// The files a run made. Where it broke off after that, they are what there is.
    fn made(
        &mut self,
        at: usize,
        turn: &Turn,
        outputs: &[(String, Option<String>)],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let run = &turn.run;
        let partial = (run.state == "failed").then(|| {
            broken(cx.text("copilot.output.partial"), cx)
                .children(self.details(at, cx))
                .named("run-failed")
                .into_any_element()
        });
        let among = outputs.len() > 1;
        let cards = outputs.iter().map(|output| {
            let card = self.output(at, output, among, cx);
            div()
                .when(among, |place| {
                    place.flex_1().min_w(px(216.)).max_w(px(424.))
                })
                .when(!among, |place| place.w_full())
                .child(card)
        });
        let cards: Vec<_> = cards.collect();
        let cards = row()
            .items_start()
            .flex_wrap()
            .gap(px(12.))
            .px(px(4.))
            .children(cards);
        partial
            .into_iter()
            .chain([cards.into_any_element()])
            .collect()
    }

    /// The whole report of a run that broke off, behind a line.
    fn details(&self, at: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let run = &self.rows[at].turn.run;
        let error = run.error.clone()?;
        let key = format!("details {}", run.id);
        let open = self.open.contains(&key);
        let report = open.then(|| {
            let id = SharedString::from(format!("report-{}", run.id));
            acted::report(id, error.into(), cx)
        });
        let words = cx.text("copilot.source.details");
        let head = fold("run-details", words, open, cx)
            .mt(px(4.))
            .text_color(cx.paint().on_error_container)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&key) {
                    this.open.insert(key.clone());
                }
                this.grew(at, cx);
            }));
        let details = column().child(head.named("run-details")).children(report);
        Some(details.into_any_element())
    }

    /// What can be done with a question that was asked: it is taken along, changed, or asked again.
    pub fn over_question(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let prompt = self.rows[at].turn.run.prompt.clone();
        let copied = prompt.clone();
        let copy = tiny_icon_button(
            ("copy-question", at),
            "content_copy",
            cx.text("copilot.copyQuestion"),
        )
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
        });
        let edit = tiny_icon_button(
            ("edit-question", at),
            "edit",
            cx.text("copilot.editQuestion"),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.composer
                .update(cx, |one, cx| one.write(&prompt, window, cx));
        }));
        let prompt = self.rows[at].turn.run.prompt.clone();
        let again = tiny_icon_button(("again", at), "refresh", cx.text("copilot.askAgain"))
            .disabled(self.running().is_some())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.say(prompt.clone(), window, cx);
            }));
        row()
            .child(copy.named("copy-question"))
            .child(edit.named("edit-question"))
            .children((self.rows[at].turn.ended()).then(|| again.named("ask-again")))
            .into_any_element()
    }

    fn answer(
        &mut self,
        at: usize,
        key: &str,
        text: &str,
        whole: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let pieces = answer::pieces(text, whole);
        let mut drawn = vec![];
        for (place, piece) in pieces.into_iter().enumerate() {
            let id = format!("{key}-{place}");
            drawn.push(match piece {
                Piece::Text(text) => div()
                    .w_full()
                    .min_w_0()
                    .px(px(4.))
                    .line_height(px(24.))
                    .child(prose(id, text, cx))
                    .into_any_element(),
                Piece::Code {
                    name,
                    source,
                    whole,
                } => {
                    let drawing = (whole && name == "mermaid")
                        .then(|| self.diagram(at, &id, &source, cx))
                        .flatten();
                    match drawing {
                        Some(drawing) => drawing.into_any_element(),
                        None => code(&id, &name, &source, whole, cx),
                    }
                }
                Piece::View(visual) => self.shown(at, id, &visual, window, cx).into_any_element(),
                Piece::Draft(text) => self.draft(at, id, &text, window, cx).into_any_element(),
                Piece::Checklist(items) => self.checklist(at, id, items, cx).into_any_element(),
                Piece::Choices(options) => {
                    let composer = self.composer.clone();
                    choices(
                        options,
                        std::rc::Rc::new(move |choice, window, cx| {
                            composer.update(cx, |one, cx| one.write(choice, window, cx));
                        }),
                        cx,
                    )
                }
                Piece::Page(source) => self.written(at, id, source, cx).into_any_element(),
                Piece::Source(source) => self.source(at, id, &source, whole, cx),
            });
        }
        drawn
    }

    /// A block that is still written, or that cannot be shown: what it holds is behind a line.
    fn source(
        &self,
        at: usize,
        id: String,
        source: &str,
        whole: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let words = match whole {
            true => "copilot.visual.unavailable",
            false => "copilot.visual.source",
        };
        let open = self.open.contains(&id);
        let key = id.clone();
        let head = fold(format!("{id}-fold"), cx.text(words), open, cx)
            .text_color(paint.on_surface_variant)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&key) {
                    this.open.insert(key.clone());
                }
                this.grew(at, cx);
            }));
        let name = if source.trim_start().starts_with('<') {
            "html"
        } else {
            "json"
        };
        column()
            .w_full()
            .child(
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .child(head.named("view-source")),
            )
            .children(open.then(|| code(&id, name, source, whole, cx)))
            .into_any_element()
    }

    /// What can be done with an answer: it is read aloud, taken along, and said to be good or bad.
    fn after(
        &self,
        at: usize,
        rating: &Entity<Rating>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let text = answer::plain(&self.rows[at].turn.run.answer);
        let copy = icon_button(("copy", at), "content_copy", cx.text("copilot.answer.copy"))
            .icon(glyph("content_copy").text_color(cx.paint().on_surface_variant))
            .small()
            .on_click(move |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                toast(cx.text("copilot.answer.copied"), window, cx);
            });
        let wrong = rating.read(cx).wrong();
        let active = rating.read(cx).is_active() || self.reads_now(at, cx);
        let thumbs = rating.update(cx, |rating, cx| rating.thumbs(cx));
        let thumbs = row().flex_wrap().gap(px(2.)).children(thumbs);
        let line = div()
            .flex_none()
            .w(px(1.))
            .h(px(16.))
            .ms(px(4.))
            .me(px(2.))
            .bg(cx.paint().outline_variant);
        let took = self.rows[at].turn.took().map(|seconds| {
            row()
                .relative()
                .flex_none()
                .ms_auto()
                .gap(px(5.))
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(cx.paint().on_surface_variant)
                .child(symbol("schedule").size(px(14.)).flex_none())
                .says(cx.text_with("copilot.steps.elapsed", &[("seconds", seconds.into())]))
                .named("took")
        });
        let actions = row()
            .gap(px(4.))
            .child(self.reads(at, cx))
            .child(copy.named("copy-answer"));
        let actions = match &wrong {
            // What was wrong takes a line of its own, with the two buttons over it.
            Some(_) => column()
                .gap(px(2.))
                .child(actions.children(took))
                .child(thumbs),
            None => actions
                .w_full()
                .flex_wrap()
                .child(line)
                .child(thumbs)
                .children(took),
        };
        column()
            .gap(px(8.))
            .when(!active, |after| {
                after
                    .opacity(0.78)
                    .group_hover("turn", |after| after.opacity(1.))
            })
            .child(actions)
            .children(wrong)
    }

    /// What kept the last question from being asked. The question itself is in the field again.
    pub fn trouble(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let error = self.problem.as_ref()?;
        let paint = cx.paint();
        let away = icon_button("trouble-away", "close", cx.text("copilot.visual.close"))
            .on_click(cx.listener(|this, _, _, cx| this.forget_problem(cx)));
        Some(
            row()
                .relative()
                .w_full()
                .when(!self.beside, |row| row.max_w(px(WIDTH)))
                .gap(px(8.))
                .ps(px(12.))
                .rounded(px(8.))
                .bg(paint.error_container)
                .text_color(paint.on_error_container)
                .child(symbol("error").size(px(18.)))
                .child(div().flex_1().min_w_0().py(px(8.)).child(cx.problem(error)))
                .child(away)
                .named("trouble")
                .into_any_element(),
        )
    }
}

fn progress(turn: &Turn, cx: &gpui::App) -> SharedString {
    let mut active = turn.active();
    if let Some((step, variant)) = active.next() {
        let count = 1 + active.count();
        if count == 1 && step.capability != crate::computer::ACTS[0] {
            let action =
                acted::step_words(&step.capability, &step.title, variant, turn.scoped(), cx);
            return cx.text_with(
                "copilot.activity.action",
                &[("action", action.to_string().into())],
            );
        }
        return cx.text_with("copilot.activity.working", &[("count", count.into())]);
    }
    if turn.streaming.is_some() {
        return cx.text("copilot.activity.replying");
    }
    cx.text("copilot.thinking")
}

fn activity(label: SharedString, cx: &gpui::App) -> AnyElement {
    row()
        .relative()
        .gap(px(8.))
        .text_color(cx.paint().on_surface_variant)
        .child(Spinner::new().small())
        .says(label)
        .named("thinking")
        .into_any_element()
}

/// A small word under an answer.
fn note(words: SharedString, cx: &gpui::App) -> gpui::Div {
    div()
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(cx.paint().on_surface_variant)
        .says(words)
}

/// That a run broke off, and why.
fn broken(why: SharedString, cx: &gpui::App) -> gpui::Stateful<gpui::Div> {
    let paint = cx.paint();
    let failed = cx.text("copilot.failed");
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    let end = failed.len();
    let words = Rich::new(format!("{failed} {why}")).with_highlights([(0..end, bold)]);
    column()
        .id("broken")
        .relative()
        .role(Role::Alert)
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(paint.error_container)
        .text_color(paint.on_error_container)
        .text_size(px(13.))
        .line_height(px(20.))
        .child(words)
}

/// The file a run works on.
fn works_on(name: &str, cx: &gpui::App) -> impl IntoElement + use<> {
    let paint = cx.paint();
    div()
        .id("works-on")
        .relative()
        .role(Role::Status)
        .self_to_start()
        .max_w_full()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(6.))
        .bg(paint.secondary_container)
        .text_color(paint.on_secondary_container)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .says(cx.text_with("copilot.workingOn", &[("name", name.into())]))
        .named("works-on")
}

/// The same local controls are offered beneath a mention. Never embed arbitrary output in another app.
pub fn control(
    source: &str,
    insert: program::Insert,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyView> {
    let parts = answer::pieces(source, true);
    let [part] = parts.as_slice() else {
        return None;
    };
    match part {
        Piece::Choices(options) => Some(cx.new(|_| ReplyChoices(options.clone(), insert)).into()),
        Piece::View(view @ Visual::Form { .. }) => {
            let shown = cx.new(|cx| Shown::new(view.clone(), vec![], window, cx));
            Some(
                cx.new(|cx| {
                    let heard =
                        cx.subscribe_in(&shown, window, move |_, _, value: &Insert, window, cx| {
                            insert(&value.0, window, cx);
                        });
                    ReplyForm {
                        shown,
                        _heard: heard,
                    }
                })
                .into(),
            )
        }
        _ => None,
    }
}

struct ReplyForm {
    shown: Entity<Shown>,
    _heard: Subscription,
}
impl Render for ReplyForm {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.shown.clone()
    }
}

struct ReplyChoices(Vec<String>, program::Insert);
impl Render for ReplyChoices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        choices(self.0.clone(), self.1.clone(), cx)
    }
}

/// Replies to choose from. Choosing puts one into the field: sending stays with the person.
fn choices(choices: Vec<String>, insert: program::Insert, cx: &App) -> AnyElement {
    let paint = cx.paint();
    let buttons = choices.into_iter().map(|choice| {
        let (label, name) = (choice.clone(), format!("reply {choice}"));
        let insert = insert.clone();
        // A reply can be a sentence, and is read whole.
        row()
            .id(SharedString::from(name.clone()))
            .relative()
            .role(Role::Button)
            .aria_label(label.clone())
            .tab_index(0)
            .min_h(px(36.))
            .max_w_full()
            .px(px(14.))
            .py(px(5.))
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().input)
            .bg(paint.surface)
            .font_weight(MEDIUM)
            .cursor_pointer()
            .hover(|choice| choice.bg(paint.surface_hover))
            .focus_visible(|choice| choice.border_color(paint.focus_ring))
            .child(div().min_w_0().says(label))
            .on_click(move |_, window, cx| insert(&choice, window, cx))
            .named(name)
    });
    let buttons: Vec<_> = buttons.collect();
    let lead = div()
        .px(px(4.))
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(MEDIUM)
        .text_color(paint.on_surface_variant)
        .says(cx.text("copilot.answer.choices"));
    column()
        .gap(px(6.))
        .child(lead)
        .child(row().flex_wrap().gap(px(8.)).children(buttons))
        .into_any_element()
}

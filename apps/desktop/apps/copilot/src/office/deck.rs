//! A presentation out of words, planned first, and one slide of it. The page's are `PresentationPlan.tsx` and
//! `SlideDraft.tsx`.

use super::{
    Desk, Work, act, acts, asks, asks_at_length, ids, line, lines, notices, one_of, preview, run,
    small, sources, tells, title, told, version,
};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Entity, IntoElement, ParentElement,
    SharedString, Styled, Window, div, px,
};
use gpui_component::{
    Disableable,
    button::Button,
    input::{InputState, TextareaState},
};
use ows_api::{
    drive::file_search::File,
    office::{
        PresentationGenerate, PresentationGenerateInput, PresentationOutline,
        PresentationOutlineInput, PresentationOutlineOutput, SlideDraft, SlideDraftInput,
        SlideDraftOutput, SlidePlace, SlidePlaceInput, SlideRead, SlideReadInput, SlideReadOutput,
        presentation_generate, presentation_outline, slide_place, slide_read,
    },
};
use ows_ui::{
    Calls, MEDIUM, Named, Off, Paints, Sides, Words,
    board::{press, press_first, press_said},
    fields::tick,
    parts::{Parts, area, column, glyph, icon_button, input, row},
};

/// The slides of a presentation, of which one is meant. The page takes the one that is selected in the editor. The
/// editor does not tell this client which that is, so the person says it.
#[derive(Default)]
pub struct Slides {
    /// Each by its id and what it is called.
    offered: Vec<(String, SharedString)>,
    chosen: String,
}
impl Slides {
    pub fn read<W: Work>(file: &str, of: fn(&mut W) -> &mut Slides, cx: &mut Context<Desk<W>>) {
        let id = file.to_owned();
        let input = SlideReadInput {
            id: id.clone(),
            ..Default::default()
        };
        cx.call::<SlideRead>(input, move |desk, answer, cx| {
            let slides = answer.ok().map(serde_json::from_value::<SlideReadOutput>);
            if let Some(Ok(read)) = slides.filter(|_| desk.sheet.of.as_ref() == Some(&id)) {
                let offered = read.slides.iter().map(|slide| {
                    let given = [
                        ("number", slide.number.into()),
                        ("title", said_on(slide).into()),
                    ];
                    let words = cx.text_with("copilot.slideNarration.slideHeading", &given);
                    (slide.id.clone(), words)
                });
                let offered: Vec<_> = offered.collect();
                desk.sheet.change(|work| of(work).offers(offered));
                cx.notify();
            }
        });
    }
    /// The one that was chosen stays so while it is there.
    fn offers(&mut self, offered: Vec<(String, SharedString)>) {
        if !offered.iter().any(|(id, _)| *id == self.chosen) {
            let first = offered.first();
            self.chosen = first.map(|(id, _)| id.clone()).unwrap_or_default();
        }
        self.offered = offered;
    }
    pub fn chosen(&self) -> Option<String> {
        super::some(self.chosen.clone())
    }
    pub fn draw<W: Work>(
        &self,
        busy: bool,
        of: fn(&mut W) -> &mut Slides,
        cx: &mut Context<Desk<W>>,
    ) -> Option<AnyElement> {
        if self.offered.is_empty() {
            return None;
        }
        let words = "copilot.office.slide";
        let set = move |work: &mut W, slide| of(work).chosen = slide;
        let slides = self.offered.clone();
        Some(one_of(
            "which-slide",
            words,
            &self.chosen,
            slides,
            busy,
            set,
            cx,
        ))
    }
}
/// What a slide is called: its title, or whatever it says first.
fn said_on(slide: &slide_read::Slide) -> String {
    let said = |one: &&slide_read::Element| {
        one.text
            .as_ref()
            .is_some_and(|text| !text.trim().is_empty())
    };
    let mut title = slide.elements.iter().filter(said);
    let named =
        |one: &&slide_read::Element| matches!(one.role.as_deref(), Some("title" | "centerTitle"));
    let title = title.clone().find(named).or(title.next());
    let words = title
        .and_then(|one| one.text.as_deref())
        .unwrap_or_default();
    words.lines().next().unwrap_or_default().trim().to_owned()
}

/// A slide of the plan, in fields of its own.
struct Step {
    title: Entity<InputState>,
    points: Entity<TextareaState>,
}
impl Step {
    fn new(title: &str, points: &str, window: &mut Window, cx: &mut App) -> Self {
        let (title, points) = (title.to_owned(), points.to_owned());
        Self {
            title: cx.new(|cx| InputState::new(window, cx).default_value(title)),
            points: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(2, 10)
                    .default_value(points)
            }),
        }
    }
    fn title(&self, cx: &App) -> String {
        super::said(&self.title, cx)
    }
    fn points(&self, cx: &App) -> Vec<String> {
        let points = self.points.read(cx).value();
        let points = points
            .lines()
            .map(str::trim)
            .filter(|point| !point.is_empty());
        points.map(str::to_owned).collect()
    }
}
struct Planned {
    title: Entity<InputState>,
    steps: Vec<Step>,
    notices: Option<Vec<String>>,
}
impl Planned {
    /// Whether it can be made: every slide has a title.
    fn is_whole(&self, cx: &App) -> bool {
        let titled = !self.steps.is_empty() && !super::said(&self.title, cx).is_empty();
        titled && self.steps.iter().all(|step| !step.title(cx).is_empty())
    }
}

/// A whole presentation, whose plan the person changes and approves.
pub struct Plan {
    about: Entity<TextareaState>,
    from: Vec<File>,
    plan: Option<Planned>,
    /// What the workspace added to what it made.
    noted: Vec<String>,
}
impl Work for Plan {
    const TITLE: &'static str = "copilot.deck.title";
    const MAKES: Option<&'static str> = Some("generated_slide");

    fn new(_: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        Self {
            about: lines("copilot.deck.aboutExample", window, cx),
            from: vec![],
            plan: None,
            noted: vec![],
        }
    }
    fn waits(does: &str) -> &'static str {
        match does {
            "ask" => "copilot.deck.planning",
            _ => "copilot.deck.making",
        }
    }
    fn sources(&mut self) -> Option<&mut Vec<File>> {
        Some(&mut self.from)
    }
    fn has_made(&self) -> bool {
        self.plan.is_some()
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let (label, words) = match self.plan {
            Some(_) => ("copilot.deck.changes", "copilot.deck.update"),
            None => ("copilot.deck.about", "copilot.deck.plan"),
        };
        let ask = press("ask-plan", words, cx);
        let ask = act(
            desk,
            "ask",
            ask,
            !told(&self.about, cx).is_empty(),
            ask_plan,
            cx,
        );
        let mut parts = vec![
            asks_at_length("about", label, &self.about, busy, cx),
            sources(&self.from, desk, cx),
        ];
        let Some(plan) = &self.plan else {
            let noted = notices(Some(&self.noted), cx);
            parts.extend(noted.into_iter().map(IntoElement::into_any_element));
            parts.push(acts([ask]));
            return parts;
        };
        parts.push(asks(
            "plan-title",
            "copilot.deck.planTitle",
            &plan.title,
            busy,
            cx,
        ));
        let noted = notices(plan.notices.as_ref(), cx);
        parts.extend(noted.into_iter().map(IntoElement::into_any_element));
        for (at, step) in plan.steps.iter().enumerate() {
            parts.push(draw_step(at, plan.steps.len(), step, busy, cx));
        }
        let add = press_said("add-step", cx.text("copilot.deck.addStep"))
            .icon(glyph("add"))
            .disabled(busy)
            .on_click(cx.listener(|desk: &mut Desk<Self>, _, window, cx| {
                let step = Step::new("", "", window, cx);
                desk.sheet.change(|work| {
                    if let Some(plan) = &mut work.plan {
                        plan.steps.push(step);
                    }
                });
                cx.notify();
            }));
        parts.push(row().child(add).into_any_element());
        let whole = plan.is_whole(cx);
        if !whole {
            parts.push(small(cx.text("copilot.deck.needsTitles"), cx).into_any_element());
        }
        let make = press_first("approve-plan", "copilot.deck.approve", cx);
        parts.push(acts([ask, act(desk, "make", make, whole, make_it, cx)]));
        parts
    }
}
fn draw_step(
    at: usize,
    count: usize,
    step: &Step,
    busy: bool,
    cx: &mut Context<Desk<Plan>>,
) -> AnyElement {
    let number = [("number", (at + 1).into())];
    let words = |id: &str| cx.text_with(id, &number);
    let name = words("copilot.deck.stepTitle");
    let called = input(&step.title, cx).aria_label(name).off(busy, cx);
    let called = div().relative().flex_1().min_w_0().child(called);
    let says = area(&step.points, cx)
        .aria_label(words("copilot.deck.stepPoints"))
        .off(busy, cx);
    let button = |name: &'static str, icon: &str, label: &str, off: bool| -> Button {
        icon_button((name, at), icon, words(label)).disabled(busy || off)
    };
    let up = button("step-up", "arrow_upward", "copilot.deck.moveUp", at == 0);
    let down = button(
        "step-down",
        "arrow_downward",
        "copilot.deck.moveDown",
        at + 1 == count,
    );
    let leave = button("step-off", "delete", "copilot.deck.deleteStep", count == 1);
    let up = up.on_click(changes(cx, at, |steps, at| steps.swap(at, at - 1)));
    let down = down.on_click(changes(cx, at, |steps, at| steps.swap(at, at + 1)));
    let leave = leave.on_click(changes(cx, at, |steps, at| drop(steps.remove(at))));
    let number = div()
        .flex_none()
        .font_weight(MEDIUM)
        .says(format!("{}.", at + 1));
    let head = row()
        .w_full()
        .gap(px(4.))
        .child(number)
        .child(called.named(format!("step {at}")))
        .child(up.named(format!("step-up {at}")))
        .child(down.named(format!("step-down {at}")))
        .child(leave.named(format!("step-off {at}")));
    column()
        .w_full()
        .p(px(12.))
        .gap(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(cx.paint().outline_variant)
        .child(head)
        .child(says)
        .into_any_element()
}
/// What a button of a slide of the plan does.
fn changes(
    cx: &Context<Desk<Plan>>,
    at: usize,
    change: fn(&mut Vec<Step>, usize),
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let desk = cx.entity().downgrade();
    move |_, _, cx| {
        let _ = desk.update(cx, |desk, cx| {
            desk.sheet.change(|work| {
                if let Some(plan) = &mut work.plan {
                    change(&mut plan.steps, at);
                }
            });
            cx.notify();
        });
    }
}
fn ask_plan(desk: &mut Desk<Plan>, window: &mut Window, cx: &mut Context<Desk<Plan>>) {
    let Some(work) = &desk.sheet.work else { return };
    let outline = work
        .plan
        .as_ref()
        .map(|plan| presentation_outline::Outline {
            title: super::said(&plan.title, cx),
            slides: (plan.steps.iter())
                .map(|step| presentation_outline::Slide {
                    title: step.title(cx),
                    points: Some(step.points(cx)),
                })
                .collect(),
        });
    let again = outline.is_some();
    let input = PresentationOutlineInput {
        instructions: told(&work.about, cx),
        sources: ids(&work.from),
        outline,
        ..Default::default()
    };
    let ask = move |api: &ows_client::Api, _: String| Ok(api.call::<PresentationOutline>(&input)?);
    run(
        desk,
        "ask",
        window,
        cx,
        ask,
        move |desk, made: PresentationOutlineOutput, window, cx| {
            let steps = made.slides.iter().map(|slide| {
                let points = slide.points.iter().flatten().map(String::as_str);
                let points: Vec<_> = points.collect();
                Step::new(&slide.title, &points.join("\n"), window, cx)
            });
            let steps = steps.collect();
            let title = line("copilot.deck.planTitle", &made.title, window, cx);
            desk.sheet.change(|work| {
                work.noted.clear();
                work.plan = Some(Planned {
                    title,
                    steps,
                    notices: made.notices,
                });
            });
            if again {
                tells(desk, "regenerated", cx);
            }
        },
    );
}
fn make_it(desk: &mut Desk<Plan>, window: &mut Window, cx: &mut Context<Desk<Plan>>) {
    let Some(work) = &desk.sheet.work else { return };
    let Some(plan) = &work.plan else { return };
    let steps = plan.steps.iter().map(|step| presentation_generate::Slide {
        title: step.title(cx),
        points: Some(step.points(cx)),
    });
    let input = PresentationGenerateInput {
        outline: presentation_generate::Outline {
            title: super::said(&plan.title, cx),
            slides: steps.collect(),
        },
        instructions: super::some(told(&work.about, cx)),
        sources: ids(&work.from),
        ..Default::default()
    };
    let make = move |api: &ows_client::Api, id: String| {
        // The plan is approved for the presentation as it is at this press.
        let now = version(api, &id)?;
        Ok(
            api.call::<PresentationGenerate>(&PresentationGenerateInput {
                id: Some(id),
                expected_revision: Some(now),
                ..input
            })?,
        )
    };
    run(desk, "make", window, cx, make, |desk, made, _, cx| {
        desk.sheet.change(|work| {
            let planned = work.plan.take().and_then(|plan| plan.notices);
            work.noted = [planned, made.notices]
                .into_iter()
                .flatten()
                .flatten()
                .collect();
        });
        tells(desk, "inserted", cx);
        let count = [("count", made.slides.len().into())];
        desk.sheet.says(cx.text_with("copilot.deck.made", &count));
    });
}

/// One slide, new or in place of one that is there.
pub struct Slide {
    about: Entity<TextareaState>,
    from: Vec<File>,
    /// Whether the slide that is meant is to be changed, and not only followed by the new one.
    changes: bool,
    slides: Slides,
    /// With the version and the slide it was made for.
    made: Option<(SlideDraftOutput, i64, Option<String>)>,
}
impl Work for Slide {
    const TITLE: &'static str = "copilot.slideDraft.title";

    fn new(file: &str, window: &mut Window, cx: &mut Context<Desk<Self>>) -> Self {
        Slides::read(file, |work: &mut Self| &mut work.slides, cx);
        Self {
            about: lines("copilot.slideDraft.example", window, cx),
            from: vec![],
            changes: false,
            slides: Slides::default(),
            made: None,
        }
    }
    fn waits(does: &str) -> &'static str {
        match does {
            "ask" => "copilot.slideDraft.drafting",
            _ => "copilot.slideDraft.placing",
        }
    }
    fn sources(&mut self) -> Option<&mut Vec<File>> {
        Some(&mut self.from)
    }
    fn draw(&self, desk: &Desk<Self>, _: &mut Window, cx: &mut Context<Desk<Self>>) -> Parts {
        let busy = desk.busy;
        let on = cx.entity().downgrade();
        let words = cx.text("copilot.slideDraft.changeSelected");
        let changes = tick(
            "changes",
            words,
            self.changes,
            busy,
            move |changes, _, cx| {
                let _ = on.update(cx, |desk, cx| {
                    desk.sheet.change(|work| work.changes = changes);
                    cx.notify();
                });
            },
        );
        let slide = self
            .slides
            .draw(busy, |work: &mut Self| &mut work.slides, cx);
        let changes = slide.is_some().then(|| changes.into_any_element());
        let made = self.made.as_ref().map(|(made, ..)| {
            let says = made
                .slide
                .body
                .lines()
                .filter(|line| !line.trim().is_empty());
            let says = says.map(|line| {
                let line = div().flex_1().min_w_0().says(SharedString::from(line));
                row().items_start().gap(px(8.)).child("•").child(line)
            });
            let told = (!made.slide.notes.is_empty()).then(|| {
                let label = cx.text("copilot.slideDraft.notes");
                small(format!("{label} {}", made.slide.notes), cx)
            });
            preview("made", "copilot.slideDraft.preview", cx)
                .child(title(&made.slide.title))
                .child(column().gap(px(4.)).children(says))
                .children(told)
                .children(notices(made.notices.as_ref(), cx))
                .named("made")
                .into_any_element()
        });
        let words = match made {
            Some(_) => "copilot.slideDraft.again",
            None => "copilot.slideDraft.create",
        };
        let ask = press("ask-slide", words, cx);
        let ask = act(
            desk,
            "ask",
            ask,
            !told(&self.about, cx).is_empty(),
            ask_slide,
            cx,
        );
        let mut buttons = vec![ask];
        if let Some((.., of)) = &self.made {
            if of.is_some() {
                let put = press_first("replace", "copilot.slideDraft.replace", cx);
                buttons.push(act(
                    desk,
                    "replace",
                    put,
                    true,
                    |desk, window, cx| put_slide(desk, "replace", window, cx),
                    cx,
                ));
            }
            let put = match of {
                Some(_) => press("insert", "copilot.slideDraft.insert", cx),
                None => press_first("insert", "copilot.slideDraft.insert", cx),
            };
            buttons.push(act(
                desk,
                "insert",
                put,
                true,
                |desk, window, cx| put_slide(desk, "insert", window, cx),
                cx,
            ));
        }
        [asks_at_length(
            "about",
            "copilot.slideDraft.about",
            &self.about,
            busy,
            cx,
        )]
        .into_iter()
        .chain(slide)
        .chain(changes)
        .chain([sources(&self.from, desk, cx)])
        .chain(made)
        .chain([acts(buttons)])
        .collect()
    }
}
fn ask_slide(desk: &mut Desk<Slide>, window: &mut Window, cx: &mut Context<Desk<Slide>>) {
    let Some(work) = &desk.sheet.work else { return };
    let meant = work.slides.chosen();
    let input = SlideDraftInput {
        instructions: told(&work.about, cx),
        slide_id: meant.clone().filter(|_| work.changes),
        sources: ids(&work.from),
        ..Default::default()
    };
    let ask = move |api: &ows_client::Api, id: String| {
        let now = version(api, &id)?;
        let input = SlideDraftInput {
            id,
            expected_revision: Some(now),
            ..input
        };
        Ok((api.call::<SlideDraft>(&input)?, now, meant))
    };
    run(desk, "ask", window, cx, ask, |desk, made, _, _| {
        desk.sheet.change(|work| work.made = Some(made));
    });
}
fn put_slide(
    desk: &mut Desk<Slide>,
    mode: &'static str,
    window: &mut Window,
    cx: &mut Context<Desk<Slide>>,
) {
    let made = desk.sheet.work.as_ref().and_then(|work| work.made.clone());
    let Some((made, at, meant)) = made else {
        return;
    };
    let slide = slide_place::Slide {
        layout: Some(made.slide.layout),
        title: Some(made.slide.title),
        body: Some(made.slide.body),
        notes: Some(made.slide.notes),
    };
    let put = move |api: &ows_client::Api, id: String| {
        Ok(api.call::<SlidePlace>(&SlidePlaceInput {
            id,
            slide,
            mode: mode.into(),
            slide_id: meant,
            expected_revision: at,
        })?)
    };
    run(desk, mode, window, cx, put, move |desk, _, _, cx| {
        desk.sheet.change(|work| work.made = None);
        desk.sheet.says(cx.text(match mode {
            "replace" => "copilot.slideDraft.replaced",
            _ => "copilot.slideDraft.inserted",
        }));
        // The presentation has another slide now, or one that says something else.
        if let Some(of) = desk.sheet.of.clone() {
            Slides::read(&of, |work: &mut Slide| &mut work.slides, cx);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_is_called_by_its_title_or_by_what_it_says_first() {
        let says = |role: Option<&str>, text: Option<&str>| slide_read::Element {
            role: role.map(str::to_owned),
            text: text.map(str::to_owned),
            ..Default::default()
        };
        let slide = |elements| slide_read::Slide {
            elements,
            ..Default::default()
        };
        let named = slide(vec![
            says(None, Some("Line 4")),
            says(Some("title"), Some("Costs\nof the year")),
        ]);
        assert_eq!(said_on(&named), "Costs");
        let bare = slide(vec![
            says(None, None),
            says(None, Some(" ")),
            says(None, Some("Line 4")),
        ]);
        assert_eq!(said_on(&bare), "Line 4");
        assert_eq!(said_on(&slide(vec![])), "");
    }

    #[test]
    fn the_first_slide_is_meant_until_another_is_chosen() {
        let offers = |ids: &[&str]| -> Vec<_> {
            ids.iter()
                .map(|id| (id.to_string(), SharedString::default()))
                .collect()
        };
        let mut slides = Slides::default();
        assert_eq!(slides.chosen(), None);
        slides.offers(offers(&["a", "b"]));
        assert_eq!(slides.chosen().as_deref(), Some("a"));
        slides.chosen = "b".into();
        slides.offers(offers(&["c", "a", "b"]));
        assert_eq!(slides.chosen().as_deref(), Some("b"));
        slides.offers(offers(&["c"]));
        assert_eq!(slides.chosen().as_deref(), Some("c"));
    }
}

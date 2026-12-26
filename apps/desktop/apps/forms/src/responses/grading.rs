//! Points and words for the answers of a quiz, given by hand.

use super::{
    Responses, View,
    look::{accented, beside, card},
    value::{self, plain},
};
use crate::model::{self, Question};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Styled,
    Subscription, Window, div, px,
};
use gpui_component::{
    Disableable,
    input::{InputEvent, InputState},
};
use ows_ui::{
    Calls, Named, Off, Paints, Words,
    parts::{button, column, glyph, input, toast, toast_problem},
};
use serde_json::{Map, json};
use std::collections::HashMap;

/// What was typed for the answers of one person. It stays while others are looked at.
pub struct Grading {
    /// The version of the answers it began with.
    version: f64,
    /// Something was typed: then nothing that comes in replaces it.
    touched: bool,
    fields: HashMap<String, [Entity<InputState>; 2]>,
    _heard: Vec<Subscription>,
}

/// Whether a text is the beginning of a number of points.
fn counts(text: &str) -> bool {
    let figures = text.chars().all(|one| one.is_ascii_digit() || one == '.');
    figures && text.matches('.').count() <= 1 && text.len() <= 9
}

impl Responses {
    /// Whether the person gives grades here.
    pub(super) fn grades(&self, cx: &App) -> bool {
        let held = self.held.read(cx);
        held.can_edit && held.form.quiz_config.enabled
    }
    /// Has the fields ready for whoever is looked at.
    pub(super) fn prepare_grading(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view != View::Individual || !self.grades(cx) {
            return;
        }
        let Some(response) = self.current() else {
            return;
        };
        let form = self.form(cx);
        let asked = form.questions.iter();
        let asked: Vec<_> = asked.filter(|one| value::graded(form, one)).collect();
        if let Some(kept) = self.gradings.get(&response.id) {
            let whole = asked.iter().all(|one| kept.fields.contains_key(&one.id));
            if whole && (kept.touched || kept.version == response.version) {
                return;
            }
        }
        let (id, version) = (response.id.clone(), response.version);
        let begin = asked.iter().map(|one| {
            let (points, words) = value::grade_of(response, &one.id);
            (one.id.clone(), points, words)
        });
        let begin: Vec<_> = begin.collect();
        let mut heard = vec![];
        let mut fields = HashMap::new();
        for (question, points, words) in begin {
            let points = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(plain(points))
                    .validate(|text, _| counts(text))
            });
            let words = cx.new(|cx| InputState::new(window, cx).default_value(words));
            for field in [&points, &words] {
                let id = id.clone();
                heard.push(cx.subscribe(field, move |this, _, event, _| {
                    if matches!(event, InputEvent::Change)
                        && let Some(grading) = this.gradings.get_mut(&id)
                    {
                        grading.touched = true;
                    }
                }));
            }
            fields.insert(question, [points, words]);
        }
        let grading = Grading {
            version,
            touched: false,
            fields,
            _heard: heard,
        };
        self.gradings.insert(id, grading);
        self.list.remeasure();
    }

    /// The points and the words of one answer, under it.
    pub(super) fn draw_grade(&self, question: &Question, cx: &App) -> Option<Div> {
        let grading = self.gradings.get(&self.current()?.id)?;
        let [points, words] = grading.fields.get(&question.id)?;
        let most = value::points(question);
        let named = |id: &str, field: AnyElement| {
            let name = div()
                .text_size(px(12.))
                .line_height(px(18.))
                .font_weight(ows_ui::MEDIUM)
                .text_color(cx.paint().on_surface_variant)
                .child(cx.text(id));
            column().min_w_0().gap(px(4.)).child(name).child(field)
        };
        let label = cx.text("forms.quiz.pointsAwarded");
        // The server takes no points for a question that is worth none.
        let count = input(points, cx)
            .aria_label(label)
            .off(most <= 0., cx)
            .into_any_element();
        let said = input(words, cx)
            .aria_label(cx.text("forms.quiz.feedbackLabel"))
            .into_any_element();
        let line = beside()
            .w_full()
            .items_start()
            .pt(px(12.))
            .border_t_1()
            .border_color(cx.paint().divider_soft);
        let points = named("forms.quiz.pointsAwarded", count)
            .relative()
            .w(px(140.))
            .named(format!("points {}", question.title));
        let words = named("forms.quiz.feedbackLabel", said)
            .relative()
            .flex_1()
            .min_w(px(160.))
            .named(format!("feedback {}", question.title));
        Some(line.relative().child(points).child(words))
    }

    pub(super) fn draw_save(&self, cx: &mut Context<Self>) -> AnyElement {
        let save = button("save-grades")
            .label(cx.text("forms.quiz.saveGrades"))
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.save_grades(false, window, cx)));
        let release = button("release-grades")
            .icon(glyph("check"))
            .label(cx.text("forms.quiz.gradeAndRelease"));
        let release = accented(release, self.accent(cx), cx)
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.save_grades(true, window, cx)));
        card(self.small(), cx)
            .child(
                beside()
                    .relative()
                    .justify_end()
                    .child(save.named("save-grades"))
                    .child(release.named("release-grades")),
            )
            .into_any_element()
    }
    fn save_grades(&mut self, release: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(response) = self.current() else {
            return;
        };
        let id = response.id.clone();
        let Some(grading) = self.gradings.get(&id) else {
            return;
        };
        let grades = grading.fields.iter().map(|(question, [points, words])| {
            let (points, words) = (points.read(cx).value(), words.read(cx).value());
            (question.clone(), value::grade(&points, &words))
        });
        let grades: Map<_, _> = grades.collect();
        let input = json!({ "responseId": id, "grades": grades, "releaseNow": release });
        self.busy = true;
        cx.notify();
        cx.call_in::<model::Grade>(window, input, move |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(graded) => {
                    // The next reading begins from what the server keeps.
                    this.gradings.remove(&id);
                    let kept = this.responses.ready_mut().into_iter().flatten();
                    if let Some(kept) = kept.into_iter().find(|one| one.id == id) {
                        *kept = graded;
                    }
                    let said = match release {
                        true => "forms.quiz.releasedNotice",
                        false => "forms.quiz.gradedNotice",
                    };
                    toast(cx.text(said), window, cx);
                    this.read(cx);
                    this.changed(cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::counts;

    #[test]
    fn points_are_numbers() {
        for good in ["", "4", "2.5", "10."] {
            assert!(counts(good), "{good}");
        }
        for bad in ["-1", "1.2.3", "two", "1e3"] {
            assert!(!counts(bad), "{bad}");
        }
    }
}

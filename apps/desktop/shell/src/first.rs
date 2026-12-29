//! What a person is asked once in each organization: how the others see them, and how their agent works. The page's is
//! `onboarding/PersonalOnboarding.tsx` of `platform/client-core`, whose words `build.rs` takes. What the client asks
//! about this computer is another page, `setup.rs`, and neither asks what the other did.

use crate::settings::{Profile, steps_shown};
use gpui::{
    AnyElement, Context, Div, Entity, EventEmitter, Render, Role, SharedString, Window, div,
    prelude::*, px,
};
use gpui_component::{Disableable, button::ButtonVariants, input::InputState};
use ows_api::identity::{
    OnboardingDefer, OnboardingDeferInput, OnboardingFinish, OnboardingFinishInput, OnboardingGet,
    OnboardingGetInput, OnboardingStepComplete, OnboardingStepCompleteInput,
};
use ows_client::CallError;
use ows_ui::{
    Calls, Named, Paints, Route, Sides, Words, Workspace, brand,
    brand::Which,
    open,
    parts::{
        Pressed, Worded, bare, button, card, column, heading, input, main_head, quiet, row,
        small_button, symbol, toast_problem,
    },
    pieces,
};
use serde::Deserialize;
use serde_json::{Value, json};

/// The longest title, as the page has it.
const TITLE: usize = 200;

/// What the organization says to whoever joins it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Welcome {
    line: Option<String>,
    skills: Vec<Offered>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Offered {
    name: String,
    description: String,
}

/// The person is done, or goes on with it later.
pub struct Left;

pub struct First {
    is_guest: bool,
    models: bool,
    /// The steps of this person that are shown, and the one that is open.
    steps: &'static [&'static str],
    at: &'static str,
    /// Whether they chose the step themselves: an answer that comes later leaves it open then.
    chosen: bool,
    done: Vec<String>,
    profile: Entity<Profile>,
    /// What they do in the organization, where they may say so themselves.
    title: Option<Entity<InputState>>,
    welcome: Welcome,
    busy: bool,
}
impl EventEmitter<Left> for First {}

/// Whether the person may say themselves what their work is called: `canEditTitle` of the page.
fn may_title(administers: bool, directory: &Value) -> bool {
    let fields = directory["editableFields"].as_array();
    administers || fields.is_some_and(|fields| fields.iter().any(|field| field == "title"))
}

/// The step that comes after this one, of those that are shown.
fn after(steps: &[&'static str], at: &str) -> Option<&'static str> {
    let place = steps.iter().position(|step| *step == at)?;
    steps.get(place + 1).copied()
}

impl First {
    pub fn new(models: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let me = &Workspace::of(cx).me;
        let role = me.workspace.as_ref().map(|here| here.role.as_str());
        let (is_guest, administers) = (role == Some("guest"), me.administers());
        let models = models && Workspace::of(cx).has("copilot");
        let steps = steps_shown(is_guest, models);
        let mut this = Self {
            is_guest,
            models,
            steps,
            at: steps[0],
            chosen: false,
            done: vec![],
            profile: cx.new(|cx| Profile::within(window, cx)),
            title: None,
            welcome: Welcome::default(),
            busy: false,
        };
        cx.work(
            |api| api.call_value("organization.welcome.get", &json!({})),
            |this, answer, cx| {
                let welcome = answer.ok().map(Welcome::deserialize);
                this.welcome = welcome.and_then(Result::ok).unwrap_or_default();
                cx.notify();
            },
        );
        if !is_guest {
            cx.work_in(
                window,
                |api| api.call_value("organization.directory.settings.get", &json!({})),
                move |this, answer, window, cx| {
                    if may_title(administers, &answer.unwrap_or_default()) {
                        let title = cx.new(|cx| {
                            InputState::new(window, cx)
                                .placeholder(cx.text("shell.first.jobTitlePlaceholder"))
                                .validate(|text, _| text.chars().count() <= TITLE)
                        });
                        this.title = Some(title);
                        cx.notify();
                    }
                },
            );
        }
        this.read(cx);
        this
    }

    /// Opens a step, as `?step=agent` names it, or what is left to do.
    pub fn go(&mut self, route: Option<&Route>, cx: &mut Context<Self>) {
        let named = route.and_then(|route| route.get("step"));
        let named = named.and_then(|name| self.steps.iter().find(|step| **step == name));
        self.chosen = named.is_some();
        if let Some(step) = named {
            self.at = step;
        }
        self.read(cx);
        cx.notify();
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        cx.call::<OnboardingGet>(OnboardingGetInput {}, |this, answer, cx| {
            let Ok(answer) = answer else { return };
            this.done = answer.completed_steps;
            let mut left = this.steps.iter();
            let left = left.find(|step| !this.done.iter().any(|done| done == **step));
            if let Some(step) = left.filter(|_| !this.chosen) {
                this.at = step;
            }
            cx.notify();
        });
    }

    fn pick(&mut self, step: &'static str, cx: &mut Context<Self>) {
        (self.at, self.chosen) = (step, true);
        cx.notify();
    }

    /// Notes that the step that is open is done, and goes on to the next, or out where there is none.
    fn complete(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        let (step, next) = (self.at, after(self.steps, self.at));
        cx.work(
            move |api| {
                let input = OnboardingStepCompleteInput { step: step.into() };
                let done = api.call::<OnboardingStepComplete>(&input)?.completed_steps;
                // The last one ends it, also where others were left out.
                if next.is_none() {
                    api.call::<OnboardingFinish>(&OnboardingFinishInput {})?;
                }
                Ok(done)
            },
            move |this, answer: Result<_, CallError>, cx| {
                this.busy = false;
                // That it could not be noted keeps nobody here, as on the page.
                if let Ok(done) = answer {
                    this.done = done;
                }
                match next {
                    Some(step) => this.pick(step, cx),
                    None => cx.emit(Left),
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// Keeps what the person wrote about themselves first.
    fn complete_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let title = self.title.as_ref().map(|title| title.read(cx).value());
        let title = title.map(|title| title.trim().to_owned());
        let title = title.filter(|title| !title.is_empty());
        let profile = self.profile.clone();
        profile.update(cx, |profile, cx| {
            profile.keep(window, cx, move |window, cx| {
                let _ = this.update(cx, |this, cx| {
                    let Some(title) = title else {
                        return this.complete(cx);
                    };
                    this.busy = true;
                    cx.work_in(
                        window,
                        move |api| {
                            let input = json!({ "title": title });
                            api.call_value("organization.directory.profile.update", &input)
                        },
                        |this, answer, window, cx| {
                            this.busy = false;
                            match answer {
                                Ok(_) => this.complete(cx),
                                Err(error) => toast_problem(&error, window, cx),
                            }
                            cx.notify();
                        },
                    );
                });
            });
        });
    }

    fn later(&mut self, cx: &mut Context<Self>) {
        cx.call::<OnboardingDefer>(OnboardingDeferInput {}, |_, _, _| {});
        cx.emit(Left);
    }

    /// The steps, each with whether it is done. One can go to any of them.
    fn draw_steps(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let steps = self.steps.iter().enumerate().map(|(at, step)| {
            let step = *step;
            let is_done = self.done.iter().any(|done| done == step);
            let name = cx.text(&format!("shell.first.step.{step}"));
            let state = cx.text(if is_done {
                "shell.first.isDone"
            } else {
                "shell.first.isOpen"
            });
            let is_open = self.at == step;
            let mark = row()
                .justify_center()
                .flex_none()
                .size(px(20.))
                .rounded_full()
                .text_size(px(11.))
                .font_weight(ows_ui::MEDIUM)
                .map(|mark| match is_done || is_open {
                    true => mark.bg(paint.primary).text_color(paint.on_primary),
                    false => mark.bg(paint.surface_container_highest),
                })
                .map(|mark| match is_done {
                    true => mark.child(symbol("check").size(px(14.))),
                    false => mark.child((at + 1).to_string()),
                });
            row()
                .id(step)
                .role(Role::Tab)
                .aria_selected(is_open)
                .aria_label(SharedString::from(format!("{name}, {state}")))
                .relative()
                .h(px(36.))
                .px(px(12.))
                .gap(px(8.))
                .rounded(px(8.))
                .cursor_pointer()
                .pressed(paint.focus_ring)
                .map(|tab| match is_open {
                    true => tab
                        .bg(paint.primary_container)
                        .text_color(paint.on_primary_container)
                        .font_weight(ows_ui::MEDIUM),
                    false => tab.hover(|tab| tab.bg(paint.state_hover)),
                })
                .child(mark)
                .says(name)
                .named(format!("first-step {step}"))
                .on_click(cx.listener(move |this, _, _, cx| this.pick(step, cx)))
        });
        let steps: Vec<_> = steps.collect();
        row().flex_wrap().gap(px(6.)).children(
            (self.steps.len() > 1)
                .then_some(steps)
                .into_iter()
                .flatten(),
        )
    }

    /// The skills that the organization has for whoever joins it.
    fn draw_offered(&self, organization: &SharedString, cx: &Context<Self>) -> Option<Div> {
        let skills = &self.welcome.skills;
        if skills.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let given = [("organization", organization.as_str().into())];
        let lines = skills.iter().map(|skill| {
            row()
                .items_start()
                .gap(px(10.))
                .child(
                    symbol("auto_awesome")
                        .size(px(18.))
                        .text_color(paint.on_surface_variant),
                )
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(ows_ui::MEDIUM).says(skill.name.clone()))
                        .child(quiet(skill.description.clone(), cx)),
                )
        });
        let shown = card(cx)
            .p(px(16.))
            .gap(px(12.))
            .child(
                column()
                    .gap(px(2.))
                    .child(
                        div()
                            .font_weight(ows_ui::MEDIUM)
                            .says(cx.text("shell.first.organizationSkills")),
                    )
                    .child(quiet(
                        cx.text_with("shell.first.organizationSkillsHint", &given),
                        cx,
                    )),
            )
            .children(lines);
        Some(shown)
    }

    /// Something that has a page of its own here: the button opens it, and going back leads here again.
    fn leads(
        id: &'static str,
        name: &str,
        lead: Option<&str>,
        to: fn() -> Route,
        cx: &Context<Self>,
    ) -> AnyElement {
        let name = cx.text(name);
        let opens = small_button(id)
            .worded(cx.text("shell.help.open"))
            .accessibility_label(format!("{}: {name}", cx.text("shell.help.open")))
            .on_click(move |_, window, cx| open(to(), window, cx));
        let opens = div()
            .relative()
            .child(opens)
            .named(format!("first-open {id}"));
        pieces::choice(name, lead.map(|lead| cx.text(lead)), opens, cx).into_any_element()
    }

    fn draw_profile(&self, organization: &SharedString, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let given = [("organization", organization.as_str().into())];
        let line = self.welcome.line.clone().filter(|line| !line.is_empty());
        let line = line.map(|line| {
            div()
                .relative()
                .px(px(14.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container)
                .says(line)
                .named("first-welcome")
        });
        let guest = self.is_guest.then(|| {
            div()
                .px(px(14.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(paint.surface_container)
                .says(cx.text_with("shell.first.guestHint", &given))
        });
        let email = Workspace::of(cx).me.user.email.clone();
        let email = email.map(|email| {
            row()
                .gap(px(12.))
                .child(quiet(cx.text("shell.first.emailLabel"), cx))
                .child(div().min_w_0().truncate().says(email))
        });
        let title = self.title.as_ref().map(|title| {
            let label = cx.text("shell.first.jobTitle");
            let field = input(title, cx)
                .disabled(self.busy)
                .aria_label(label.clone());
            column()
                .gap(px(6.))
                .child(div().font_weight(ows_ui::MEDIUM).says(label))
                .child(div().relative().child(field).named("first-title"))
        });
        let more = (email.is_some() || title.is_some()).then(|| {
            card(cx)
                .p(px(16.))
                .gap(px(14.))
                .children(title)
                .children(email)
        });
        column()
            .gap(px(16.))
            .children(line)
            .children(guest)
            .child(self.profile.clone())
            .children(more)
    }

    /// The title and the lead of a step, what it holds, and the words of its button.
    fn draw_step(
        &self,
        organization: &SharedString,
        cx: &mut Context<Self>,
    ) -> (SharedString, SharedString, Div, SharedString) {
        let given = [("organization", organization.as_str().into())];
        let more = |cx: &Context<Self>| cx.text("shell.first.continue");
        match self.at {
            "profile" => (
                cx.text("shell.first.profileTitle"),
                cx.text_with("shell.first.profileLead", &given),
                self.draw_profile(organization, cx),
                match self.is_guest {
                    true => cx.text("shell.first.saveAndEnter"),
                    false => more(cx),
                },
            ),
            "agent" => {
                let own = Self::leads(
                    "agent",
                    "shell.first.agent",
                    // Its lead is that of the page already.
                    None,
                    || Route::of(["agent", "profile"]),
                    cx,
                );
                (
                    cx.text("shell.first.agentTitle"),
                    cx.text("shell.first.agentLead"),
                    pieces::group(None, vec![own], cx),
                    more(cx),
                )
            }
            _ => {
                let offered = self.draw_offered(organization, cx);
                let ways = self.models.then(|| {
                    let work = Self::leads(
                        "background",
                        "shell.first.ownWork",
                        Some("shell.first.ownWorkLead"),
                        || Route::of(["agent", "background"]),
                        cx,
                    );
                    let skills = Self::leads(
                        "skills",
                        "shell.first.skills",
                        Some("shell.first.skillsHint"),
                        || Route::of(["agent", "skills"]),
                        cx,
                    );
                    pieces::group(None, vec![work, skills], cx)
                });
                let (title, lead) = match self.models {
                    true => (
                        cx.text("shell.first.skillsTitle"),
                        cx.text("shell.first.skillsLead"),
                    ),
                    false => (
                        cx.text("shell.first.readyTitle"),
                        cx.text_with("shell.first.readyLead", &given),
                    ),
                };
                let body = column().gap(px(16.)).children(ways).children(offered);
                (title, lead, body, cx.text("shell.first.enter"))
            }
        }
    }
}

impl Render for First {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let organization = brand::name(cx).unwrap_or_default();
        let (title, lead, body, go_on) = self.draw_step(&organization, cx);
        let busy = self.busy || self.profile.read(cx).is_busy();
        let last = after(self.steps, self.at).is_none();
        // The last step has nothing that could be left for later.
        let later = (!last || self.is_guest).then(|| {
            let label = match self.at {
                "profile" => "shell.first.skipForNow",
                _ => "shell.first.later",
            };
            bare(button("later"), cx)
                .label(cx.text(label))
                .disabled(busy)
                .on_click(
                    cx.listener(|this, _, _, cx| match after(this.steps, this.at) {
                        Some(next) if this.at != "profile" => this.pick(next, cx),
                        _ => this.later(cx),
                    }),
                )
                .named("first-later")
        });
        let go_on = button("go-on")
            .primary()
            .label(go_on)
            .loading(busy)
            .on_click(cx.listener(|this, _, window, cx| {
                if this.busy {
                } else if this.at == "profile" {
                    this.complete_profile(window, cx);
                } else {
                    this.complete(cx);
                }
            }))
            .named("first-go-on");
        let done = self.steps.iter();
        let done = done.filter(|step| self.done.iter().any(|done| done == **step));
        let count = [
            ("done", done.count().into()),
            ("total", self.steps.len().into()),
        ];
        let count = cx.text_with("shell.help.progress", &count);
        let mark = brand::mark(Which::Mark, 20., window, cx);
        let whose = row()
            .gap(px(8.))
            .text_size(px(13.))
            .text_color(paint.on_surface_variant)
            .child(mark.unwrap_or_else(|| {
                let own = symbol("corporate_fare").size(px(16.));
                own.into_any_element()
            }))
            .child(organization)
            .when(self.is_guest, |whose| {
                whose
                    .child("\u{b7}")
                    .says(cx.text("shell.first.guestBadge"))
            });
        let page = pieces::middle(640.)
            .gap(px(20.))
            .child(whose)
            .child(self.draw_steps(cx))
            .child(pieces::page_title(title, Some(lead), cx))
            .child(body)
            .child(
                row()
                    .justify_to_end()
                    .gap(px(8.))
                    .children(later)
                    .child(go_on),
            );
        column()
            .size_full()
            .bg(paint.content)
            .child(
                main_head(cx)
                    .bg(paint.surface)
                    .justify_between()
                    .child(heading(cx.text("shell.first.title")))
                    .children((self.steps.len() > 1).then(|| quiet(count, cx))),
            )
            .child(
                div()
                    .id("first")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(page),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_leads_to_the_next_that_is_shown() {
        let of = |is_guest, models| steps_shown(is_guest, models);
        assert_eq!(after(of(false, true), "profile"), Some("agent"));
        assert_eq!(after(of(false, false), "profile"), Some("skills"));
        assert_eq!(after(of(true, true), "profile"), None);
        assert_eq!(after(of(false, true), "skills"), None);
    }

    #[test]
    fn a_title_is_said_by_whoever_may() {
        let fields = |fields: &[&str]| json!({ "editableFields": fields });
        assert!(may_title(true, &Value::Null));
        assert!(may_title(false, &fields(&["phone", "title"])));
        assert!(!may_title(false, &fields(&["phone"])) && !may_title(false, &Value::Null));
    }
}

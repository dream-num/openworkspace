//! What a question is about and what its answer may use: something the person had open, sources, projects. Each stands
//! over the field with a way to leave it out.

use crate::{
    composer::Composer,
    on_screen::{self, OnScreen},
    sources::{self, Source},
};
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement, Role, SharedString, Styled,
    Window, div, prelude::*, px,
};
use gpui_component::button::ButtonVariants;
use ows_api::copilot::skill_get::Skill;
use ows_ui::{
    Answer, Calls, MEDIUM, Named, Paints, Route, Sides, Words, Workspace,
    beside::Now,
    parts::{quiet, row, sized, tiny_button, tiny_icon_button, toast_note, toast_problem},
    pieces::app_mark,
};

/// The icon of what a question can be limited to, or can name. An app of the workspace and a kind of file have their
/// own marks, in their colors.
pub fn sign(icon: &str, size: f32, cx: &App) -> AnyElement {
    match (icon.strip_prefix("app-"), icon.strip_prefix("kind-")) {
        (Some(app), _) => app_mark(app, size, cx),
        (_, Some(kind)) => ows_ui::kind::mark(kind, size, cx),
        _ => sized(icon, size).flex_none().into_any_element(),
    }
}

/// Something a question is limited to, or can be: one line, however long its name is.
fn limit(icon: &str, name: SharedString, cx: &App) -> gpui::Div {
    row()
        .relative()
        .h(px(32.))
        .max_w_full()
        .gap(px(6.))
        .ps(px(12.))
        .pe(px(4.))
        .rounded_full()
        .font_weight(MEDIUM)
        .child(sign(icon, 18., cx))
        .child(
            div()
                .min_w_0()
                .max_w(px(320.))
                .truncate()
                .child(ows_ui::cut::cut(name)),
        )
}

impl Composer {
    /// Takes what an address brings from another app: words to begin with, and the projects they are about.
    pub fn begin(
        &mut self,
        projects: Vec<String>,
        words: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if projects.is_empty() {
            // What the person has written already stays, and is not written twice.
            if !self.text(cx).contains(&words) {
                self.add(&words, window, cx);
            }
            return;
        }
        // A question about a project is asked of it alone: what was chosen for another is left out.
        self.files.clear();
        self.sources.clear();
        let session = self.session.clone();
        cx.work_in(
            window,
            move |api| {
                let found = projects.iter().take(sources::MOST);
                found.map(|id| sources::project(&api, id)).collect()
            },
            move |this, answer: Answer<Vec<Source>>, window, cx| {
                // The person has gone on to another conversation.
                if this.session != session {
                    return;
                }
                match answer {
                    Ok(projects) => this.ask_about(projects, &words, window, cx),
                    // The words are worth asking without the project, which the person can choose with `@`.
                    Err(error) => {
                        this.add(&words, window, cx);
                        match error.code() {
                            "not_found" => {
                                toast_note(cx.text("copilot.project.missing"), window, cx)
                            }
                            _ => toast_problem(&error, window, cx),
                        }
                    }
                }
            },
        );
    }

    /// Writes a question about projects, for the person to look over before they ask it. What they have written stays.
    pub fn ask_about(
        &mut self,
        projects: Vec<Source>,
        question: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Projects take the place of those before them. Files and other sources do not go with them.
        let other = !self.sources.iter().all(Source::is_project);
        if other || !self.files.is_empty() || self.busy {
            let why = if self.busy {
                "copilot.steerPlaceholder"
            } else {
                "copilot.project.conflict"
            };
            return toast_note(cx.text(why), window, cx);
        }
        let names: Vec<_> = projects.iter().map(Source::mention).collect();
        self.sources = projects;
        self.add(&format!("{} {question}", names.join(" ")), window, cx);
    }

    /// Takes the sources back of a question that could not be asked. What the conversation stays with is known.
    pub fn give_back(&mut self, sources: Vec<Source>, prompt: &str) {
        let named = |one: &Source| !one.is_project() || prompt.contains(&one.mention());
        self.sources = sources.into_iter().filter(named).collect();
    }

    pub fn choose_source(&mut self, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        if self.sources.len() >= sources::MOST {
            let most = [("count", sources::MOST.into())];
            return toast_note(cx.text_with("copilot.project.limit", &most), window, cx);
        }
        let outside = |one: &Source| matches!(one.kind, sources::Kind::Connection { .. });
        let projects = self.about_projects();
        let others = self.sources.iter().any(outside);
        if (projects && outside(&source)) || (others && source.is_project()) {
            return toast_note(cx.text("copilot.composer.leaveProject"), window, cx);
        }
        // An answer from chosen sources alone is not about what was open.
        self.about = None;
        sources::chose(&source, cx);
        self.sources.push(source);
    }

    /// Beside another app, what can be asked about is what is open there, and changes as the person goes on.
    pub fn stand_beside(&mut self, now: Entity<Now>, cx: &mut Context<Self>) {
        self.before = None;
        cx.observe(&now, |this, _, cx| this.look_back(cx)).detach();
        self.beside = Some(now);
        self.look_back(cx);
    }

    /// Asks what the person had open before they came here, where a question can be about it.
    pub fn look_back(&mut self, cx: &mut Context<Self>) {
        let workspace = Workspace::of(cx);
        let left = match &self.beside {
            Some(now) => now.read(cx).at.clone(),
            None => workspace.left.clone(),
        };
        let Some(left) = left else {
            return;
        };
        let own = matches!(left.part(0), Some("copilot" | "agent"));
        if own || self.before.as_ref().is_some_and(|(at, _)| *at == left) {
            return;
        }
        self.look_at(left.clone(), left, cx);
    }
    /// Asks what is at an address, for as long as the person stays where they are now.
    pub fn look_at(&mut self, stays: Route, at: Route, cx: &mut Context<Self>) {
        let me = &Workspace::of(cx).me;
        let organization = me.workspace.as_ref().map(|one| one.id.clone());
        let me = me.user.id.clone();
        if self
            .before
            .as_ref()
            .is_none_or(|(route, _)| *route != stays)
        {
            self.omit_chat = false;
        }
        self.before = Some((stays.clone(), None));
        cx.notify();
        let Some(organization) = organization.filter(|_| on_screen::about(&at)) else {
            return;
        };
        cx.work(
            move |api| on_screen::read(&api, &at, &organization, &me),
            move |this, answer, cx| {
                // What cannot be read now is not offered. Nothing else depends on it.
                if let (Some((at, seen)), Ok(found)) = (&mut this.before, answer)
                    && *at == stays
                {
                    *seen = found;
                    cx.notify();
                }
            },
        );
    }

    /// A connected program beside Chat gets the same checked room or thread as on the page.
    /// Do not pin an implicit choice across navigation, or reattach it after the person removes it.
    pub fn question_about(&self, cx: &App) -> Option<&OnScreen> {
        if self.about.is_some() {
            return self.about.as_ref();
        }
        if self.omit_chat || !self.is_program_asked(cx) {
            return None;
        }
        let (route, seen) = self.before.as_ref()?;
        let current = self.beside.as_ref()?.read(cx).at.as_ref()?;
        let allowed = self.answerer.computer()?.read(cx).allowed()?;
        if route != current || allowed.reach == "text" {
            return None;
        }
        seen.as_ref().filter(|place| place.conversation().is_some())
    }

    /// What the question is about, with a way to leave it out; or what it could be about.
    pub fn screen(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paint = cx.paint();
        let selected = self.question_about(cx);
        let about = selected.map(|about| {
            let name = about.title(cx);
            let words = cx.text_with("copilot.source.remove", &[("name", (&*name).into())]);
            let away = tiny_icon_button("about-away", "close", words)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.omit_chat = true;
                    this.about = None;
                    cx.notify();
                }))
                .named("leave-out-page");
            limit("keep", name, cx)
                .bg(paint.primary_container)
                .text_color(paint.on_primary_container)
                .child(away)
                .named("about-page")
        });
        let seen = self.before.as_ref().and_then(|(_, seen)| seen.clone());
        // The conversation of the page began where it is about. Beside an app the person goes on while they talk.
        let settled = self.beside.is_none() && (self.about.is_some() || self.session.is_some());
        let known = |seen: &OnScreen| selected.is_some_and(|about| about.is_same(seen));
        let limited = self.busy || !self.sources.is_empty() || self.kept.is_some();
        let seen = seen.filter(|seen| !settled && !limited && !known(seen));
        let ask = seen.map(|seen| {
            let name = seen.title(cx);
            let words = [("name", (&*name).into())];
            let words = cx.text_with("copilot.screen.ask", &words);
            limit("keep", words.clone(), cx)
                .id("ask-about")
                .role(Role::Button)
                .aria_label(words)
                .tab_index(0)
                .pe(px(10.))
                .border_1()
                .border_dashed()
                .border_color(paint.soft_line())
                .text_color(paint.on_surface_variant)
                .cursor_pointer()
                .hover(|ask| ask.bg(paint.state_hover))
                .focus_visible(|ask| ask.border_color(paint.focus_ring))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.about = Some(seen.clone());
                    this.focus(window, cx);
                    cx.notify();
                }))
                .named("ask-about")
        });
        let some = about.is_some() || ask.is_some();
        let line = row().flex_wrap().gap(px(6.)).children(about);
        some.then(|| line.children(ask).into_any_element())
    }

    /// The projects the conversation stays with, and a way to leave them.
    pub fn scope(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let kept = self.kept.as_ref()?;
        let left = self.left.as_ref() == Some(&kept.run);
        // Another choice says so itself.
        if self.sources.iter().any(Source::is_project) || (left && !self.sources.is_empty()) {
            return None;
        }
        let words = if left {
            cx.text("copilot.project.workspace")
        } else if self.busy {
            cx.text("copilot.project.checking")
        } else if kept.projects.iter().any(|one| one.name.is_empty()) {
            cx.text("copilot.project.pickAgain")
        } else {
            let names: Vec<_> = kept.projects.iter().map(Source::mention).collect();
            let names = names.join(" \u{b7} ");
            cx.text_with("copilot.project.inherit", &[("projects", (&*names).into())])
        };
        let run = kept.run.clone();
        let leave = tiny_button("leave-projects")
            .ghost()
            .label(cx.text("copilot.project.exit"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.left = Some(run.clone());
                cx.notify();
            }))
            .named("leave-projects");
        let words = quiet(words, cx).min_w_0();
        let scope = row().gap(px(6.)).px(px(4.)).child(words);
        Some(scope.children((!left).then_some(leave)).into_any_element())
    }

    /// The sources the question is limited to, each with a way to leave it out.
    pub fn limits(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.sources.is_empty() {
            return None;
        }
        let paint = cx.paint();
        let shown = self.sources.iter().enumerate().map(|(at, source)| {
            let title = source.title();
            let named = [("name", (&title).into())];
            let away = tiny_icon_button(
                ("source-away", at),
                "close",
                cx.text_with("copilot.source.remove", &named),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sources.remove(at);
                cx.notify();
            }))
            .named(format!("leave-out {}", source.name));
            limit(source.icon, title.into(), cx)
                .bg(paint.primary_container)
                .text_color(paint.primary)
                .child(away)
                .named(format!("source {}", source.name))
        });
        Some(
            row()
                .flex_wrap()
                .gap(px(6.))
                .children(shown)
                .into_any_element(),
        )
    }
    /// What the answer keeps to, for the line under the field: the chosen sources alone, which leaves skills out.
    pub fn keeps_to(&self, cx: &App) -> Option<SharedString> {
        if self.sources.is_empty() || self.about_projects() {
            return None;
        }
        let words = self.text(cx);
        let named = |skill: &&Skill| words.contains(&format!("@{}", skill.name));
        Some(cx.text(match self.skills().iter().find(named) {
            Some(_) => "copilot.source.skipSkills",
            None => "copilot.source.only",
        }))
    }
}

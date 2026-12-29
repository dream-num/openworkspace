//! The briefing at the top of a project: what could go wrong, what people disagree about and what moved. The facts are
//! worked out here, and the server reads the discussions as this person may read them. Beside the discussions
//! themselves it stands without the facts, shut until somebody wants it. The page's side is `ProjectBrief.tsx`.

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, Window, div, linear_color_stop, linear_gradient, prelude::*, px,
};
use gpui_component::button::ButtonVariants;
use ows_api::projects::{self as api, ProjectDigestOutput, project_digest::Signal};
use ows_client::CallError;
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, When, Words, Workspace,
    beside::ask,
    look::over,
    open, open_link,
    parts::{
        Pressed, Worded, bare, base_button, column, icon_button, measured, quiet, row,
        small_button, symbol, tiny_button, waiting,
    },
    pieces::star,
};

use crate::{
    bits::{assistant, small, when, whose},
    excerpt::{plain, two_lines},
    facts::{Fact, Seen, facts, words_of},
    goal::{Goal, Record, me},
    report::ask_models,
    sources::Kind,
};

/// What it is made of, in the order of the page: what needs a look first.
const PARTS: [(&str, &str); 3] = [
    ("risk", "warning"),
    ("difference", "chat"),
    ("progress", "check_circle"),
];
/// How often a model may be asked again while people write.
const PAUSE: Duration = Duration::from_secs(300);
/// What parts one of its columns from the next, on both sides of the line between them.
const APART: f32 = 20.;
/// Up to how much room they stand under each other, and only the first of them before somebody asks for all.
const NARROW: f32 = 740.;

pub struct Brief {
    goal: Entity<Goal>,
    digest: Option<ProjectDigestOutput>,
    models: bool,
    asked: Option<Instant>,
    more: bool,
    /// The signal whose earlier word is shown.
    before: Option<String>,
    looked: i64,
    turn: usize,
    version: i64,
    /// It tells of the discussions alone, and is open.
    is_talk: bool,
    is_open: bool,
    /// How wide its parts are together, as they were drawn last.
    width: f32,
    _heard: [Subscription; 2],
}

/// A line of the briefing, from here or from the server.
enum Line {
    Fact(Fact),
    Signal(Signal),
}

impl Line {
    fn kind(&self) -> &str {
        match self {
            Self::Fact(fact) => fact.kind,
            Self::Signal(signal) => &signal.kind,
        }
    }
    /// What it says: in short, where a model wrote that.
    fn words(&self, cx: &App) -> SharedString {
        match self {
            Self::Fact(fact) => cx.text_with(
                fact.text,
                &[
                    ("title", fact.title.clone().into()),
                    ("before", fact.title.clone().into()),
                    ("after", fact.after.clone().into()),
                ],
            ),
            Self::Signal(signal) => plain(words_of(signal)).into(),
        }
    }
}

impl Brief {
    pub fn new(goal: Entity<Goal>, cx: &mut Context<Self>) -> Self {
        Self::made(goal, false, cx)
    }
    /// The one beside the discussions.
    pub fn of_talks(goal: Entity<Goal>, cx: &mut Context<Self>) -> Self {
        Self::made(goal, true, cx)
    }
    fn made(goal: Entity<Goal>, is_talk: bool, cx: &mut Context<Self>) -> Self {
        let heard = [
            cx.observe(&goal, |this, goal, cx| {
                let version = goal.read(cx).ready().map_or(0, |goal| goal.version);
                if version != this.version {
                    this.version = version;
                    this.read(cx);
                }
                cx.notify();
            }),
            cx.follow(
                &["chat.", "office.comment.", "mail.message."],
                |this, cx| this.read(cx),
            ),
        ];
        ask_models(cx, |this: &mut Self, set_up| this.models = set_up);
        // The moment of this look is kept, never what was seen.
        let workspace = Workspace::of(cx);
        let name = format!("project seen {}", goal.read(cx).id);
        let looked = workspace.own(&name).unwrap_or(0);
        if !is_talk {
            let now = cx.clock().now().timestamp().as_millisecond();
            workspace.keep_own(&name, &now);
        }
        let version = goal.read(cx).ready().map_or(0, |goal| goal.version);
        let mut brief = Self {
            goal,
            digest: None,
            models: false,
            asked: None,
            more: false,
            before: None,
            looked,
            turn: 0,
            version,
            is_talk,
            is_open: !is_talk,
            width: 0.,
            _heard: heard,
        };
        brief.read(cx);
        brief
    }
    /// Whether there is a discussion to read at all.
    fn talks(&self, cx: &App) -> bool {
        self.goal.read(cx).ready().is_some_and(|goal| {
            let excerpt = goal.bindings.iter().any(|one| one.communication.is_some());
            excerpt || !goal.of(Kind::Conversation).is_empty()
        })
    }
    /// Reads the discussion. Many messages at once ask once.
    fn read(&mut self, cx: &mut Context<Self>) {
        if !self.talks(cx) {
            return;
        }
        self.turn += 1;
        let turn = self.turn;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(600))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.turn == turn {
                    this.ask(false, cx);
                }
            });
        })
        .detach();
    }
    fn ask(&mut self, short: bool, cx: &mut Context<Self>) {
        let turn = self.turn;
        let input = api::ProjectDigestInput {
            project_id: self.goal.read(cx).id.clone(),
            summarize: Some(short),
        };
        cx.call::<api::ProjectDigest>(input, move |this, answer: Result<_, CallError>, cx| {
            if this.turn != turn {
                return;
            }
            match answer {
                Ok(digest) => this.digest = Some(digest),
                Err(_) if !short => {
                    this.digest = Some(ProjectDigestOutput {
                        partial: true,
                        signals: vec![],
                    });
                }
                Err(_) => {}
            }
            let rested = this.asked.is_none_or(|asked| asked.elapsed() > PAUSE);
            if !short && this.models && rested {
                this.asked = Some(Instant::now());
                this.ask(true, cx);
            }
            cx.notify();
        });
    }

    /// What is to be seen to first, in the words of the briefing.
    pub fn risk(&self, cx: &App) -> Option<SharedString> {
        let lines = self.lines(cx);
        let risk = lines.iter().find(|line| line.kind() == "risk")?;
        Some(risk.words(cx))
    }
    fn lines(&self, cx: &App) -> Vec<Line> {
        let signals = self.digest.iter().flat_map(|digest| digest.signals.clone());
        let signals = signals.map(Line::Signal);
        if self.is_talk {
            return signals.collect();
        }
        let goal = self.goal.read(cx);
        let Some(record) = goal.ready() else {
            return vec![];
        };
        let files = goal.files.ready().map(|files| {
            let files = files.iter();
            files
                .map(|(id, file)| (id.clone(), file.name.clone(), file.saved))
                .collect::<Vec<_>>()
        });
        let rows = goal.all();
        let past = rows.iter().filter(|row| row.kind == Kind::Reference);
        let past = past.filter_map(|row| Some((row.binding.id.clone(), row.item.clone()?)));
        let asked = goal.asked.ready().cloned().unwrap_or_default();
        let now = cx.clock().now();
        let seen = Seen {
            goal: &record,
            tasks: &goal.tasks(cx),
            asked: &asked,
            files: &files.unwrap_or_default(),
            now: now.timestamp().as_millisecond(),
            today: now.date(),
            zone: &cx.clock().zone,
            looked: self.looked,
            me: &me(cx),
            past: &past.collect::<Vec<_>>(),
        };
        let facts = facts(&seen).into_iter().map(Line::Fact);
        facts.chain(signals).collect()
    }

    fn draw_line(
        &self,
        at: usize,
        line: &Line,
        width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let words = line.words(cx);
        let body = |at: usize, words: SharedString| {
            div()
                .id(("brief", at))
                .role(gpui::Role::Link)
                .aria_label(words.clone())
                .pressed(paint.focus_ring)
                .rounded(px(6.))
                .hover(|line| line.text_color(paint.primary).underline())
                .child(
                    div()
                        .line_clamp(2)
                        .child(two_lines(&words, px(width), window)),
                )
        };
        match line {
            Line::Fact(fact) => {
                let to = fact.to.clone();
                let when = when(fact.at, cx);
                let since = fact.since.then(|| cx.text("projects.context.since"));
                let under =
                    since.map_or(when.to_string(), |since| format!("{since} \u{b7} {when}"));
                column()
                    .gap(px(4.))
                    .child(
                        body(at, words).on_click(move |_, window, cx| open(to.clone(), window, cx)),
                    )
                    .child(small(under, false, cx))
                    .into_any_element()
            }
            Line::Signal(signal) => {
                let link = signal.href.clone();
                let when = when(signal.at as i64, cx);
                let author = signal.author.clone().map(|name| {
                    let Some(id) = signal.author_id.as_deref().filter(|id| !id.is_empty()) else {
                        return small(format!("{name} \u{b7}"), false, cx);
                    };
                    let picture = signal.author_picture.clone();
                    row()
                        .gap(px(4.))
                        .child(whose(("author", at), (id, &name), picture, 20., cx))
                        .child(small("\u{b7}", false, cx))
                });
                let short = signal.summary.is_some().then(|| {
                    small(
                        format!("{} \u{b7}", cx.text("projects.brief.ai")),
                        false,
                        cx,
                    )
                });
                let earlier = signal.evidence.as_ref().map(|evidence| {
                    let shown = self.before.as_ref() == Some(&signal.href);
                    let key = signal.href.clone();
                    let label = format!(
                        "{} \u{b7} {}",
                        cx.text(&format!("projects.brief.{}", evidence.relation)),
                        cx.text("projects.brief.previous")
                    );
                    let told = shown.then(|| {
                        let link = evidence.href.clone();
                        column()
                            .ps(px(8.))
                            .border_s(px(2.))
                            .border_color(paint.outline_variant)
                            .child(
                                div()
                                    .id(("earlier", at))
                                    .role(gpui::Role::Link)
                                    .aria_label(plain(&evidence.text))
                                    .pressed(paint.focus_ring)
                                    .child(plain(&evidence.text))
                                    .on_click(move |_, window, cx| open_link(&link, window, cx)),
                            )
                            .child(small(crate::bits::when(evidence.at as i64, cx), false, cx))
                    });
                    column()
                        .gap(px(4.))
                        .child(
                            row().child(
                                tiny_button(("show-earlier", at))
                                    .ghost()
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.before = Some(key.clone())
                                            .filter(|key| this.before.as_ref() != Some(key));
                                        cx.notify();
                                    })),
                            ),
                        )
                        .children(told)
                });
                column()
                    .gap(px(4.))
                    .child(
                        body(at, words).on_click(move |_, window, cx| open_link(&link, window, cx)),
                    )
                    .child(
                        row()
                            .gap(px(4.))
                            .children(short)
                            .children(author)
                            .child(small(when, false, cx)),
                    )
                    .children(earlier)
                    .into_any_element()
            }
        }
    }
}

/// The part of the page that asks the assistant about the project.
fn asks(id: &str, cx: &App) -> Option<impl IntoElement + use<>> {
    let id = id.to_owned();
    Workspace::of(cx).has("copilot").then(|| {
        bare(base_button("ask-project"), cx)
            .h(px(32.))
            .px(px(16.))
            .bg(cx.paint().primary_container)
            .font_weight(MEDIUM)
            .rounded_full()
            .child(
                row()
                    .gap(px(8.))
                    .child(star(18.))
                    .says(cx.text("projects.context.ask")),
            )
            .on_click(move |_, window, cx| {
                ask(assistant("").with("project", id.as_str()), window, cx);
            })
            .named("ask-project")
    })
}

impl Render for Brief {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let (talks, goal) = (self.talks(cx), self.goal.read(cx));
        let is_read = goal.rows.ready().is_some() && goal.asked.ready().is_some();
        let Some(id) = goal.ready().map(|goal| goal.id.clone()) else {
            return div().into_any_element();
        };
        if self.is_talk && !talks {
            return div().into_any_element();
        }
        let lines = self.lines(cx);
        let partial = self.digest.as_ref().is_some_and(|digest| digest.partial);
        if lines.is_empty() && !partial {
            if !self.is_talk && !is_read {
                return div().into_any_element();
            }
            if talks && self.digest.is_none() {
                return div().h(px(3.)).child(waiting(cx)).into_any_element();
            }
            let asks = asks(&id, cx).filter(|_| !self.is_talk);
            return row().children(asks).into_any_element();
        }
        let groups = PARTS.map(|(kind, icon)| {
            let these = lines.iter().filter(|line| line.kind() == kind);
            (kind, icon, these.collect::<Vec<_>>())
        });
        let groups = groups.into_iter().filter(|group| !group.2.is_empty());
        let mut groups = groups.collect::<Vec<_>>();
        let count = groups.len();
        // Before it is measured it stands as in much room.
        let is_narrow = self.width > 0. && self.width <= NARROW;
        let hidden = if is_narrow {
            lines.len().saturating_sub(1)
        } else {
            lines.len() - count
        };
        if is_narrow && !self.more {
            groups.truncate(1);
        }
        let share = if is_narrow || count == 0 {
            self.width
        } else {
            (self.width - (count - 1) as f32 * APART) / count as f32
        };
        let mut at = 0;
        let parts = groups
            .iter()
            .enumerate()
            .map(|(place, (kind, icon, these))| {
                let later = place > 0;
                let inset = if later && !is_narrow { APART + 1. } else { 0. };
                let most = if self.more { usize::MAX } else { 1 };
                let shown = these.iter().take(most).map(|line| {
                    at += 1;
                    self.draw_line(at, line, share - inset, window, cx)
                });
                let shown = shown.collect::<Vec<_>>();
                let color = match *kind {
                    "progress" => paint.success,
                    "risk" => paint.warning,
                    _ => paint.tertiary,
                };
                let name = row()
                    .gap(px(8.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(symbol(icon).size(px(18.)).text_color(color))
                    .says(cx.text(&format!("projects.brief.{kind}")))
                    .child(quiet(these.len().to_string(), cx).font_weight(FontWeight::NORMAL));
                let part = column().min_w_0().gap(px(8.)).child(name).children(shown);
                let part = match (is_narrow, later) {
                    (true, true) => part.pt(px(12.)).border_t_1(),
                    (false, true) => part.ps(px(APART)).border_s_1(),
                    _ => part,
                };
                part.when(!is_narrow, |part| part.flex_1())
                    .border_color(paint.outline_variant)
                    .named(format!("brief {kind}"))
            });
        let parts = parts.collect::<Vec<_>>();
        let more = (lines.len() > 1 && (hidden > 0 || self.more)).then(|| {
            let label = if self.more {
                cx.text("projects.brief.less")
            } else {
                cx.text_with("projects.brief.more", &[("count", hidden.into())])
            };
            row().child(
                bare(small_button("more-facts"), cx)
                    // Its words begin where the lines above do.
                    .ms(px(-10.))
                    .worded(label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.more = !this.more;
                        cx.notify();
                    }))
                    .named("more-facts"),
            )
        });
        let basis = if partial {
            "projects.brief.partial"
        } else {
            "projects.brief.access"
        };
        let private = cx.text("projects.brief.private");
        let basis = format!("{private} \u{b7} {}", cx.text(basis));
        let title = if self.is_talk {
            "projects.brief.discussion"
        } else {
            "projects.brief.title"
        };
        let title = cx.text(title);
        let toggle = self.is_talk.then(|| {
            let icon = if self.is_open {
                "keyboard_arrow_up"
            } else {
                "keyboard_arrow_down"
            };
            icon_button("show-brief", icon, title.clone())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.is_open = !this.is_open;
                    cx.notify();
                }))
                .named("show-brief")
        });
        let name = row()
            .gap(px(8.))
            .text_size(px(17.))
            .line_height(px(24.))
            .font_weight(FontWeight::SEMIBOLD)
            .children(self.models.then(|| star(22.)))
            .says(title);
        let measure = measured(
            |brief: &mut Self, room, cx| {
                let now = f32::from(room.width);
                if std::mem::replace(&mut brief.width, now) != now {
                    cx.notify();
                }
            },
            cx,
        );
        let asks = asks(&id, cx);
        let head = row()
            .flex_wrap()
            .gap_x(px(14.))
            .gap_y(px(8.))
            .child(name)
            .children(toggle)
            .child(quiet(basis, cx).text_size(px(13.)).line_height(px(20.)))
            .map(|head| {
                if is_narrow {
                    head.children(asks.map(|asks| row().w_full().child(asks)))
                } else {
                    head.child(div().flex_1()).children(asks)
                }
            });
        let grid = |is_narrow: bool| -> Div {
            if is_narrow {
                column().gap(px(14.))
            } else {
                row().items_stretch().gap(px(APART))
            }
        };
        let shown = self
            .is_open
            .then(|| grid(is_narrow).mt(px(16.)).children(parts));
        let ground = linear_gradient(
            110.,
            linear_color_stop(over(paint.primary_container, 0.26, paint.surface), 0.),
            linear_color_stop(paint.surface, 0.55),
        );
        column()
            .relative()
            .px(px(22.))
            .py(px(18.))
            .rounded(px(20.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(ground)
            .child(div().relative().w_full().child(measure))
            .child(head)
            .children(shown)
            .children(more.filter(|_| self.is_open).map(|more| more.mt(px(10.))))
            .named("brief")
            .into_any_element()
    }
}

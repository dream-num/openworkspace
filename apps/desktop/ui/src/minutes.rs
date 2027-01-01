//! Shared by a held meeting and the corresponding event in Calendar.
//! Both routes act on the organizer's minutes, never a personal Office file.
use crate::{
    Calls, Named, Route, Sides, When, Words, open,
    parts::{Ask, Worded, column, field, input, quiet, small_button, toast_problem},
    pick::choice_field,
};
use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};
use gpui_component::input::InputState;
use ows_api::{
    meet::{MinutesRequest, MinutesRequestInput, minutes_status::Summary},
    minutes::{BriefGet, BriefGetInput},
};

/// One read-only scope chooser for organizers and attendees.
pub fn scope_field(scope: &Entity<String>, transcript_only: bool, cx: &App) -> Div {
    let options = [
        (
            "replay",
            if transcript_only {
                "meet.minutes.withTranscript"
            } else {
                "meet.minutes.withReplay"
            },
        ),
        ("minutes", "meet.minutes.only"),
    ]
    .map(|(value, label)| (value.to_owned(), cx.text(label)));
    let set = scope.clone();
    let control = choice_field(
        "minutes-scope",
        scope.read(cx),
        options.into(),
        move |value, _, cx| {
            set.update(cx, |current, cx| {
                *current = value;
                cx.notify();
            });
        },
    );
    field(cx.text("meet.minutes.scope"), control, cx)
}

#[derive(Default)]
pub struct MinutesLinks {
    links: Vec<Summary>,
    busy: Option<String>,
}

impl MinutesLinks {
    pub fn set(&mut self, links: Vec<Summary>) {
        self.links = links;
    }

    pub fn draw<V: 'static>(
        &self,
        state: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Option<Div> {
        if self.links.is_empty() {
            return None;
        }
        let mut body = column().items_to_start().gap(px(4.));
        for (index, link) in self.links.iter().enumerate() {
            let mut title = cx.text("meet.minutes.title").to_string();
            if self.links.len() > 1 {
                title.push_str(&format!(" · {}", cx.long(link.started_at)));
            }
            let id = link.summary.clone();
            let action =
                small_button(("meeting-minutes", index)).loading(self.busy.as_ref() == Some(&id));
            let transcript_only = link.transcript_only.unwrap_or_default();
            let action = match link.access.as_deref() {
                Some("replay") => {
                    let route = Route::of(["meet", "minutes", &id]);
                    action
                        .worded(title)
                        .on_click(move |_, window, cx| open(route.clone(), window, cx))
                }
                Some("minutes") => {
                    let request = link.request.clone();
                    action
                        .worded(title)
                        .on_click(cx.listener(move |_, _, window, cx| {
                            read(
                                id.clone(),
                                request.clone(),
                                transcript_only,
                                state,
                                window,
                                cx,
                            );
                        }))
                }
                _ if link.request.is_some() => {
                    title.push_str(&format!(" · {}", cx.text("drive.askAccess.follow")));
                    let route =
                        Route::of(["requests", link.request.as_deref().unwrap_or_default()]);
                    action
                        .worded(title)
                        .on_click(move |_, window, cx| open(route.clone(), window, cx))
                }
                _ => {
                    title.push_str(&format!(" · {}", cx.text("drive.askAccess.ask")));
                    action
                        .worded(title)
                        .on_click(cx.listener(move |_, _, window, cx| {
                            ask(id.clone(), false, transcript_only, state, window, cx);
                        }))
                }
            };
            body = body.child(action.named(format!("meeting-minutes {index}")));
        }
        Some(body)
    }
}

fn ask<V: 'static>(
    summary: String,
    upgrade: bool,
    transcript_only: bool,
    state: fn(&mut V) -> &mut MinutesLinks,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let view = cx.entity();
    let scope = cx.new(|_| "replay".to_owned());
    let message = cx.new(|cx| InputState::new(window, cx));
    let (shown, note) = (scope.clone(), message.clone());
    let title = format!(
        "{} · {}",
        cx.text("meet.minutes.title"),
        cx.text("drive.askAccess.ask")
    );
    Ask::new(title, cx.text("drive.askAccess.ask")).open(
        move |_, cx| {
            let content = if upgrade {
                quiet(
                    cx.text(if transcript_only {
                        "meet.minutes.withTranscript"
                    } else {
                        "meet.minutes.withReplay"
                    }),
                    cx,
                )
            } else {
                scope_field(&shown, transcript_only, cx)
            };
            column()
                .gap(px(12.))
                .child(content)
                .child(field(
                    cx.text("drive.askAccess.message"),
                    input(&note, cx),
                    cx,
                ))
                .into_any_element()
        },
        move |window, cx| {
            let text: String = message.read(cx).value().trim().chars().take(500).collect();
            let input = MinutesRequestInput {
                summary: summary.clone(),
                scope: scope.read(cx).clone(),
                message: (!text.is_empty()).then_some(text),
            };
            let id = summary.clone();
            view.update(cx, |this, cx| {
                let links = state(this);
                if links.busy.is_some()
                    || !links.links.iter().any(|entry| {
                        entry.summary == id
                            && entry.request.is_none()
                            && entry.access.as_deref() != Some("replay")
                    })
                {
                    return;
                }
                links.busy = Some(id.clone());
                cx.notify();
                cx.call_in::<MinutesRequest>(window, input, move |this, answer, window, cx| {
                    let links = state(this);
                    links.busy = None;
                    match answer {
                        Ok(reply) => {
                            if let Some(entry) = links.links.iter_mut().find(|entry| {
                                entry.summary == id && entry.access.as_deref() != Some("replay")
                            }) {
                                entry.request = Some(reply.request);
                            }
                        }
                        Err(error) => toast_problem(&error, window, cx),
                    }
                });
            });
            true
        },
        window,
        cx,
    );
}

fn read<V: 'static>(
    summary: String,
    request: Option<String>,
    transcript_only: bool,
    state: fn(&mut V) -> &mut MinutesLinks,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let query = BriefGetInput {
        summary: summary.clone(),
    };
    cx.call_in::<BriefGet>(window, query, move |this, answer, window, cx| {
        if !state(this)
            .links
            .iter()
            .any(|link| link.summary == summary && link.access.as_deref() == Some("minutes"))
        {
            return;
        }
        let brief = match answer {
            Ok(value) => value,
            Err(error) => {
                toast_problem(&error, window, cx);
                return;
            }
        };
        let view = cx.entity();
        let action = if request.is_some() {
            "drive.askAccess.follow"
        } else if transcript_only {
            "meet.minutes.askTranscript"
        } else {
            "meet.minutes.askReplay"
        };
        Ask::new(cx.text("meet.minutes.title"), cx.text("meet.close"))
            .closes()
            .also(cx.text(action), move |window, cx| {
                let (current, summary, request) = (view.clone(), summary.clone(), request.clone());
                window.defer(cx, move |window, cx| {
                    if let Some(id) = request {
                        open(Route::of(["requests", &id]), window, cx);
                    } else {
                        current.update(cx, |_, cx| {
                            ask(summary, true, transcript_only, state, window, cx)
                        });
                    }
                });
                true
            })
            .open(
                move |_, cx| {
                    let mut content = column().gap(px(12.));
                    if let Some(overview) = &brief.overview {
                        content = content.child(div().child(overview.clone()));
                    }
                    for item in &brief.items {
                        content = content.child(div().child(item.text.clone()));
                        if let Some(due) = &item.due_date {
                            content = content.child(quiet(due.clone(), cx));
                        }
                    }
                    div()
                        .id("meeting-brief")
                        .max_h(px(360.))
                        .overflow_y_scroll()
                        .child(content)
                        .into_any_element()
                },
                |_, _| true,
                window,
                cx,
            );
    });
}

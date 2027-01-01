//! The organizer’s summary in a held meeting and in its Calendar occurrence.
//! Requesting the document never requests a transcript or recording.
use crate::{
    Calls, Named, Route, Sides, When, Words, open,
    parts::{Worded, column, quiet, small_button},
};
use gpui::{Context, Div, ParentElement, SharedString, Styled, px};
use ows_api::{
    drive::{AccessRequest, AccessRequestInput},
    meet::minutes_status::Summary,
};

#[derive(Default)]
pub struct MinutesLinks {
    links: Vec<Summary>,
    asking: Option<String>,
    problem: Option<SharedString>,
}

impl MinutesLinks {
    pub fn set(&mut self, links: Vec<Summary>) {
        self.links = links;
        self.problem = None;
    }

    pub fn draw<V: 'static>(
        &self,
        field: fn(&mut V) -> &mut Self,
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
            let action = small_button(("meeting-minutes", index));
            let route = if let Some(summary) = &link.summary {
                Some(Route::of(["meet", "minutes", summary, "0"]))
            } else if let Some(request) = &link.request {
                title.push_str(&format!(" · {}", cx.text("drive.askAccess.follow")));
                Some(Route::of(["requests", request]))
            } else if link.readable == Some(true) {
                link.file.as_ref().map(|file| Route::of(["file", file]))
            } else {
                None
            };
            let action = if let Some(route) = route {
                action
                    .worded(title)
                    .on_click(move |_, window, cx| open(route.clone(), window, cx))
            } else if let Some(file) = link.file.clone() {
                title.push_str(&format!(" · {}", cx.text("drive.askAccess.ask")));
                action
                    .worded(title)
                    .loading(self.asking.as_ref() == Some(&file))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let state = field(this);
                        if state.asking.is_some() {
                            return;
                        }
                        let id = file.clone();
                        state.asking = Some(id.clone());
                        state.problem = None;
                        cx.notify();
                        let input = AccessRequestInput {
                            id: id.clone(),
                            role: Some("viewer".to_owned()),
                            message: None,
                            target_workspace: None,
                        };
                        cx.call::<AccessRequest>(input, move |this, answer, cx| {
                            let state = field(this);
                            state.asking = None;
                            match answer {
                                Ok(asked) => {
                                    if let Some(link) = state.links.iter_mut().find(|link| {
                                        link.file.as_ref() == Some(&id)
                                            && link.readable != Some(true)
                                    }) {
                                        link.request = Some(asked.id);
                                    }
                                }
                                Err(error) => state.problem = Some(cx.problem(&error)),
                            }
                        });
                    }))
            } else {
                continue;
            };
            body = body.child(action.named(format!("meeting-minutes {index}")));
        }
        Some(body.children(self.problem.clone().map(|text| quiet(text, cx))))
    }
}

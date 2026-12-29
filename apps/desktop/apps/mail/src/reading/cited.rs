//! The paragraph an address leads to: where the workspace finds it today, its mark in the letter, and what is said where
//! it moved or is gone. A mail that is deleted, or no longer the reader's to see, is neither shown nor marked read.

use super::{EDGE, Reading, paragraphs};
use gpui::{Bounds, Context, Div, FontWeight, Pixels, Role, SharedString, div, prelude::*, px};
use ows_api::mail::{AnchorResolve, AnchorResolveInput, anchor_resolve::Quote};

use ows_ui::{Calls, Named, Paints, Route, Sides, Words};

/// A place in a mail, as an address and the workspace name it.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub part: String,
    /// In units of UTF-16.
    pub start: usize,
    pub quote: Option<Quote>,
}

enum State {
    Asked,
    Here,
    Moved,
    /// Its text says why.
    Gone(&'static str),
}

/// Which part of the way into view it has made. It stays in the middle while pictures come, until the reader scrolls.
#[derive(Clone, Copy)]
enum Seek {
    Out,
    At(Pixels),
    Done,
}

pub struct Cited {
    place: Place,
    revision: Option<String>,
    state: State,
    seek: Seek,
}

impl Cited {
    /// What an address says, as `parseMailPartAnchorQuery` of modules/mail/contracts/anchors.ts reads it.
    pub fn of(route: &Route) -> Option<Self> {
        let say = |name: &str| {
            let said = route.get(name).map(str::trim);
            said.filter(|said| !said.is_empty()).map(str::to_owned)
        };
        let start = say("offset").and_then(|start| start.parse().ok());
        let quote = say("quote").map(|exact| Quote {
            exact,
            prefix: say("prefix"),
            suffix: say("suffix"),
        });
        if quote.is_none() && (say("part").is_none() || start.is_none()) {
            return None;
        }
        Some(Self {
            place: Place {
                part: say("part").unwrap_or_else(|| "text/plain".into()),
                start: start.unwrap_or(0),
                quote,
            },
            revision: say("revision"),
            state: State::Asked,
            seek: Seek::Out,
        })
    }

    /// Whether the mail must not be shown, or not yet.
    pub fn covers(&self) -> bool {
        matches!(self.state, State::Asked | State::Gone(DELETED | UNREADABLE))
    }
    /// The text that says what became of it, and whether it is gone.
    fn told(&self) -> Option<(&'static str, bool)> {
        match self.state {
            State::Asked | State::Here => None,
            State::Moved => Some(("mail.anchor.moved", false)),
            State::Gone(why) => Some((why, true)),
        }
    }
}

const DELETED: &str = "mail.anchor.unavailable.deleted";
const UNREADABLE: &str = "mail.anchor.unavailable.unreadable";
const NOT_RETAINED: &str = "mail.anchor.unavailable.versionNotRetained";
const NOT_FOUND: &str = "mail.anchor.unavailable.notFound";

impl Reading {
    /// Asks where the paragraph is before anything is read, for asking is what tells whether the mail may be shown.
    pub(super) fn resolve(&mut self, cx: &mut Context<Self>) {
        let Some(cited) = &self.cited else { return };
        let input = AnchorResolveInput {
            mailbox: self.mailbox.clone(),
            message: self.message.clone(),
            mime_part: cited.place.part.clone(),
            start_offset: cited.place.start as i64,
            quote: cited.place.quote.clone(),
            revision: cited.revision.clone(),
            ..Default::default()
        };
        cx.call::<AnchorResolve>(input, |this, answer, cx| {
            let Some(cited) = &mut this.cited else { return };
            cited.state = match answer {
                Ok(answer) if answer.status == "unavailable" => {
                    State::Gone(match answer.reason.as_deref() {
                        Some("deleted") => DELETED,
                        Some("unreadable") => UNREADABLE,
                        Some("version_not_retained") => NOT_RETAINED,
                        _ => NOT_FOUND,
                    })
                }
                Ok(answer) => {
                    if let Some(found) = answer.resolved_anchor {
                        cited.place.part = found.mime_part.unwrap_or_default();
                        cited.place.start = found.start_offset.unwrap_or(0).max(0) as usize;
                    }
                    if answer.status == "moved" {
                        State::Moved
                    } else {
                        State::Here
                    }
                }
                Err(error) => match error.code() {
                    "forbidden" | "unauthenticated" => State::Gone(UNREADABLE),
                    "not_found" => State::Gone(DELETED),
                    // Out of the workspace's reach, the paragraph is looked for in the mail that is kept here.
                    _ => State::Here,
                },
            };
            this.read(cx);
            cx.notify();
        });
    }

    /// Marks the paragraph in its letter, which was just read.
    pub(super) fn mark_cited(&mut self, cx: &mut Context<Self>) {
        let Some(cited) = &self.cited else { return };
        if !matches!(cited.state, State::Here | State::Moved) {
            return;
        }
        let message = self.messages().iter().find(|one| one.id == self.message);
        let Some((message, (letter, _))) = message.zip(self.letters.get(&self.message)) else {
            return;
        };
        let words = paragraphs::cited(&message.text, message.html.as_deref(), &cited.place);
        let marked = words.is_some_and(|(words, before)| {
            // The plain part of a mail has a sign before each line it quotes, which the laid-out one has not: one line of
            // the paragraph is found all the same.
            let mut lines: Vec<_> = words
                .lines()
                .map(|line| line.trim_start_matches(['>', ' ']))
                .collect();
            lines.sort_by_key(|line| std::cmp::Reverse(line.len()));
            lines.insert(0, &words);
            letter.update(cx, |letter, cx| {
                cx.notify();
                lines.iter().any(|words| letter.mark(words, before))
            })
        });
        if marked {
            self.seeks = false;
        } else if let Some(cited) = &mut self.cited {
            cited.state = State::Gone(NOT_FOUND);
        }
    }

    /// Brings the paragraph to the middle of the conversation, told where it was just drawn.
    pub(super) fn center(&mut self, stands: Bounds<Pixels>, cx: &mut Context<Self>) {
        let Some(cited) = &mut self.cited else { return };
        let (room, now) = (self.scroll.bounds(), self.scroll.offset().y);
        match cited.seek {
            Seek::Done => return,
            Seek::At(put) if (put - now).abs() > px(1.) => return cited.seek = Seek::Done,
            _ => {}
        }
        // What is higher than the room begins at its top.
        let above = ((room.size.height - stands.size.height) / 2.).max(px(0.));
        let to = now - (stands.top() - room.top() - above);
        let to = to.clamp(-self.scroll.max_offset().y, px(0.));
        cited.seek = Seek::At(to);
        if (to - now).abs() > px(1.) {
            self.scroll.set_offset(gpui::point(px(0.), to));
            cx.notify();
        }
    }

    /// What is said over the conversation, or in place of it. It stays there while the conversation is scrolled.
    pub(super) fn draw_cited(&self, cx: &mut Context<Self>) -> Option<Div> {
        let paint = cx.paint();
        let (text, gone) = self.cited.as_ref()?.told()?;
        let covers = self.cited.as_ref().is_some_and(Cited::covers);
        let (ground, ink) = if gone {
            (paint.error_container, paint.on_error_container)
        } else {
            (paint.warning_container, paint.on_warning_container)
        };
        let text: SharedString = cx.text(text);
        let said = div()
            .id("cited")
            .role(if covers { Role::Alert } else { Role::Status })
            .aria_label(text.clone())
            .px(px(12.))
            .py(px(8.))
            .rounded(px(8.))
            .bg(ground)
            .text_color(ink)
            .text_size(px(13.))
            .line_height(px(18.))
            .font_weight(FontWeight::MEDIUM)
            .says(text);
        Some(
            div()
                .flex_none()
                .mt(px(8.))
                .mb(px(12.))
                .px(px(EDGE))
                .child(said.relative().named("cited")),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_names_a_paragraph() {
        let of = |said: &str| {
            let route = Route::parse(&format!("#/mail/message/m1?{said}"), "").unwrap();
            Cited::of(&route).map(|cited| (cited.place, cited.revision))
        };
        let place = |part: &str, start, quote: Option<Quote>| Place {
            part: part.into(),
            start,
            quote,
        };
        assert_eq!(
            of("mailbox=a@example.com&part=text%2Fhtml&offset=12&revision=r1"),
            Some((place("text/html", 12, None), Some("r1".into())))
        );
        let quote = Quote {
            exact: "Why? Really?".into(),
            prefix: Some("so:".into()),
            suffix: None,
        };
        assert_eq!(
            of("quote=Why%3F%20Really%3F&prefix=so%3A&suffix="),
            Some((place("text/plain", 0, Some(quote)), None))
        );
        // Neither names a place in the mail.
        assert_eq!(of("mailbox=a@example.com"), None);
        assert_eq!(of("part=text%2Fplain&offset=-3"), None);
        assert_eq!(of("offset=3"), None);
    }
}

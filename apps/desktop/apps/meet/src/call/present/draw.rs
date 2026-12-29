//! How a presented file stands on the stage: its editor, over it who presents and what can be done about it, and for
//! the presenter of a deck the way through its slides.

use super::{Aside, Presented, Slide, place};
use crate::{
    call::look::{dark, filled, pale},
    page::names::said,
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, Render, Role, SharedString, Styled,
    Window, div, prelude::*, px,
};
use gpui_component::{button::Button, scroll::ScrollableElement};
use ows_ui::{
    Named, Sides, Words, kind,
    look::{Paints, over},
    parts::{button, column, glyph, row, symbol},
    pieces::mark,
    tip::Tip,
    when::length,
};

/// Under this width what the presenter alone sees stands under the file.
const BESIDE: f32 = 900.;

impl Presented {
    fn pill(icon: &str, text: SharedString, cx: &App) -> Div {
        let paint = dark(cx);
        row()
            .relative()
            .flex_none()
            .h(px(28.))
            .px(px(10.))
            .gap(px(6.))
            .rounded(px(8.))
            .bg(paint.surface_container_high)
            .text_size(px(12.))
            .line_height(px(18.))
            .child(symbol(icon).size(px(16.)))
            .says(text)
    }

    /// A button of the file's own bars. What is on, or the one to press now, has the colour.
    fn button(
        &self,
        id: &'static str,
        icon: &str,
        text: SharedString,
        on: bool,
        cx: &mut Context<Self>,
        then: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        let paint = dark(cx);
        let (ground, ink) = if on {
            (paint.primary_container, paint.on_primary_container)
        } else {
            (paint.surface_container_high, paint.on_surface)
        };
        filled(button(id), ground, ink, cx)
            .h(px(28.))
            .rounded(px(8.))
            .icon(glyph(icon).size(px(16.)))
            .label(text)
            .on_click(cx.listener(move |this, _, window, cx| then(this, window, cx)))
    }

    /// Who presents, and where the person is beside them.
    fn who(&self, cx: &App) -> Option<SharedString> {
        let now = self.now()?;
        let name = said(&now.presenter.name, cx);
        let name = name.as_ref();
        if self.is_mine(cx) {
            return Some(cx.text("meet.present.youArePresenting"));
        }
        let named = |id: &str| cx.text_with(id, &[("name", name.into())]);
        if self.follows {
            return Some(named("meet.present.following"));
        }
        if let Some(at) = self.at() {
            let given = [("name", name.into()), ("n", (at as i64 + 1).into())];
            return Some(cx.text_with("meet.present.presenterOnSlide", &given));
        }
        let cells = place::cells(self.view()).filter(|_| now.file.kind == "sheet");
        Some(match cells {
            Some(cells) => {
                let given = [("name", name.into()), ("cell", cells.first.into())];
                cx.text_with("meet.present.presenterAtCell", &given)
            }
            None => named("meet.present.browsingOwn"),
        })
    }

    /// What the agent says about the file, and what has it speak and be silent.
    fn speaking(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let narration = self.now().and_then(|it| it.narration.clone());
        let narration = narration.unwrap_or_default();
        let lecture = narration.lecture.as_deref();
        let speaks = narration.active || lecture == Some("playing");
        let mut parts = vec![];
        if speaks {
            let text = match (narration.page_number, narration.total_pages) {
                (Some(at), Some(of)) => {
                    let given = [("current", at.into()), ("total", of.into())];
                    cx.text_with("meet.present.narratingPage", &given)
                }
                _ => cx.text("meet.present.narrating"),
            };
            let pill = Self::pill("volume_up", text, cx).named("narrating");
            parts.push(pill.into_any_element());
        }
        let held = self.hosting.read(cx).is_held();
        if !speaks && lecture == Some("paused") {
            let text = if held {
                "meet.hosting.state.held"
            } else {
                "meet.present.paused"
            };
            let pill = Self::pill("pause", cx.text(text), cx).named("lecture-paused");
            parts.push(pill.into_any_element());
        }
        if !self.has_speaker(cx) {
            return parts;
        }
        let why = match (held, self.narrates) {
            (true, _) => Some("meet.present.narrateHeld"),
            (_, Some(false)) => Some("meet.present.narrateUnavailable"),
            _ => None,
        };
        let why = why.map(|why| cx.text(why));
        let off = self.busy || why.is_some();
        if lecture.is_some() || !speaks {
            let (id, icon, text, action) = match lecture {
                Some("playing") => (
                    "pause-lecture",
                    "pause",
                    "meet.present.pauseLecture",
                    "pause",
                ),
                Some(_) => (
                    "resume-lecture",
                    "play_arrow",
                    "meet.present.resumeLecture",
                    "resume",
                ),
                None => (
                    "start-lecture",
                    "play_arrow",
                    "meet.present.startLecture",
                    "lecture",
                ),
            };
            let button = self.button(id, icon, cx.text(text), true, cx, move |this, _, cx| {
                this.narrate(Some(action), cx);
            });
            let stops = lecture == Some("playing");
            let button = pale(button, if stops { self.busy } else { off }, cx);
            let button = button.when_some(why.clone(), Button::tip).named(id);
            parts.push(button.into_any_element());
        }
        let (id, icon, text, action) = if speaks || lecture.is_some() {
            (
                "stop-narration",
                "stop_circle",
                "meet.present.stopNarration",
                Some("stop"),
            )
        } else if self.now().is_some_and(|it| it.file.kind == "slide") {
            ("narrate", "volume_up", "meet.present.narrateSlide", None)
        } else {
            ("narrate", "volume_up", "meet.present.narratePage", None)
        };
        let button = self.button(id, icon, cx.text(text), false, cx, move |this, _, cx| {
            this.narrate(action, cx);
        });
        let off = if action.is_some() { self.busy } else { off };
        let button = pale(button, off, cx).when_some(why, Button::tip);
        parts.push(button.named(id).into_any_element());
        parts
    }

    /// Light or dark, for this person alone.
    fn lighting(&self, cx: &mut Context<Self>) -> Div {
        let (paint, on) = (dark(cx), self.is_dark(cx));
        let (icon, text) = if on {
            ("bedtime-fill", "meet.present.lightMode")
        } else {
            ("bedtime", "meet.present.darkMode")
        };
        let (ground, ink) = if on {
            (paint.primary_container, paint.on_primary_container)
        } else {
            (paint.surface_container_high, paint.on_surface)
        };
        let button = filled(button("file-dark"), ground, ink, cx)
            .size(px(28.))
            .p_0()
            .rounded(px(8.))
            .icon(glyph(icon))
            .toggled(on)
            .tip(cx.text(text))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.dark = Some(!on);
                cx.notify();
            }));
        div().relative().flex_none().child(button).named(if on {
            "file is dark"
        } else {
            "file is light"
        })
    }

    /// Gives the slideshow the whole screen, which only the client's window can.
    fn filling(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let whole = self.is_whole(window);
        let (icon, text) = if whole {
            ("fullscreen_exit", "meet.present.exitFullscreen")
        } else {
            ("fullscreen", "meet.present.fullscreen")
        };
        let text = cx.text(text);
        let button = self.button("fill", icon, text, false, cx, move |this, window, cx| {
            this.fill(!whole, window, cx);
        });
        div().relative().flex_none().child(button).named(if whole {
            "leave-whole"
        } else {
            "whole"
        })
    }

    fn head(&self, cx: &mut Context<Self>) -> Option<Div> {
        let now = self.now()?.clone();
        let (mine, hosts) = (self.is_mine(cx), self.room.read(cx).hosts());
        let (opens, plays) = (self.may_open(cx), self.plays());
        // The audience sees nothing but the slides.
        if plays && !mine && !hosts {
            return None;
        }
        let paint = dark(cx);
        let (icon, color) = kind::look(kind::of(&now.file.kind, &now.file.name), cx);
        // Where a name would keep no room beside all that can be done, that goes below it.
        let title = row()
            .min_w(px(280.))
            .flex_1()
            .gap(px(8.))
            .child(mark(icon, over(gpui::white(), 0.5, color), 18., cx))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(ows_ui::MEDIUM)
                    .child(ows_ui::cut::cut(now.file.name.clone())),
            )
            .children(self.who(cx).filter(|_| !plays).map(|who| {
                div()
                    .relative()
                    .flex_none()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(paint.on_surface_variant)
                    .says(who)
                    .named(if self.follows || mine {
                        "presenter"
                    } else {
                        "presenter-elsewhere"
                    })
            }));
        let mut acts = vec![self.lighting(cx).into_any_element()];
        acts.extend(self.speaking(cx));
        if !mine && !self.follows {
            let text = cx.text("meet.present.followPresenter");
            let button = self.button(
                "follow-presenter",
                "visibility",
                text,
                true,
                cx,
                |this, _, cx| this.follow(cx),
            );
            acts.push(button.named("follow-presenter").into_any_element());
        }
        if !plays {
            let text = match now.file.kind.as_str() {
                "sheet" => "meet.present.openInSheets",
                "slide" => "meet.present.openInSlides",
                "pdf" => "meet.present.openInPdf",
                _ => "meet.present.openInDocs",
            };
            let to = place::address(&now.file.id, &now.file.kind, now.view.as_ref());
            let button = self.button(
                "open-presented",
                "open_in_new",
                cx.text(text),
                false,
                cx,
                move |_, window, cx| ows_ui::open(to.clone(), window, cx),
            );
            let button = pale(button, !opens, cx);
            let why = (!opens).then(|| cx.text("meet.present.temporaryAccessOnly"));
            let button = button.when_some(why, Button::tip);
            acts.push(button.named("open-presented").into_any_element());
        }
        if !mine && hosts {
            let text = cx.text("meet.present.takeOver");
            let button = self.button("take-over", "present_to_all", text, false, cx, {
                |this, _, cx| this.take_over(cx)
            });
            // It would be theirs to present what they cannot open.
            let button = pale(button, self.busy || !opens, cx);
            acts.push(button.named("take-over").into_any_element());
        }
        if mine || hosts {
            let text = cx.text("meet.control.stopPresenting");
            let button = self.button(
                "stop-file",
                "stop_circle",
                text,
                false,
                cx,
                |this, _, cx| {
                    this.stop(cx);
                },
            );
            let button = pale(button, self.busy, cx).named("stop-file");
            acts.push(button.into_any_element());
        }
        Some(
            row()
                .flex_none()
                .flex_wrap()
                .px(px(12.))
                .py(px(8.))
                .gap(px(8.))
                .child(title)
                .child(row().flex_wrap().gap(px(6.)).children(acts)),
        )
    }

    /// What the person may not do with the file.
    fn limits(&self, cx: &App) -> Option<Div> {
        let paint = dark(cx);
        let now = self.now()?;
        if self.plays() || self.is_mine(cx) {
            return None;
        }
        let text = match self.only_looks()? {
            "temporary" => cx.text("meet.present.temporaryAccessOnly"),
            "organization" => cx.text("meet.present.viewOnlyOrgBanner"),
            "presenter" => cx.text_with(
                "meet.present.viewOnlyPresenterBanner",
                &[("name", (&now.presenter.name).into())],
            ),
            _ => return None,
        };
        Some(
            row()
                .relative()
                .flex_none()
                .items_start()
                .px(px(12.))
                .pb(px(8.))
                .gap(px(6.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(paint.on_surface_variant)
                .child(symbol("lock").size(px(16.)).flex_none())
                .child(div().min_w_0().says(text))
                .named("view-only"),
        )
    }

    fn title_of(&self, at: usize, cx: &App) -> SharedString {
        match self.deck.get(at).and_then(Slide::title) {
            Some(title) => title.to_owned().into(),
            None => {
                let given = [("number", (at as i64 + 1).into())];
                cx.text_with("meet.present.slideNumber", &given)
            }
        }
    }

    fn heading(icon: &str, text: SharedString) -> Div {
        row()
            .gap(px(6.))
            .font_weight(ows_ui::MEDIUM)
            .child(symbol(icon).size(px(16.)))
            .says(text)
    }

    /// The slides to choose from.
    fn slides(&self, cx: &mut Context<Self>) -> Div {
        let paint = dark(cx);
        let now = self.at();
        let lines = (0..self.deck.len()).map(|at| {
            let on = now == Some(at);
            let title = self.title_of(at, cx);
            row()
                .id(("slide", at))
                .role(Role::Button)
                .aria_label(title.clone())
                .relative()
                .gap(px(8.))
                .px(px(8.))
                .py(px(6.))
                .rounded(px(8.))
                .cursor_pointer()
                .map(|line| {
                    if on {
                        line.bg(paint.primary_container)
                            .text_color(paint.on_primary_container)
                    } else {
                        line.hover(|line| line.bg(paint.surface_hover))
                    }
                })
                .child(
                    div()
                        .flex_none()
                        .w(px(20.))
                        .text_end()
                        .child((at + 1).to_string()),
                )
                .child(div().min_w_0().truncate().child(ows_ui::cut::cut(title)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(slide) = this.deck.get(at) {
                        this.turn(slide.id.clone(), this.played.is_some(), false, cx);
                    }
                }))
                .named(format!("slide {}", at + 1))
        });
        let lines: Vec<_> = lines.collect();
        column()
            .gap(px(4.))
            .child(Self::heading("slideshow", cx.text("meet.present.slides")))
            .children(lines)
    }

    fn own_notes(&self, cx: &App) -> Div {
        let paint = dark(cx);
        let notes = self.at().and_then(|at| self.deck.get(at));
        let notes = notes.map(|slide| slide.notes.trim());
        let notes = match notes.filter(|notes| !notes.is_empty()) {
            Some(notes) => notes.to_owned().into(),
            None => cx.text("meet.present.noNotes"),
        };
        column()
            .relative()
            .gap(px(8.))
            .child(Self::heading(
                "sticky_note_2",
                cx.text("meet.present.speakerNotes"),
            ))
            .child(
                row()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(paint.on_surface_variant)
                    .child(symbol("lock").size(px(14.)))
                    .says(cx.text("meet.present.speakerNotesPrivate")),
            )
            .child(div().line_height(px(22.)).says(notes))
            .named("speaker-notes")
    }

    /// What comes next in the slideshow, which only the presenter knows.
    fn next(&self, cx: &App) -> Option<Div> {
        let next = self.at()? + 1;
        self.deck.get(next)?;
        let paint = dark(cx);
        Some(
            column()
                .relative()
                .gap(px(4.))
                .child(Self::heading("co_present", cx.text("meet.present.preview")))
                .child(
                    div()
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(paint.surface_container_high)
                        .says(self.title_of(next, cx)),
                )
                .named("next-slide-title"),
        )
    }

    /// What the presenter of a deck sees beside it.
    fn side(&self, beside: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let console = self.console && self.played.is_some();
        let body = match self.aside {
            _ if console => column()
                .gap(px(16.))
                .children(self.next(cx))
                .child(self.own_notes(cx)),
            Aside::Slides => self.slides(cx),
            Aside::Notes => self.own_notes(cx),
            Aside::Nothing => return None,
        };
        let frame = div().flex_none().map(|frame| {
            if beside {
                frame.w(px(260.)).h_full()
            } else {
                frame.w_full().h(px(160.))
            }
        });
        let body = column().p(px(12.)).child(body);
        let body = div().size_full().overflow_y_scrollbar().child(body);
        Some(frame.child(body).into_any_element())
    }

    /// The way through the slides, for whoever presents them. The audience of a slideshow has less to do.
    fn foot(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let line = || {
            row()
                .flex_none()
                .flex_wrap()
                .justify_center()
                .gap(px(8.))
                .p(px(8.))
        };
        if !self.is_mine(cx) || self.deck.is_empty() {
            let alone = !self.is_mine(cx) && !self.room.read(cx).hosts();
            let lighting = alone.then(|| self.lighting(cx));
            let line = line().justify_to_end().children(lighting);
            return self.plays().then(|| line.child(self.filling(window, cx)));
        }
        let (at, of) = (self.at().unwrap_or(0), self.deck.len());
        let plays = self.played.is_some();
        let count = [
            ("current", (at as i64 + 1).into()),
            ("total", (of as i64).into()),
        ];
        let count = cx.text_with("meet.present.slideOf", &count);
        let paint = dark(cx);
        let step = |id: &'static str, icon: &str, text: &str, on: bool, cx: &mut Context<Self>| {
            let button = button(id);
            let button = filled(button, paint.surface_container_high, paint.on_surface, cx);
            let button = button
                .size(px(32.))
                .p_0()
                .rounded_full()
                .icon(glyph(icon).size(px(20.)))
                .tip(cx.text(text))
                .on_click(cx.listener(move |this, _, _, cx| this.step(on, cx)));
            let last = if on { at + 1 >= of } else { at == 0 };
            div().relative().child(pale(button, last, cx).named(id))
        };
        let back = step(
            "previous-slide",
            "chevron_left",
            "meet.present.previousSlide",
            false,
            cx,
        );
        let on = step(
            "next-slide",
            "chevron_right",
            "meet.present.nextSlide",
            true,
            cx,
        );
        let (id, icon, text) = if plays {
            ("end-show", "co_present", "meet.present.exitPlayback")
        } else {
            ("start-show", "co_present", "meet.present.play")
        };
        let play = self.button(id, icon, cx.text(text), true, cx, move |this, _, cx| {
            this.play(!plays, cx);
        });
        let mut toggles = vec![];
        if plays {
            let text = cx.text("meet.present.presenterView");
            let icon = if self.console {
                "sticky_note_2-fill"
            } else {
                "sticky_note_2"
            };
            let button = self.button(
                "presenter-view",
                icon,
                text,
                self.console,
                cx,
                |this, _, cx| {
                    this.console = !this.console;
                    cx.notify();
                },
            );
            toggles.push(button.named("presenter-view"));
        } else {
            let choices = [
                (
                    Aside::Slides,
                    "slide-list",
                    "slideshow",
                    "meet.present.slides",
                ),
                (
                    Aside::Notes,
                    "slide-notes",
                    "sticky_note_2",
                    "meet.present.speakerNotes",
                ),
            ];
            for (aside, id, icon, text) in choices {
                let on = self.aside == aside;
                let icon = match aside {
                    Aside::Notes if on => "sticky_note_2-fill",
                    _ => icon,
                };
                let button = self.button(id, icon, cx.text(text), on, cx, move |this, _, cx| {
                    this.aside = if on { Aside::Nothing } else { aside };
                    cx.notify();
                });
                toggles.push(button.named(id));
            }
        }
        let since = self.played.filter(|_| self.console);
        let since = since.map(|since| {
            let text = length(since.elapsed().as_secs() as i64);
            Self::pill("schedule", text.into(), cx).named("show-time")
        });
        Some(
            line()
                .child(back)
                .child(
                    div()
                        .relative()
                        .min_w(px(48.))
                        .text_center()
                        .says(count)
                        .named(format!("at-slide {}", at + 1)),
                )
                .child(on)
                .child(div().relative().child(play.named(id)))
                .children(toggles.into_iter().map(|it| div().relative().child(it)))
                .children(plays.then(|| self.filling(window, cx)))
                .children(since),
        )
    }
}

impl Render for Presented {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = dark(cx);
        let beside = f32::from(ows_ui::frame::inner(window).size.width) >= BESIDE;
        let page = self.page.as_ref().map(|(page, _)| page.clone());
        let page = page.map(|page| div().size_full().child(page));
        let page = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            // Until the page draws, and where it cannot, this looks as the client does.
            .text_color(cx.paint().on_surface)
            .children(page);
        let side = self.side(beside, cx);
        let middle = if beside {
            row().items_start().child(page.h_full()).children(side)
        } else {
            column().child(page).children(side)
        };
        column()
            .size_full()
            .rounded(px(8.))
            .overflow_hidden()
            .bg(paint.surface_container)
            .text_color(paint.on_surface)
            .children(self.head(cx))
            .children(self.limits(cx))
            .child(middle.flex_1().min_h_0().w_full())
            .children(self.foot(window, cx))
            .named("presented")
    }
}

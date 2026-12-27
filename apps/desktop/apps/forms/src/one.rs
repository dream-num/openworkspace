//! One form that is open: its questions, its answers and its settings for those who build it, and the form itself for
//! those who fill it in. It stands at the right of the forms, or in a window of its own. The page's is `FormWorkspace`
//! in `modules/forms/client/FormsApp.tsx`.

use crate::{
    builder::{Builder, Saving},
    draft,
    fill::Fill,
    model::{self, Definition, Mode, Read, Status},
    publish::{self, Came, Subject},
    responses::{Responses, look::accented},
    settings::Settings,
    soft::{pill, soft},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, Focusable, Hsla, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Task, Window, div, prelude::FluentBuilder, px,
};
use ows_api::{Capability, forms::AiDraft};
use ows_ui::{
    Calls, Loaded, Named, Page, Paints, Route, Words, apart,
    cards::Tone,
    kind,
    parts::{
        Worded, column, failed, held, icon_button, icon_mark, measured, row, small_button, symbol,
        toast, waiting_rows,
    },
    pieces::{star, tab},
    place::Head,
};
use serde_json::json;
use std::rc::Rc;

/// The form that its three pages work on, as the server has it. Whoever saves puts the answer here.
pub struct Held {
    pub form: Definition,
    pub can_edit: bool,
    pub can_read: bool,
    /// How many answers it has, once that is known.
    pub count: Option<usize>,
}

/// From this width on the head has room for the words of its buttons.
const LABELED: Pixels = px(840.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Questions,
    Answers,
    Settings,
}
impl Tab {
    const ALL: [(Self, &str); 3] = [
        (Self::Questions, "questions"),
        (Self::Answers, "responses"),
        (Self::Settings, "settings"),
    ];
    /// The one an address leads to, as `forms/<id>/responses`.
    fn of(route: &Route) -> Self {
        let name = route.part(2).or_else(|| route.get("tab"));
        let tab = Self::ALL.iter().find(|(_, own)| Some(*own) == name);
        tab.map_or(Self::default(), |(tab, _)| *tab)
    }
}

/// What stands under the head.
enum Shows {
    /// The form with its pages, each made when it is first seen.
    Work {
        held: Entity<Held>,
        builder: Entity<Builder>,
        answers: Option<Entity<Responses>>,
        settings: Option<Entity<Settings>>,
        _heard: [Subscription; 2],
    },
    /// The form as it is filled in.
    Fill {
        fill: Entity<Fill>,
        _heard: Subscription,
    },
}

pub struct One {
    /// Nowhere at first.
    route: Route,
    shows: Loaded<Shows>,
    tab: Tab,
    /// Whether a model can draft a form here.
    drafts: bool,
    wide: Pixels,
    focus: FocusHandle,
}

/// Whether the address leads to filling a form in, and not to the form itself.
fn fills(route: &Route) -> bool {
    route.part(0) == Some("public-forms") || route.part(2) == Some("respond")
}
/// Whether both lead to the same form as it is built, perhaps to another of its pages.
fn is_same(one: &Route, other: &Route) -> bool {
    let form = |route: &Route| {
        (
            route.part(0).map(str::to_owned),
            route.part(1).map(str::to_owned),
        )
    };
    form(one) == form(other) && !fills(one) && !fills(other)
}

impl One {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        crate::builder::keys(cx);
        cx.usable(AiDraft::ID, |this, is_there, cx| {
            this.drafts = is_there;
            cx.notify();
        });
        Self {
            route: Route::default(),
            shows: Loaded::Waiting,
            tab: Tab::default(),
            drafts: false,
            wide: Pixels::ZERO,
            focus: cx.focus_handle(),
        }
    }

    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shows = Loaded::Waiting;
        cx.notify();
        if fills(&self.route) {
            return self.fill(window, cx);
        }
        let Some(id) = self.route.part(1).map(str::to_owned) else {
            return;
        };
        let asked = self.route.clone();
        let input = json!({ "id": id });
        cx.call_in::<model::Get>(window, input, move |this, answer, window, cx| {
            if this.route != asked {
                return;
            }
            match answer {
                Ok(read) if read.mode == Mode::Respondent => this.fill(window, cx),
                Ok(read) => this.work(read, window, cx),
                Err(error) => this.shows = Loaded::Failed(error),
            }
            cx.notify();
        });
    }
    fn fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let route = self.route.clone();
        let fill = cx.new(|cx| Fill::at(route, window, cx));
        let heard = cx.observe(&fill, |_, _, cx| cx.notify());
        self.shows = Loaded::Ready(Shows::Fill {
            fill,
            _heard: heard,
        });
    }
    fn work(&mut self, read: Read, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = read.form else {
            return self.fill(window, cx);
        };
        let held = cx.new(|_| Held {
            form,
            can_edit: read.can_edit,
            can_read: read.can_read_responses,
            count: None,
        });
        let builder = cx.new(|cx| Builder::new(held.clone(), window, cx));
        let heard = [
            cx.observe(&held, |_, _, cx| cx.notify()),
            cx.observe(&builder, |_, _, cx| cx.notify()),
        ];
        self.shows = Loaded::Ready(Shows::Work {
            held,
            builder,
            answers: None,
            settings: None,
            _heard: heard,
        });
        self.count(cx);
        self.stand(Tab::of(&self.route), window, cx);
    }
    /// How many answers there are, for the tab.
    fn count(&self, cx: &mut Context<Self>) {
        let Loaded::Ready(Shows::Work { held, .. }) = &self.shows else {
            return;
        };
        let (held, of) = (held.clone(), held.read(cx));
        if !of.can_read {
            return;
        }
        let input = json!({ "formId": of.form.id });
        cx.call::<model::Summarize>(input, move |_, answer, cx| {
            if let Ok(summary) = answer {
                held.update(cx, |held, cx| {
                    held.count = Some(summary.total_responses as usize);
                    cx.notify();
                });
            }
        });
    }

    /// Goes to another of its pages, once what was typed is saved.
    fn turn(&mut self, to: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if to == Tab::Questions || self.tab == to {
            return self.stand(to, window, cx);
        }
        self.after_save(
            move |this, window, cx| this.stand(to, window, cx),
            window,
            cx,
        );
    }
    fn stand(&mut self, to: Tab, window: &mut Window, cx: &mut Context<Self>) {
        let edits = matches!(&self.shows, Loaded::Ready(Shows::Work { held, .. }) if held.read(cx).can_edit);
        let to = if to == Tab::Settings && !edits {
            Tab::Questions
        } else {
            to
        };
        self.tab = to;
        if let Loaded::Ready(Shows::Work {
            held,
            answers,
            settings,
            ..
        }) = &mut self.shows
        {
            let held = held.clone();
            match to {
                Tab::Questions => {}
                Tab::Answers => {
                    answers.get_or_insert_with(|| cx.new(|cx| Responses::new(held, window, cx)));
                }
                Tab::Settings => {
                    settings.get_or_insert_with(|| cx.new(|cx| Settings::new(held, window, cx)));
                }
            }
        }
        cx.notify();
    }
    fn after_save(
        &mut self,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Loaded::Ready(Shows::Work { builder, .. }) = &self.shows else {
            return then(self, window, cx);
        };
        if builder.read(cx).saving() == Saving::Saved {
            return then(self, window, cx);
        }
        let saved = builder.update(cx, |builder, cx| builder.save(window, cx));
        cx.spawn_in(window, async move |this, cx| {
            if saved.await {
                let _ = this.update_in(cx, then);
            }
        })
        .detach();
    }

    fn called(&self, cx: &App) -> SharedString {
        let name = match &self.shows {
            Loaded::Ready(Shows::Work { builder, .. }) => Some(builder.read(cx).called(cx)),
            Loaded::Ready(Shows::Fill { fill, .. }) => fill.read(cx).called(cx),
            _ => None,
        };
        name.unwrap_or_else(|| cx.text("forms.one"))
    }

    fn head(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let mut head = Head::of("forms", self.called(cx));
        head.route = Some(self.route.clone());
        match &self.shows {
            Loaded::Ready(Shows::Work { held, builder, .. }) => {
                let held = held.read(cx);
                let (status, can_edit) = (held.form.status.clone(), held.can_edit);
                let tone = match status {
                    Status::Published => Tone::Good,
                    Status::Closed => Tone::Bad,
                    _ => Tone::Plain,
                };
                let said = cx.text(&format!("forms.status.{}", status.word()));
                head.badges.push((said, tone));
                if can_edit && self.tab == Tab::Questions {
                    let save = match builder.read(cx).saving() {
                        Saving::Saved => "forms.builder.savedShort",
                        Saving::Dirty => "forms.builder.unsavedShort",
                        Saving::Sent => "forms.builder.savingShort",
                    };
                    head.save = Some(cx.text(save));
                }
                head.actions = self.actions(can_edit, builder, cx);
            }
            Loaded::Ready(Shows::Fill { fill, .. }) => {
                if let Some(id) = fill.read(cx).builds(cx) {
                    let to = Route::of(["forms", &id]);
                    let edit = icon_button("edit", "edit", cx.text("forms.edit"))
                        .on_click(move |_, window, cx| ows_ui::open(to.clone(), window, cx));
                    head.actions.push(edit.named("edit").into_any_element());
                }
            }
            _ => {}
        }
        head.draw(self.wide, window, cx)
    }
    fn actions(
        &self,
        can_edit: bool,
        builder: &Entity<Builder>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut actions = vec![];
        if can_edit && self.tab == Tab::Questions && self.drafts {
            let draft = icon_mark("draft", star(20.), cx.text("forms.ai.newForm")).on_click(
                cx.listener(|this, _, window, cx| {
                    this.after_save(
                        |_, window, cx| draft::ask("", false, |_, _, _, _| {}, window, cx),
                        window,
                        cx,
                    );
                }),
            );
            actions.push(draft.named("draft").into_any_element());
        }
        if can_edit && self.tab == Tab::Questions {
            let of = builder.clone();
            let theme = icon_button(
                "theme",
                "palette",
                cx.text("forms.builder.themeDrawerTitle"),
            );
            let theme =
                held(theme, builder.read(cx).shows_theme(), cx).on_click(move |_, window, cx| {
                    of.update(cx, |builder, cx| builder.turn_theme(window, cx))
                });
            actions.push(theme.named("theme").into_any_element());
        }
        if can_edit {
            let share = icon_button(
                "share",
                "person_add",
                cx.text("forms.action.shareCollaborators"),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.after_save(Self::share, window, cx);
            }));
            actions.push(share.named("share").into_any_element());
        }
        // Their words are left out where the name of the form needs the room.
        let labeled = self.wide >= LABELED;
        let words = cx.text("forms.action.smartTable");
        let mark = kind::mark("base", 16., cx);
        let table = match labeled {
            true => soft(small_button("table"), cx).child(mark).worded(words),
            false => icon_mark("table", mark, words),
        };
        let table = table.on_click(cx.listener(|this, _, window, cx| {
            this.after_save(Self::open_table, window, cx);
        }));
        actions.push(table.named("table").into_any_element());
        let words = cx.text("forms.action.preview");
        let preview = match labeled {
            true => soft(small_button("preview"), cx)
                .child(symbol("visibility").size(px(16.)))
                .worded(words),
            false => icon_button("preview", "visibility", words),
        };
        let preview = preview.on_click(
            cx.listener(|this, _, window, cx| this.after_save(Self::preview, window, cx)),
        );
        actions.push(preview.named("preview").into_any_element());
        if can_edit {
            let publish = pill(small_button("publish"));
            let publish = accented(publish, builder.read(cx).accent(), cx)
                .child(symbol("send").size(px(16.)))
                .worded(cx.text("forms.action.publish"))
                .on_click(
                    cx.listener(|this, _, window, cx| this.after_save(Self::publish, window, cx)),
                );
            actions.push(publish.named("publish").into_any_element());
        }
        actions
    }
    fn form<'a>(&self, cx: &'a App) -> Option<&'a Definition> {
        match &self.shows {
            Loaded::Ready(Shows::Work { held, .. }) => Some(&held.read(cx).form),
            _ => None,
        }
    }
    fn open_table(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = self.form(cx) {
            let to = Route::of(["file", &form.base_file_id]);
            ows_ui::open(to, window, cx);
        }
    }
    fn preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = self.form(cx) {
            let to = Route::of(["forms", &form.id, "respond"]);
            ows_ui::open(to, window, cx);
        }
    }
    /// Who else works on it is said of the file that its answers go to.
    fn share(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = self.form(cx) {
            let to = Route::of(["drive", "share", &form.base_file_id]);
            ows_ui::open(to, window, cx);
        }
    }
    fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Loaded::Ready(Shows::Work { held, .. }) = &self.shows else {
            return;
        };
        let (held, form) = (held.clone(), &held.read(cx).form);
        let subject = Subject {
            id: form.id.clone(),
            published: form.status == Status::Published,
            link: crate::link_to(form, cx),
            base: Some(form.base_file_id.clone()),
        };
        let told = move |came, window: &mut Window, cx: &mut App| {
            let form = match came {
                Came::Published(form) => {
                    publish::say_published(crate::link_to(&form, cx), window, cx);
                    form
                }
                Came::Closed(form) => {
                    toast(cx.text("forms.publish.closedNotice"), window, cx);
                    form
                }
                Came::Changed(form) => form,
            };
            held.update(cx, |held, cx| {
                held.form = form;
                cx.notify();
            });
        };
        publish::ask(subject, Rc::new(told), window, cx);
    }

    fn draw_tabs(
        &self,
        held: &Entity<Held>,
        accent: Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let paint = cx.paint();
        let held = held.read(cx);
        let (can_edit, count) = (held.can_edit, held.count.unwrap_or(0));
        let shown = Tab::ALL
            .into_iter()
            .filter(|(tab, _)| can_edit || *tab != Tab::Settings);
        let tabs: Vec<_> = shown
            .map(|(to, name)| {
                let label = cx.text(&format!("forms.tabs.{name}"));
                tab(name, label, self.tab == to, cx)
                    .px(px(18.))
                    .border_b_3()
                    .when(self.tab == to, |tab| tab.border_color(accent))
                    .on_click(cx.listener(move |this, _, window, cx| this.turn(to, window, cx)))
                    .when(to == Tab::Answers && count > 0, |tab| {
                        tab.child(
                            row()
                                .justify_center()
                                .min_w(px(20.))
                                .h(px(20.))
                                .px(px(6.))
                                .rounded_full()
                                .bg(paint.primary_container)
                                .text_color(paint.on_primary_container)
                                .text_size(px(11.))
                                .child(count.to_string()),
                        )
                    })
                    .named(format!("tab {name}"))
            })
            .collect();
        row()
            .flex_none()
            .h(px(40.))
            .justify_center()
            .gap(px(4.))
            .bg(paint.surface)
            .border_b_1()
            .border_color(paint.outline_variant)
            .children(tabs)
    }
}

impl Page for One {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        if self.route == *route {
            return;
        }
        let same = is_same(&self.route, route);
        self.route = route.clone();
        if !same {
            return self.read(window, cx);
        }
        self.turn(Tab::of(route), window, cx);
    }
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if shown {
            self.focus.focus(window, cx);
        }
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        Some(self.called(cx))
    }
    fn bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.wide = ows_ui::frame::inner(window).size.width;
        Some(self.head(window, cx))
    }
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Task<bool>> {
        match &self.shows {
            Loaded::Ready(Shows::Work { builder, .. }) => {
                if builder.read(cx).saving() == Saving::Saved {
                    return None;
                }
                Some(builder.update(cx, |builder, cx| builder.save(window, cx)))
            }
            Loaded::Ready(Shows::Fill { fill, .. }) => {
                fill.update(cx, |fill, cx| fill.leave(window, cx))
            }
            _ => None,
        }
    }
}

impl Focusable for One {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for One {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let head = (!apart::is_apart(window, cx)).then(|| self.head(window, cx));
        let content = match &self.shows {
            Loaded::Waiting => waiting_rows(6).into_any_element(),
            Loaded::Failed(problem) => {
                let again = cx.listener(|this, _, window, cx| this.read(window, cx));
                failed(problem, again, cx).into_any_element()
            }
            Loaded::Ready(Shows::Fill { fill, .. }) => fill.clone().into_any_element(),
            Loaded::Ready(Shows::Work {
                held,
                builder,
                answers,
                settings,
                ..
            }) => {
                let page = match self.tab {
                    Tab::Questions => Some(builder.clone().into_any_element()),
                    Tab::Answers => answers.clone().map(IntoElement::into_any_element),
                    Tab::Settings => settings.clone().map(IntoElement::into_any_element),
                };
                let tabs = self
                    .draw_tabs(held, builder.read(cx).accent(), cx)
                    .into_any_element();
                let page = div().flex_1().min_h_0().relative().children(page);
                let all = column().size_full().child(tabs);
                all.child(page.named("form-page")).into_any_element()
            }
        };
        let wide = |this: &mut Self, place: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            if std::mem::replace(&mut this.wide, place.width) != place.width {
                cx.notify();
            }
        };
        column()
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .bg(cx.paint().surface)
            .child(measured(wide, cx))
            .children(head)
            .child(div().flex_1().min_h_0().child(content))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_leads_to_one_of_the_pages() {
        let form = Route::of(["forms", "a"]);
        let page = |name| Route::of(["forms", "a", name]);
        assert_eq!(Tab::of(&form), Tab::Questions);
        assert_eq!(Tab::of(&page("responses")), Tab::Answers);
        assert_eq!(Tab::of(&page("settings")), Tab::Settings);
        assert!(is_same(&form, &page("responses")));
        assert!(!is_same(&form, &Route::of(["forms", "b"])));
        assert!(!is_same(&form, &page("respond")));
    }
}

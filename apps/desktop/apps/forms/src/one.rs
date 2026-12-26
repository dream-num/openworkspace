//! One form that is open: its questions, its answers and its settings for those who build it, and the form itself for
//! those who fill it in. It stands at the right of the forms, or in a window of its own. The page's is `FormWorkspace`
//! in `modules/forms/client/FormsApp.tsx`.

use crate::{
    builder::{Builder, Saving},
    fill::Fill,
    model::{self, Definition, Mode, Read, Status},
    publish::{self, Came, Subject},
    responses::Responses,
    settings::Settings,
};
use gpui::{
    AnyElement, App, AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Pixels, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, prelude::FluentBuilder,
    px,
};
use gpui_component::button::ButtonVariants;
use ows_ui::{
    Calls, Loaded, Named, Page, Paints, Route, Words, apart,
    cards::Tone,
    parts::{
        Worded, column, failed, held, icon_button, icon_mark, measured, row, small_button, symbol,
        toast, toast_with, waiting_rows,
    },
    pieces::{app_mark, tab},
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
    wide: Pixels,
    focus: FocusHandle,
}

/// Whether the address leads to filling a form in, and not to the form itself.
fn fills(route: &Route) -> bool {
    route.part(0) == Some("public-forms") || route.part(2) == Some("respond")
}

impl One {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        crate::builder::keys(cx);
        Self {
            route: Route::default(),
            shows: Loaded::Waiting,
            tab: Tab::default(),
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
        let tab = self.route.get("tab").map(str::to_owned);
        let tab = Tab::ALL
            .iter()
            .find(|(_, name)| Some(*name) == tab.as_deref());
        self.turn(tab.map_or(Tab::Questions, |(tab, _)| *tab), window, cx);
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
        let table = icon_mark(
            "table",
            app_mark("tables", 18., cx),
            cx.text("forms.action.smartTable"),
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.after_save(Self::open_table, window, cx);
        }));
        actions.push(table.named("table").into_any_element());
        let preview = icon_button("preview", "visibility", cx.text("forms.action.preview"))
            .on_click(
                cx.listener(|this, _, window, cx| this.after_save(Self::preview, window, cx)),
            );
        actions.push(preview.named("preview").into_any_element());
        if can_edit {
            let publish = small_button("publish")
                .primary()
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
        };
        let told = move |came, window: &mut Window, cx: &mut App| {
            let form = match came {
                Came::Published(form) => {
                    let link = crate::link_to(&form, cx);
                    let (said, copy) = ("forms.publish.publishedNotice", "forms.publish.copyLink");
                    let copies = move |window: &mut Window, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                        toast(cx.text("forms.action.copied"), window, cx);
                    };
                    toast_with(cx.text(said), cx.text(copy), copies, window, cx);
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

    fn draw_tabs(&self, held: &Entity<Held>, cx: &mut Context<Self>) -> impl IntoElement {
        let held = held.read(cx);
        let (can_edit, count) = (held.can_edit, held.count.unwrap_or(0));
        let shown = Tab::ALL
            .into_iter()
            .filter(|(tab, _)| can_edit || *tab != Tab::Settings);
        let tabs: Vec<_> = shown
            .map(|(to, name)| {
                let label = cx.text(&format!("forms.tabs.{name}"));
                tab(name, label, self.tab == to, cx)
                    .on_click(cx.listener(move |this, _, window, cx| this.turn(to, window, cx)))
                    .when(to == Tab::Answers && count > 0, |tab| {
                        tab.child(ows_ui::cards::state(count.to_string(), Tone::Plain, cx))
                    })
                    .named(format!("tab {name}"))
            })
            .collect();
        row()
            .flex_none()
            .h(px(40.))
            .justify_center()
            .gap(px(24.))
            .bg(cx.paint().surface)
            .border_b_1()
            .border_color(cx.paint().outline_variant)
            .children(tabs)
    }
}

impl Page for One {
    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        if self.route == *route {
            return;
        }
        let same = self.route.path == route.path && !fills(route);
        self.route = route.clone();
        if !same {
            self.read(window, cx);
        }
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
                let tabs = self.draw_tabs(held, cx).into_any_element();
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

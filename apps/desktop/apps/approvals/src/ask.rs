//! The dialog a new request is written in, after the page's `RequestModal.tsx`: the templates to choose from, then the
//! form of one with the way it will take beside it. It lies over whatever was open, which stays as it was.

use crate::{
    about::About,
    chooser::{self, Chooser},
    definition::{self, Owned, OwnedDefinitions},
    model::{Request, Template},
    paper::{self, Paper},
};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Pixels, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{WindowExt, button::ButtonVariants};
use ows_ui::{
    CallError, Calls, Loaded, Named, Paints, Sides, Words,
    parts::{
        Worded, bare, button, column, failed, field, framed, glyph, quiet, row, small_button,
        waiting,
    },
    pick::choice_field,
    said,
    written::Keeps,
};
use std::rc::Rc;

/// How wide the dialog is, and how wide while there is nothing to choose from.
const WIDE: f32 = 960.;
const SMALL: f32 = 640.;
/// What of the window's height is left around the dialog and taken by its head and its buttons.
const AROUND: f32 = 212.;

pub enum Said {
    Sent(Rc<Request>),
    /// The person wants to see the templates, to publish one.
    Templates,
}
type Told = Rc<dyn Fn(Said, &mut Window, &mut App)>;

enum At {
    /// The templates are not read, or there are none.
    Nothing,
    Choose(Entity<Chooser>),
    Write(Entity<Paper>),
}

struct Asking {
    about: Entity<About>,
    /// The project the request is for.
    project: Option<String>,
    /// The template a link names, until the templates are read.
    wanted: Option<String>,
    at: At,
    /// The business definitions this person owns, whose change is asked for here too.
    owned: Loaded<Owned>,
    told: Told,
    heard: Vec<Subscription>,
    _about: Subscription,
}

/// Opens the dialog: at the form of `template` where one is named, or the only one there is.
pub fn open(
    about: Entity<About>,
    template: Option<String>,
    project: Option<String>,
    told: impl Fn(Said, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    said::done(window, cx);
    let asking = cx.new(|cx| Asking::new(about, template, project, Rc::new(told), window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let ends = asking.update(cx, |asking, cx| asking.draw_ends(cx));
        let (width, held) = (asking.read(cx).width(cx), asking.clone());
        framed(dialog, cx.text("approvals.new.title"), width)
            .child(asking.clone())
            .footer(ends)
            .leaves(move |_, cx| !held.read(cx).is_busy(cx))
    });
}

impl Asking {
    fn new(
        about: Entity<About>,
        wanted: Option<String>,
        project: Option<String>,
        told: Told,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let heard = cx.observe_in(&about, window, |this, _, window, cx| {
            this.begin(window, cx);
            cx.notify();
        });
        let defines = wanted.is_none() && project.is_none();
        let mut this = Self {
            about,
            project,
            wanted,
            at: At::Nothing,
            owned: Loaded::Ready(Owned::default()),
            told,
            heard: vec![],
            _about: heard,
        };
        this.begin(window, cx);
        if defines {
            this.read_owned(cx);
        }
        this
    }
    /// Goes to the form or to the choice, once the templates are read.
    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let published = self.about.read(cx).published();
        if !matches!(self.at, At::Nothing) || published.is_empty() {
            return;
        }
        let wanted = self.wanted.take();
        let only = self.project.is_some() || published.len() == 1;
        let one = published
            .iter()
            .find(|one| Some(&one.id) == wanted.as_ref())
            .or(published.first().filter(|_| only));
        match one.cloned() {
            Some(template) => self.write(template, window, cx),
            None => self.choose(window, cx),
        }
    }
    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chooser = cx.new(|cx| Chooser::new(self.about.clone(), window, cx));
        let heard = cx.subscribe_in(&chooser, window, |this, _, said, window, cx| {
            let chooser::Chosen(template) = said;
            this.write((**template).clone(), window, cx);
        });
        (self.at, self.heard) = (At::Choose(chooser), vec![heard]);
        cx.notify();
    }
    fn write(&mut self, template: Template, window: &mut Window, cx: &mut Context<Self>) {
        let (about, project) = (self.about.clone(), self.project.clone());
        let paper = cx.new(|cx| match project {
            Some(project) => Paper::of_project(template, project, about, window, cx),
            None => Paper::new(template, about, window, cx),
        });
        let heard = cx.subscribe_in(&paper, window, |this, _, said, window, cx| {
            window.close_dialog(cx);
            if let paper::Said::Sent(request) = said {
                let (told, request) = (this.told.clone(), request.clone());
                window.defer(cx, move |window, cx| told(Said::Sent(request), window, cx));
            }
        });
        let seen = cx.observe(&paper, |_, _, cx| cx.notify());
        (self.at, self.heard) = (At::Write(paper), vec![heard, seen]);
        cx.notify();
    }
    fn is_busy(&self, cx: &App) -> bool {
        matches!(&self.at, At::Write(paper) if paper.read(cx).is_busy())
    }
    fn width(&self, cx: &App) -> f32 {
        if self.about.read(cx).published().is_empty() {
            SMALL
        } else {
            WIDE
        }
    }

    fn read_owned(&mut self, cx: &mut Context<Self>) {
        cx.call::<OwnedDefinitions>(serde_json::json!({}), |this, answer, cx| {
            // Where the organization does not use definitions there is nothing to offer, and nothing failed.
            let absent = matches!(&answer, Err(CallError::Refused(refused))
                if ["not_found", "not_enabled", "forbidden"].contains(&refused.code.as_str()));
            this.owned = match answer {
                _ if absent => Loaded::Ready(Owned::default()),
                Ok(owned) => Loaded::Ready(owned),
                Err(error) => Loaded::Failed(error),
            };
            cx.notify();
        });
    }
    fn draw_owned(&self, cx: &mut Context<Self>) -> Option<Div> {
        let paint = cx.paint();
        match &self.owned {
            Loaded::Failed(_) => {
                let again = small_button("definitions-again")
                    .ghost()
                    .text_color(paint.primary)
                    .worded(cx.text("approvals.definition.retry"))
                    .on_click(cx.listener(|this, _, _, cx| this.read_owned(cx)));
                let words = div()
                    .text_color(paint.error)
                    .says(cx.text("approvals.definition.failed"));
                let again = again.named("definitions-again");
                Some(row().gap(px(6.)).child(words).child(again))
            }
            Loaded::Ready(owned) if !owned.types.is_empty() => {
                let owned = owned.clone();
                let change = button("change-definition")
                    .ghost()
                    .text_color(paint.primary)
                    .icon(glyph("label"))
                    .label(cx.text("approvals.definition.title"))
                    .on_click(move |_, window, cx| {
                        let owned = owned.clone();
                        window.close_dialog(cx);
                        window.defer(cx, move |window, cx| definition::ask(owned, window, cx));
                    });
                Some(row().child(change.named("change-definition")))
            }
            _ => None,
        }
    }

    /// Which template the request is made from, and the way back to all of them.
    fn draw_template(&self, cx: &mut Context<Self>) -> Div {
        let At::Write(paper) = &self.at else {
            return div();
        };
        let chosen = paper.read(cx).template().unwrap_or_default();
        let published = self.about.read(cx).published();
        let several = published.len() > 1;
        let names = published
            .iter()
            .map(|one| (one.id.clone(), SharedString::from(one.title(cx))));
        let (names, this) = (names.collect(), cx.entity());
        let list = choice_field("request-template", &chosen, names, move |id, window, cx| {
            this.update(cx, |this, cx| {
                let published = this.about.read(cx).published();
                if let Some(template) = published.into_iter().find(|one| one.id == id) {
                    this.write(template, window, cx);
                }
            });
        });
        let browse = (several && self.project.is_none()).then(|| {
            button("browse-templates")
                .ghost()
                .text_color(cx.paint().primary)
                .label(cx.text("approvals.chooser.browse"))
                .on_click(cx.listener(|this, _, window, cx| this.choose(window, cx)))
                .named("browse-templates")
        });
        row()
            .items_end()
            .gap(px(10.))
            .child(
                field(cx.text("approvals.new.template"), list, cx)
                    .flex_1()
                    .min_w_0(),
            )
            .children(browse)
    }
    /// What stands where there is no template to begin with.
    fn draw_nothing(&self, cx: &mut Context<Self>) -> AnyElement {
        let about = self.about.read(cx);
        match &about.templates {
            Loaded::Waiting => div().h(px(48.)).child(waiting(cx)).into_any_element(),
            Loaded::Failed(error) => {
                let again =
                    cx.listener(|this, _, _, cx| this.about.update(cx, |about, cx| about.read(cx)));
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(_) => {
                let words = if about.manages(cx) {
                    "approvals.new.noTemplates"
                } else {
                    "approvals.new.askAdmin"
                };
                let words = quiet(cx.text(words), cx).text_size(px(13.));
                words.line_height(px(20.)).into_any_element()
            }
        }
    }
    fn draw_ends(&mut self, cx: &mut Context<Self>) -> Div {
        let ends = row().w_full().justify_to_end().gap(px(10.));
        if let At::Write(paper) = &self.at {
            return paper.update(cx, |paper, cx| paper.draw_ends(ends, cx));
        }
        let about = self.about.read(cx);
        let none = about.templates.ready().is_some() && about.published().is_empty();
        let (none, manages) = (none, about.manages(cx));
        let word = if none && !manages {
            "approvals.action.close"
        } else {
            "approvals.action.cancel"
        };
        let leave = bare(button("cancel-paper"), cx)
            .label(cx.text(word))
            .on_click(|_, window, cx| window.close_dialog(cx))
            .named("cancel-paper");
        let go = (none && manages).then(|| {
            button("go-templates")
                .primary()
                .label(cx.text("approvals.new.openTemplates"))
                .on_click(cx.listener(|this, _, window, cx| {
                    let told = this.told.clone();
                    window.close_dialog(cx);
                    window.defer(cx, move |window, cx| told(Said::Templates, window, cx));
                }))
                .named("go-templates")
        });
        ends.child(leave).children(go)
    }
    /// How high what scrolls may be, so that the head and the buttons stay in sight.
    fn most(&self, owned: bool, window: &Window) -> Pixels {
        let height = ows_ui::frame::inner(window).size.height;
        height - px(AROUND + if owned { 48. } else { 0. })
    }
}

impl Render for Asking {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owned = self.draw_owned(cx);
        let most = self.most(owned.is_some(), window);
        let top = self.draw_template(cx);
        let body = match &self.at {
            At::Nothing => self.draw_nothing(cx),
            At::Choose(chooser) => chooser.clone().into_any_element(),
            At::Write(paper) => paper
                .update(cx, |paper, cx| paper.draw_new(top, most, window, cx))
                .into_any_element(),
        };
        column().gap(px(12.)).children(owned).child(body)
    }
}

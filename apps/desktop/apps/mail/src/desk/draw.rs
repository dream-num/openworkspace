//! The pieces the widget is drawn with, and its three small sizes. The measures are those of the page's
//! `inbox-widget.css`.

use super::{ACTS, Inbox, letter::Letter};
use crate::told;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, Hsla, IntoElement, Role, SharedString,
    Window, div, prelude::*, px,
};
use ows_ui::{
    MEDIUM, Named, Paints, Route, Sides, When, Words,
    desk::{figure_beside, head, icon_act, note, says, shaded, text, title, u},
    open,
    parts::{avatar, column, row, symbol},
    tip::Tip,
    who::Knows,
};
use std::rc::Rc;

/// The time today, and the date otherwise.
pub fn when(at: i64, cx: &App) -> SharedString {
    let clock = cx.clock();
    if clock.at(at).date() == clock.now().date() {
        clock.time(at).into()
    } else {
        clock.date(at).into()
    }
}
pub fn subject_with(id: &str, letter: &Letter, cx: &App) -> SharedString {
    cx.text_with(id, &[("subject", (&*letter.subject).into())])
}
/// That a mail was not read. The page has the app's red a little brighter than the kit.
pub fn mark(color: Hsla) -> Hsla {
    shaded(color, |light, chroma| {
        (light.clamp(0.56, 0.64), chroma.min(0.17))
    })
}
/// The face of whoever wrote. Most of them are nobody of the workspace: they have the first letter of their name, which
/// the page draws equally small in a face of any size. Their card opens under the pointer; nobody is behind a sample.
pub fn face(letter: &Letter, size: f32, window: &Window, cx: &App) -> AnyElement {
    let shown = draw_face(letter, size, window, cx);
    if letter.mailbox.is_none() {
        return shown;
    }
    let place = div().relative().flex_none().child(shown);
    place.knows(told::card(&letter.from)).into_any_element()
}
fn draw_face(letter: &Letter, size: f32, window: &Window, cx: &App) -> AnyElement {
    if letter.picture.is_some() {
        let scale = window.rem_size() / px(16.);
        let face = avatar(letter.from.clone(), letter.picture.clone(), size * scale);
        return face.on_card(scale).into_any_element();
    }
    let (paint, first) = (cx.paint(), letter.from.trim().chars().next().unwrap_or('?'));
    row()
        .flex_none()
        .justify_center()
        .size(u(size))
        .rounded(u(6.))
        .bg(paint.primary_container)
        .text_color(paint.on_primary_container)
        .text_size(u(11.))
        .line_height(u(11.))
        .font_weight(FontWeight::BOLD)
        .child(first.to_uppercase().to_string())
        .into_any_element()
}
/// Opens a mail in Mail. The samples lead nowhere.
pub fn opens(route: Option<Route>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| {
        if let Some(route) = &route {
            cx.stop_propagation();
            open(route.clone(), window, cx);
        }
    }
}

impl Inbox {
    /// What can be done with a mail, as icons side by side. `at` tells several mails apart.
    pub fn icons(
        &self,
        letter: &Rc<Letter>,
        at: usize,
        answers: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let tints = self.frame.tints(cx);
        let name = |id: &str| match at {
            0 => id.to_owned(),
            _ => format!("{id}-{at}"),
        };
        let reply = (answers && letter.answerable()).then(|| {
            let label = cx.text_with("mail.desk.to", &[("name", (&letter.from).into())]);
            let begun = letter.clone();
            icon_act(
                name("mail-desk-reply"),
                symbol("reply").size(u(18.)),
                (label, cx.text("mail.web.reply")),
                false,
                (tints.soft, tints.press, tints.soft),
                cx.listener(move |view, _, _, cx| view.begin(&begun, cx)),
            )
        });
        let acts = ACTS.into_iter().filter(|(act, ..)| letter.may(*act));
        let acts: Vec<_> = acts
            .map(|(act, id, icon, short, label)| {
                let letter = letter.clone();
                icon_act(
                    name(id),
                    symbol(icon).size(u(18.)),
                    (subject_with(label, &letter, cx), cx.text(short)),
                    self.busy.is_some(),
                    (tints.soft, tints.press, tints.soft),
                    cx.listener(move |view, _, window, cx| view.put(act, &letter, window, cx)),
                )
            })
            .collect();
        row().flex_none().children(reply).children(acts)
    }

    /// How many wait, and who wrote last.
    pub fn icon(&self, first: &Rc<Letter>, cx: &App) -> AnyElement {
        let (tints, compact) = (self.frame.tints(cx), self.frame.compact);
        let number = ows_ui::money::number(self.unread as f64, 0);
        let sender = first.from.split('@').next().unwrap_or_default().to_owned();
        let label = cx.text_with(
            "mail.desk.latest",
            &[
                ("name", (&first.from).into()),
                ("subject", (&*first.subject).into()),
                ("count", self.unread.into()),
            ],
        );
        let sender = (!compact).then(|| note(sender, 1, &tints));
        let words = column()
            .min_w_0()
            .max_w(u(84.))
            .child(head(cx.text("mail.desk.new")))
            .children(sender);
        div()
            .id("mail-desk-open")
            .role(Role::Link)
            .aria_label(label)
            .relative()
            .flex()
            .when(compact, |link| link.flex_col().gap(u(4.)))
            .when(!compact, |link| link.gap(u(14.)))
            .items_center()
            .justify_center()
            .flex_1()
            .min_h_0()
            .m(u(-10.))
            .rounded(u(12.))
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(move |link| link.bg(tints.fill))
            .on_click(opens(first.route()))
            .child(figure_beside(number, self.frame.width / 2., &self.frame).font_weight(MEDIUM))
            .child(words)
            .named("mail-desk-open")
            .into_any_element()
    }

    /// Who wrote, and when.
    pub fn from(&self, letter: &Letter, window: &Window, cx: &App) -> Div {
        let tints = self.frame.tints(cx);
        let face = (!self.frame.compact).then(|| face(letter, 24., window, cx));
        row()
            .flex_none()
            .min_w_0()
            .min_h(u(24.))
            .gap(u(8.))
            .children(face)
            .child(note(letter.from.clone(), 1, &tints).flex_1())
            .child(note(when(letter.at, cx), 1, &tints).flex_none())
    }

    /// The newest one, and what can be done with it.
    pub fn small(&self, first: &Rc<Letter>, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (tints, compact) = (self.frame.tints(cx), self.frame.compact);
        let hint = subject_with("mail.desk.open", first, cx);
        let label = hint.clone();
        let title = title(
            first.subject.clone(),
            if compact { 3 } else { 1 },
            &self.frame,
        )
        .id("mail-desk-open")
        .role(Role::Link)
        .aria_label(label)
        .relative()
        .mt(u(8.))
        .flex_none()
        .cursor_pointer()
        .tab_index(0)
        .hover(|title| title.underline())
        .focus_visible(move |title| title.rounded(u(4.)).bg(tints.fill))
        .tip(hint)
        .on_click(opens(first.route()))
        .named("mail-desk-open");
        let preview = (!compact).then(|| {
            text(spaced(&first.preview), 2, &tints)
                .mt(u(2.))
                .flex_none()
        });
        let count = (self.unread > 0 && !compact).then(|| {
            let words = cx.text_with("mail.desk.unread", &[("count", self.unread.into())]);
            let route = (!self.frame.sample).then(|| Route::of(["mail"]));
            let said = words.clone();
            note(words, 1, &tints)
                .text_color(tints.on)
                .id("mail-desk-all")
                .role(Role::Link)
                .aria_label(said)
                .relative()
                .flex_none()
                .cursor_pointer()
                .tab_index(0)
                .hover(|count| count.underline())
                .focus_visible(move |count| count.rounded(u(4.)).bg(tints.fill))
                .on_click(opens(route))
                .named("mail-desk-all")
        });
        let foot = row()
            .flex_none()
            .min_h(u(40.))
            .gap(u(12.))
            .mt_auto()
            .mb(u(-8.))
            .children(count)
            .child(self.icons(first, 0, true, cx).ms_auto().me(u(-10.)));
        column()
            .flex_1()
            .min_h_0()
            .child(self.from(first, window, cx))
            .child(title)
            .children(preview)
            .child(foot)
            .into_any_element()
    }

    /// The first few side by side, divided by a line.
    pub fn cards(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let compact = self.frame.compact;
        let (count, gap) = if compact { (2, 28.) } else { (3, 40.) };
        let letters = self.in_line().into_iter().take(count).enumerate();
        let cards: Vec<_> = letters
            .map(|(at, letter)| self.card(at, &letter, gap, window, cx))
            .collect();
        // Each has its place, also where there are fewer.
        let rest = (cards.len()..count).map(|_| div().flex_1().min_w_0());
        let rest: Vec<_> = rest.collect();
        div()
            .along()
            .flex_1()
            .min_h_0()
            .gap(u(gap))
            .children(cards)
            .children(rest)
            .into_any_element()
    }
    fn card(
        &self,
        at: usize,
        letter: &Rc<Letter>,
        gap: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (tints, compact) = (self.frame.tints(cx), self.frame.compact);
        let group = SharedString::from(format!("mail-card-{at}"));
        let label = cx.text_with(
            "mail.desk.latest",
            &[
                ("name", (&letter.from).into()),
                ("subject", (&*letter.subject).into()),
                ("count", 0_i64.into()),
            ],
        );
        let hint = subject_with("mail.desk.open", letter, cx);
        let focus = window.use_keyed_state(group.clone(), cx, |_, cx| cx.focus_handle());
        let focus = focus.read(cx).clone();
        let within = focus.contains_focused(window, cx);
        // The mail is opened by its whole place, under what can be done with it.
        let under = div()
            .id(("mail-desk-card", at))
            .role(Role::Link)
            .aria_label(label)
            .absolute()
            .top(u(-6.))
            .bottom(u(-6.))
            .starts_at(u(-8.))
            .ends_at(u(-8.))
            .rounded(u(12.))
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(move |under| under.bg(tints.fill))
            .tip(hint)
            .on_click(opens(letter.route()))
            .named(format!("mail-desk-card-{at}"));
        let line = (at > 0).then(|| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .starts_at(u(-gap / 2.))
                .w(px(1.))
                .bg(tints.line)
        });
        let subject = says(
            letter.subject.clone(),
            if compact { 2 } else { 1 },
            14.,
            20.,
        )
        // Only what has an id knows that the pointer is on its card.
        .id(("mail-desk-subject", at))
        .flex_none()
        .mt(u(8.))
        .mb(u(2.))
        .when(letter.unread, |subject| subject.font_weight(MEDIUM))
        .group_hover(group.clone(), |subject| subject.underline());
        let preview = text(spaced(&letter.preview), if compact { 2 } else { 3 }, &tints);
        let icons = self
            .icons(letter, at, false, cx)
            .mt_auto()
            .mb(u(-8.))
            .ms(u(-10.))
            .when(!within, |icons| {
                icons
                    .opacity(0.)
                    .group_hover(group.clone(), |icons| icons.opacity(1.))
            });
        column()
            .group(group)
            .track_focus(&focus)
            .relative()
            .flex_1()
            .min_w_0()
            .children(line)
            .child(under)
            .child(self.from(letter, window, cx))
            .child(subject)
            .child(preview.flex_none())
            .child(icons)
    }
}
/// Words in one run, as the page draws a text that has lines of its own.
pub fn spaced(text: &str) -> SharedString {
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ").into()
}

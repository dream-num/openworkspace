//! What is said, over the foot of the stage: as it was spoken, or in the language the person reads, with the words that
//! were spoken one press away.

use super::{
    room::translated::name_of,
    stage::{Stage, badge},
};
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::*, px,
};
use ows_calls::contract::Caption;
use ows_ui::{
    Named, Sides, Words,
    palette::Paint,
    parts::{column, row, symbol},
    people,
    who::{self, Card},
};

/// How many letters of the Latin alphabet a line of the band holds; one of Chinese takes the room of two.
const LINE: usize = 56;

impl Stage {
    pub(super) fn captions(&self, paint: &Paint, cx: &mut Context<Self>) -> Option<Div> {
        let room = self.room.read(cx);
        let lines: Vec<_> = room.captions.lines().cloned().collect();
        let known = room.translation.as_ref();
        let hears = known.is_some_and(|it| it.interpretation);
        let language = known.and_then(|it| it.language.clone());
        if !(room.captions_on && !lines.is_empty() || hears) {
            return None;
        }
        let language = language.map(|tag| {
            let given = [("language", name_of(&tag).into())];
            let text = cx.text_with("meet.translation.activeChip", &given);
            Self::state("language", text)
        });
        let hears = hears.then(|| {
            Self::state("volume_up", cx.text("meet.translation.machineBadge")).named("interpreted")
        });
        let head = (language.is_some() || hears.is_some()).then(|| {
            row()
                .flex_wrap()
                .gap(px(8.))
                .children(language.map(|chip| chip.named("caption-language-now")))
                .children(hears)
        });
        // As many of the last ones as stand there whole, a line of words each: a half of one says nothing.
        let short = |line: &&Caption| {
            let said = line.translation.as_ref().map_or(&line.text, |it| &it.text);
            let wide = |letter: char| if letter > '\u{2e80}' { 2 } else { 1 };
            line.translation.is_none() && said.chars().map(wide).sum::<usize>() <= LINE
        };
        let whole = lines.iter().rev().take(2).filter(short).count();
        let from = lines.len().saturating_sub(whole.max(1));
        let lines = lines[from..].iter();
        let lines: Vec<_> = lines.map(|line| self.line(line, paint, cx)).collect();
        Some(
            row().w_full().pb(px(12.)).justify_center().child(
                column()
                    .w_full()
                    .max_w(px(616.))
                    .mx(px(16.))
                    .p(px(12.))
                    .gap(px(8.))
                    .rounded(px(8.))
                    .bg(gpui::black().opacity(0.72))
                    .text_color(gpui::white())
                    .children(head)
                    .children(lines)
                    .named("captions"),
            ),
        )
    }

    fn state(icon: &str, text: SharedString) -> Div {
        row()
            .relative()
            .h(px(24.))
            .px(px(8.))
            .gap(px(4.))
            .rounded(px(4.))
            .bg(gpui::white().opacity(0.16))
            .text_size(px(12.))
            .child(symbol(icon).size(px(16.)))
            .says(text)
    }

    fn line(&self, line: &Caption, paint: &Paint, cx: &mut Context<Self>) -> AnyElement {
        let room = self.room.read(cx);
        let person = room.people().find(|person| person.id == line.participant);
        let name = person.map_or_else(
            || cx.text("meet.captions.unknown"),
            |person| Self::name(room, person, cx),
        );
        let face = person.map(|person| {
            let user = &person.user;
            let card = Card::person(&user.id, &user.name).picture(user.picture.clone());
            let face = match &person.agent {
                Some(agent) => {
                    let own = agent.face.as_ref().map(|face| people::Face {
                        shape: face.shape.clone(),
                        color: face.color.clone(),
                        eyes: face.eyes.clone(),
                    });
                    people::agent(&agent.of, name.clone(), own, "idle", 40.)
                        .still()
                        .into_any_element()
                }
                None => {
                    let face = card.face(40., cx);
                    let id = SharedString::from(format!("who {}", line.id));
                    who::known(id, card, face).into_any_element()
                }
            };
            div().flex_none().child(face)
        });
        let said = line.translation.as_ref().map_or(&line.text, |it| &it.text);
        let shows = self.originals.contains(&line.id);
        let original = line.translation.is_some().then(|| {
            let id = line.id.clone();
            let text = cx.text(if shows {
                "meet.translation.hideOriginal"
            } else {
                "meet.translation.showOriginal"
            });
            let press = div()
                .id(SharedString::from(format!("original {id}")))
                .role(Role::Button)
                .aria_label(text.clone())
                .relative()
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(gpui::white().opacity(0.8))
                .hover(|it| it.underline())
                .says(text)
                .on_click(cx.listener(move |stage, _, _, cx| {
                    if !stage.originals.remove(&id) {
                        stage.originals.insert(id.clone());
                    }
                    cx.notify();
                }))
                .named("caption-original");
            let spoken = shows.then(|| {
                div()
                    .text_size(px(14.))
                    .text_color(gpui::white().opacity(0.8))
                    .says(line.text.clone())
            });
            column()
                .gap(px(2.))
                .child(row().child(press))
                .children(spoken)
        });
        row()
            .items_start()
            .gap(px(12.))
            .children(face)
            .child(
                column()
                    .min_w_0()
                    .child(
                        row()
                            .gap(px(6.))
                            .font_weight(ows_ui::MEDIUM)
                            .says(name)
                            .when(line.by_agent, |name| {
                                name.child(badge(cx.text("meet.agent.mark"), paint))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(22.))
                            .says(said.clone()),
                    )
                    .children(original),
            )
            .into_any_element()
    }
}

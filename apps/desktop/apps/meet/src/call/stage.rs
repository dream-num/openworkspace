//! The stage of a call: a tile for each person and each screen, as a grid or with one of them large, and over it the
//! captions and the reactions (docs/ui/meet.md, "The stage and the bar").

use super::{
    look::dark,
    picture::{Manner, Picture},
    present::Presented,
    room::{RISES, Rising, Room},
    tiles::{self, GAP},
};
use crate::page::names::{agent_of, said};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Div, Entity, Hsla, Render, Role,
    SharedString, Size, Window, div, prelude::*, px, size,
};
use ows_api::rtc::call_get::{Agent, Participant};
use ows_calls::{contract::Source, engine::Track, session::Problem};
use ows_ui::{
    Named, Sides, Words,
    look::{hsla, over},
    palette::{AVATARS, Paint},
    parts::{Pressed, column, measured, row, symbol},
    people::{self, Owner},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// The strip beside a large tile, or under it where the stage is narrow.
const STRIP: f32 = 0.25;
const NARROW: f32 = 560.;
const FLOATING: (f32, f32) = (234., 132.);
/// How much the captions take under the tiles, and from which height of the window on they do.
const UNDER: f32 = 112.;
/// What they need more while they are translated or spoken in another language.
const MARKS: f32 = 32.;
const TALL: f32 = 560.;

/// How round a tile is, with the picture in it.
const CORNER: f32 = 8.;

/// How a shared screen stands in its tile.
const PAGE: Manner = Manner {
    mirrored: false,
    whole: true,
    corner: CORNER,
};

/// Whose tile, and what it shows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Tile {
    Person(String),
    /// A shared screen, by whose it is.
    Screen(String),
    /// The file that is presented.
    File,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    Auto,
    Grid,
    Speaker,
    Filmstrip,
    Spotlight,
}

impl Layout {
    fn follows_speaker(self) -> bool {
        matches!(self, Self::Speaker | Self::Filmstrip | Self::Spotlight)
    }
}

pub struct Stage {
    pub(super) room: Entity<Room>,
    layout: Layout,
    presentation_layout: Layout,
    /// Whoever the person made large themselves.
    pinned: Option<String>,
    pictures: HashMap<Tile, (String, Entity<Picture>)>,
    size: Size<f32>,
    /// The translated captions whose original words are shown under them.
    pub(super) originals: HashSet<String>,
    /// The file that is presented, which takes the large place.
    file: Option<Entity<Presented>>,
}

/// What somebody in the call is called.
pub(super) fn called(person: &Participant, cx: &App) -> SharedString {
    let name = &person.user.name;
    let agent = person.agent.as_ref();
    match agent.and_then(|agent| agent.for_name.as_ref()) {
        Some(owner) if !name.contains(owner.as_str()) => agent_of(name, owner, cx),
        _ => said(name, cx),
    }
}

/// For whom an agent in the call speaks.
pub(super) fn owner_of(agent: &Agent) -> Owner {
    if agent.organization_agent == Some(true) {
        return Owner::Organization;
    }
    let name = agent.for_name.clone().unwrap_or_default();
    Owner::person(&agent.of, name).with(agent.owner_picture.clone(), agent.owner_state.clone())
}

impl Stage {
    pub fn new(room: Entity<Room>, cx: &mut Context<Self>) -> Self {
        cx.observe(&room, |stage, room, cx| {
            if let Some(id) = &stage.pinned
                && !room.read(cx).people().any(|person| person.id == *id)
            {
                stage.pinned = None;
            }
            cx.notify();
        })
        .detach();
        Self {
            room,
            layout: Layout::Auto,
            presentation_layout: Layout::Speaker,
            pinned: None,
            pictures: HashMap::new(),
            size: size(960., 600.),
            originals: HashSet::new(),
            file: None,
        }
    }

    pub(super) fn set_file(&mut self, file: Option<Entity<Presented>>, cx: &mut Context<Self>) {
        self.file = file;
        cx.notify();
    }

    /// Keeps a picture for each track there is now, and drops those of the others: whoever stops watching a track no
    /// longer has it decoded.
    fn keep(&mut self, cx: &mut Context<Self>) {
        let room = self.room.read(cx);
        let mut wanted: Vec<(Tile, Arc<dyn Track>, Manner)> = vec![];
        let camera = |mirrored| Manner {
            mirrored,
            whole: false,
            corner: CORNER,
        };
        for remote in &room.media.remote {
            let (Some(track), who) = (&remote.track, remote.producer.participant.clone()) else {
                continue;
            };
            match remote.producer.source {
                Source::Camera if !remote.producer.paused => {
                    wanted.push((Tile::Person(who), track.clone(), camera(false)));
                }
                Source::Screen => wanted.push((Tile::Screen(who), track.clone(), PAGE)),
                _ => {}
            }
        }
        if let Some(track) = room.own_camera() {
            let you = Tile::Person(room.you().to_owned());
            wanted.push((you, track.clone(), camera(true)));
        }
        if let Some(track) = room.own.tracks.get(&Source::Screen) {
            let you = Tile::Screen(room.you().to_owned());
            wanted.push((you, track.clone(), PAGE));
        }
        self.pictures
            .retain(|tile, _| wanted.iter().any(|(known, ..)| known == tile));
        for (tile, track, manner) in wanted {
            let id = track.id();
            if self
                .pictures
                .get(&tile)
                .is_none_or(|(known, _)| *known != id)
            {
                let picture = cx.new(|cx| Picture::new(&track, manner, cx));
                self.pictures.insert(tile, (id, picture));
            }
        }
    }

    pub(super) fn presenting(&self, room: &Room) -> bool {
        self.file.is_some()
            || room.own.tracks.contains_key(&Source::Screen)
            || room
                .media
                .remote
                .iter()
                .any(|entry| entry.producer.source == Source::Screen)
    }

    pub(super) fn visual(&self, room: &Room) -> bool {
        self.presenting(room)
            || room.own_camera().is_some()
            || room.media.remote.iter().any(|entry| {
                entry.producer.source == Source::Camera
                    && entry.track.is_some()
                    && !entry.producer.paused
            })
    }

    pub(super) fn selected_layout(&self, presenting: bool) -> Option<Layout> {
        if presenting {
            return Some(self.presentation_layout);
        }
        (self.pinned.is_none() || self.layout.follows_speaker()).then_some(self.layout)
    }

    pub(super) fn arrange(&mut self, layout: Layout, presenting: bool, cx: &mut Context<Self>) {
        if presenting {
            self.presentation_layout = layout;
        } else {
            self.layout = layout;
            if !layout.follows_speaker() {
                self.pinned = None;
            }
        }
        cx.notify();
    }

    fn pin(&mut self, participant: &str, cx: &mut Context<Self>) {
        let again = self.pinned.as_deref() == Some(participant);
        self.pinned = (!again).then(|| participant.to_owned());
        cx.notify();
    }

    pub(super) fn name(room: &Room, person: &Participant, cx: &App) -> SharedString {
        if person.id == room.you() {
            return cx.text("meet.call.you");
        }
        called(person, cx)
    }

    /// Why there is no picture where there should be one.
    fn missing(room: &Room, participant: &str, source: Source) -> Option<&'static str> {
        let mut remote = room.media.remote.iter();
        let one = remote.find(|it| {
            it.producer.participant == participant
                && it.producer.source == source
                && !it.producer.paused
        })?;
        Some(match one.problem? {
            Problem::UnsupportedCodec => "meet.tile.unsupported",
            Problem::Limit => "meet.tile.limit",
            Problem::Failed => "meet.tile.failed",
        })
    }

    fn person(
        &self,
        id: &str,
        (width, height): (f32, f32),
        paint: &Paint,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let room = self.room.read(cx);
        let person = room.people().find(|person| person.id == id)?;
        let tile = Tile::Person(id.to_owned());
        let picture = self.pictures.get(&tile).map(|(_, picture)| picture.clone());
        let picture = picture.filter(|picture| picture.read(cx).shows());
        let speaks = room.speaking.contains(id);
        let name = Self::name(room, person, cx);
        let audio = !self.visual(room);
        let muted = room.talks(id) != Some(true);
        let connected = person.endpoints.iter().any(|it| it.state != "reconnecting");
        let lost = !person.endpoints.is_empty() && !connected;
        let why = if lost {
            Some("meet.tile.reconnecting")
        } else {
            Self::missing(room, id, Source::Camera)
        };
        let hand = person.hand.is_some();
        let state = room.agents.get(id).map_or("idle", String::as_str);
        let face = if audio {
            (height - 44.).min(width - 12.).clamp(20., 88.)
        } else {
            (width.min(height) * 0.42).clamp(32., 160.)
        };
        let face = match &person.agent {
            Some(agent) => {
                let own = agent.face.as_ref().map(|face| people::Face {
                    shape: face.shape.clone(),
                    color: face.color.clone(),
                    eyes: face.eyes.clone(),
                });
                let picture = people::agent(&agent.of, name.clone(), own, drawn_state(state), face);
                let holds = lost || matches!(state, "held" | "blocked");
                let picture = if holds { picture.still() } else { picture };
                // A large tile shows the agent alone. Its name says whose it is.
                picture.owned((face <= 40.).then(|| owner_of(agent)))
            }
            None => {
                let user = &person.user;
                people::person(&user.id, user.name.clone(), user.picture.clone(), face, cx).plain()
            }
        };
        let agent = person.agent.as_ref().map(|_| agent_text(state));
        let can_pin = !audio && !self.presenting(room) && room.people().nth(1).is_some();
        let pinned = can_pin && self.pinned.as_deref() == Some(id);
        let pin = if pinned {
            "meet.layout.unpin"
        } else {
            "meet.layout.pin"
        };
        let label = [
            Some(if can_pin {
                cx.text_with(pin, &[("name", name.to_string().into())])
            } else {
                name.clone()
            }),
            Some(cx.text(if muted {
                "meet.call.micOff"
            } else {
                "meet.call.micOn"
            })),
            speaks.then(|| cx.text("meet.tile.speaking")),
            hand.then(|| cx.text("meet.call.handRaised")),
        ];
        let label = label.into_iter().flatten().collect::<Vec<_>>().join(", ");
        let shows = picture.is_some();
        // Without a picture the tile takes a little of the color the person has everywhere.
        let ground = if audio {
            gpui::transparent_black()
        } else {
            over(color_of(&person.user.id), 0.16, paint.surface_container)
        };
        let badge = if audio {
            row()
                .absolute()
                .bottom(px(4.))
                .w_full()
                .justify_center()
                .gap(px(5.))
                .text_size(px(14.))
                .text_color(paint.on_surface)
        } else {
            label_of(width)
        };
        let mic = if muted { "mic_off-fill" } else { "mic-fill" };
        let status = if muted { "muted" } else { "unmuted" };
        let tile = div().id(SharedString::from(format!("tile {id}")));
        let label = SharedString::from(label);
        let tile = if can_pin {
            let whose = id.to_owned();
            tile.pressed(paint.focus_ring)
                .aria_label(label)
                .on_click(cx.listener(move |stage, _, _, cx| stage.pin(&whose, cx)))
        } else {
            tile.role(Role::Image).aria_label(label)
        };
        Some(
            tile.relative()
                .flex_none()
                .w(px(width))
                .h(px(height))
                .rounded(px(CORNER))
                .overflow_hidden()
                .bg(ground)
                .child(
                    row()
                        .absolute()
                        .size_full()
                        .justify_center()
                        .when(audio, |line| line.pb(px(28.)))
                        .child(face),
                )
                .children(picture.map(|picture| div().absolute().size_full().child(picture)))
                .when(pinned, |tile| {
                    tile.child(
                        row()
                            .absolute()
                            .top(px(8.))
                            .w_full()
                            .justify_center()
                            .child(
                                row()
                                    .p(px(8.))
                                    .rounded_full()
                                    .bg(paint.surface)
                                    .text_color(paint.on_surface)
                                    .child(symbol("keep").size(px(20.))),
                            ),
                    )
                })
                .when(speaks, |tile| {
                    // The ring lies over the picture, so that nothing moves when somebody begins to speak.
                    tile.child(
                        div()
                            .absolute()
                            .size_full()
                            .rounded(px(CORNER))
                            .border_2()
                            .border_color(paint.primary),
                    )
                })
                .child(
                    badge
                        .child(div().min_w_0().truncate().child(ows_ui::cut::cut(name)))
                        .when(person.agent.is_none(), |label| {
                            let icon = symbol(mic).size(px(16.)).text_color(if muted {
                                paint.error
                            } else {
                                paint.on_surface
                            });
                            label.child(
                                div()
                                    .relative()
                                    .flex_none()
                                    .child(icon)
                                    .named(format!("{status} {id}")),
                            )
                        })
                        .children(
                            agent.map(|state| mark(cx.text("meet.agent.mark"), state, paint, cx)),
                        ),
                )
                .when(hand, |tile| {
                    // A raised hand is what a host looks for among many tiles.
                    tile.child(
                        row()
                            .absolute()
                            .top(px(8.))
                            .ends_at(px(8.))
                            .size(px(28.))
                            .justify_center()
                            .rounded_full()
                            .bg(paint.warning_container)
                            .text_color(paint.on_warning_container)
                            .child(symbol("back_hand-fill").size(px(16.))),
                    )
                })
                .children(why.map(|why| {
                    div()
                        .absolute()
                        .top(px(8.))
                        .starts_at(px(8.))
                        .max_w(px((width - 64.).max(60.)))
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(4.))
                        .bg(paint.warning_container)
                        .text_color(paint.on_warning_container)
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .says(cx.text(why))
                }))
                .named(if shows {
                    format!("seen {id}")
                } else {
                    format!("face {id}")
                })
                .into_any_element(),
        )
    }

    fn screen(
        &self,
        id: &str,
        (width, height): (f32, f32),
        paint: &Paint,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let room = self.room.read(cx);
        let tile = Tile::Screen(id.to_owned());
        let picture = self.pictures.get(&tile).map(|(_, picture)| picture.clone());
        let who = if id == room.you() {
            cx.text("meet.call.you")
        } else {
            said(room.name_of(id).unwrap_or_default(), cx)
        };
        let name = cx.text_with("meet.call.screenOf", &[("name", who.as_ref().into())]);
        let why = Self::missing(room, id, Source::Screen);
        div()
            .id(SharedString::from(format!("screen {id}")))
            .role(Role::Image)
            .aria_label(name.clone())
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .rounded(px(8.))
            .overflow_hidden()
            .bg(paint.surface_container)
            .children(picture.map(|picture| div().absolute().size_full().child(picture)))
            .children(why.map(|why| {
                row()
                    .absolute()
                    .size_full()
                    .justify_center()
                    .says(cx.text(why))
            }))
            .child(
                label_of(width)
                    .child(symbol("present_to_all-fill").size(px(16.)))
                    .child(div().min_w_0().truncate().child(ows_ui::cut::cut(name))),
            )
            .named(format!("screen {id}"))
            .into_any_element()
    }

    fn draw(
        &self,
        tile: &Tile,
        place: (f32, f32),
        paint: &Paint,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match tile {
            Tile::Person(id) => self.person(id, place, paint, cx),
            Tile::Screen(id) => Some(self.screen(id, place, paint, cx)),
            Tile::File => {
                let (width, height) = place;
                let file = div().flex_none().w(px(width)).h(px(height));
                Some(file.child(self.file.clone()?).into_any_element())
            }
        }
    }

    /// The tiles, each where it stands.
    fn arranged(&self, paint: &Paint, cx: &mut Context<Self>) -> Div {
        let Size { width, height } = self.size;
        let room = self.room.read(cx);
        let you = room.you().to_owned();
        // One's own comes first, so that it is large only while nobody else shares one.
        let own = room.own.tracks.contains_key(&Source::Screen);
        let mut screens: Vec<Tile> = own.then(|| Tile::Screen(you.clone())).into_iter().collect();
        let mut cameras = HashSet::new();
        for remote in &room.media.remote {
            match remote.producer.source {
                Source::Screen => screens.push(Tile::Screen(remote.producer.participant.clone())),
                Source::Camera if !remote.producer.paused => {
                    cameras.insert(remote.producer.participant.as_str());
                }
                _ => {}
            }
        }
        let shown = tiles::chosen(room.people().collect(), &you, &cameras);
        let everyone: Vec<_> = shown.iter().map(|it| it.id.clone()).collect();
        if !self.visual(room) {
            let columns = (((width + GAP) / (144. + GAP)) as usize).clamp(1, everyone.len().max(1));
            let rows = everyone.len().div_ceil(columns).max(1);
            let wide = ((width + GAP) / columns as f32 - GAP).clamp(1., 152.);
            let high = ((height + GAP) / rows as f32 - GAP).clamp(1., 148.);
            let mut faces = column()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(GAP));
            for group in everyone.chunks(columns) {
                let mut line = row().justify_center().gap(px(GAP));
                for id in group {
                    line = line.children(self.person(id, (wide, high), paint, cx));
                }
                faces = faces.child(line);
            }
            return faces.named("audio-only");
        }
        let others = || everyone.iter().filter(|id| **id != you);
        let large = self
            .pinned
            .clone()
            .filter(|id| everyone.len() > 1 && everyone.contains(id));
        let large = large.or_else(|| {
            let leads = room.leading.clone().filter(|id| everyone.contains(id));
            let other = shown.iter().find(|it| it.id != you && it.agent.is_none());
            let first = leads
                .or_else(|| other.map(|it| it.id.clone()))
                .or_else(|| others().next().cloned());
            first.filter(|_| self.layout.follows_speaker() && everyone.len() > 1)
        });
        let person = |id: &String| Tile::Person(id.clone());

        let (main, strip) = match (screens.is_empty(), large) {
            // A slideshow has the stage for itself.
            _ if self.file.as_ref().is_some_and(|it| it.read(cx).plays()) => {
                (Some(Tile::File), vec![])
            }
            _ if self.file.is_some() => {
                let rest = screens.into_iter().chain(everyone.iter().map(person));
                (Some(Tile::File), rest.collect())
            }
            // The screen that was shared last is the one that is talked about.
            (false, _) => {
                let main = screens.pop();
                let rest = screens.into_iter().chain(everyone.iter().map(person));
                (main, rest.collect::<Vec<_>>())
            }
            (true, Some(large)) => {
                let rest = everyone.iter().filter(|id| **id != large).map(person);
                let rest = rest.collect();
                (Some(Tile::Person(large)), rest)
            }
            (true, None) => (None, everyone.iter().map(person).collect()),
        };
        let field = div().relative().size_full();
        if let Some(main) = main {
            return field.child(self.beside(&main, &strip, paint, cx));
        }
        if self.layout == Layout::Auto
            && tiles::floats(everyone.len(), width, height)
            && let Some(other) = others().next().cloned()
        {
            let small = Tile::Person(you);
            return field
                .children(self.draw(&Tile::Person(other), (width, height), paint, cx))
                .child(
                    div()
                        .absolute()
                        .ends_at(px(12.))
                        .bottom(px(12.))
                        .rounded(px(CORNER))
                        .shadow_lg()
                        .children(self.draw(&small, FLOATING, paint, cx)),
                );
        }
        let grid = tiles::grid(strip.len(), width, height);
        let rows = strip.chunks(grid.columns).map(|tiles| {
            let mut line = row().gap(px(GAP)).justify_center();
            for tile in tiles {
                line = line.children(self.draw(tile, (grid.width, grid.height), paint, cx));
            }
            line
        });
        let rows: Vec<_> = rows.collect();
        field.child(
            column()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(GAP))
                .children(rows),
        )
    }

    /// One tile large, and the others in a strip at its side or, on a narrow stage, under it.
    fn beside(&self, main: &Tile, strip: &[Tile], paint: &Paint, cx: &mut Context<Self>) -> Div {
        let Size { width, height } = self.size;
        let layout = match main {
            Tile::Person(_) => self.layout,
            Tile::File | Tile::Screen(_) => self.presentation_layout,
        };
        if strip.is_empty() || layout == Layout::Spotlight {
            return div().children(self.draw(main, (width, height), paint, cx));
        }
        let below = width < NARROW || layout == Layout::Filmstrip;
        let (large, small) = if below {
            let high = (height * STRIP).clamp(72., 120.);
            ((width, height - high - GAP), (high * 4. / 3., high))
        } else {
            let wide = (width * STRIP).clamp(160., 320.);
            let high = (wide * 9. / 16.).min(height);
            ((width - wide - GAP, height), (wide, high))
        };
        let mut rest: Vec<AnyElement> = vec![];
        for tile in strip {
            rest.extend(self.draw(tile, small, paint, cx));
        }
        let line = if below { row() } else { column() };
        let line = line.id("strip").gap(px(GAP)).children(rest);
        let line = if below {
            line.w_full()
                .h(px(small.1))
                .flex_none()
                .in_order()
                .overflow_x_scroll()
        } else {
            line.h_full().w(px(small.0)).flex_none().overflow_y_scroll()
        };
        let field = if below { column() } else { row().items_start() };
        field
            .size_full()
            .gap(px(GAP))
            .children(self.draw(main, large, paint, cx))
            .child(line)
    }

    /// Reactions rise at the left, each with the name of who sent it.
    fn reactions(&self, cx: &App) -> impl Iterator<Item = AnyElement> + use<> {
        let room = self.room.read(cx);
        let high = (self.size.height - 90.).max(60.);
        let rising = room.reactions.clone().into_iter();
        rising.map(move |Rising { reaction, lane, .. }| {
            let id = SharedString::from(format!("reaction {}", reaction.id));
            column()
                .absolute()
                .left(px(16. + lane as f32 * 128.))
                .w(px(120.))
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(32.))
                        .line_height(px(40.))
                        .says(reaction.emoji),
                )
                .children(reaction.sender_name.map(|name| {
                    div()
                        .max_w(px(120.))
                        .truncate()
                        .px(px(8.))
                        .rounded_full()
                        .bg(gpui::black().opacity(0.6))
                        .text_color(gpui::white())
                        .text_size(px(12.))
                        .child(ows_ui::cut::cut(name))
                }))
                .with_animation(id, Animation::new(RISES), move |rising, way| {
                    let there = 1. - (1. - way).powi(2);
                    let seen = ((1. - way) / 0.25).min(1.);
                    rising.bottom(px(8. + there * high)).opacity(seen)
                })
                .into_any_element()
        })
    }
}

/// The line at the foot of a tile, which stays readable over any picture.
fn label_of(width: f32) -> Div {
    row()
        .absolute()
        .starts_at(px(8.))
        .bottom(px(8.))
        .max_w(px((width - 16.).max(40.)))
        .min_h(px(24.))
        .px(px(6.))
        .gap(px(4.))
        .rounded(px(4.))
        .bg(gpui::black().opacity(0.6))
        .text_color(gpui::white())
        .text_size(px(12.))
        .line_height(px(18.))
        .font_weight(ows_ui::MEDIUM)
}
/// A color for somebody, always the same one.
fn color_of(id: &str) -> Hsla {
    let sum = id
        .bytes()
        .fold(7_u32, |sum, byte| sum.wrapping_mul(31) ^ u32::from(byte));
    hsla(AVATARS[sum as usize % (AVATARS.len() - 1)])
}

/// The states the agents' pictures are drawn in are fewer than those a call knows.
pub(super) fn drawn_state(state: &str) -> &'static str {
    match state {
        "waiting" => "waiting",
        "thinking" => "thinking",
        "listening" | "speaking" | "presenting" => "working",
        "blocked" => "blocked",
        _ => "idle",
    }
}
fn agent_text(state: &str) -> &'static str {
    match state {
        "listening" => "meet.agent.listening",
        "thinking" => "meet.agent.thinking",
        "speaking" => "meet.agent.speaking",
        "presenting" => "meet.agent.presenting",
        "waiting" => "meet.agent.waiting",
        "held" => "meet.agent.held",
        "blocked" => "meet.agent.blocked",
        _ => "meet.agent.idle",
    }
}

pub(super) fn badge(text: SharedString, paint: &Paint) -> Div {
    row()
        .flex_none()
        .h(px(18.))
        .px(px(6.))
        .rounded(px(4.))
        .bg(paint.secondary_container)
        .text_color(paint.on_secondary_container)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(ows_ui::MEDIUM)
        .says(text)
}
/// That this is no person, and what it does.
fn mark(ai: SharedString, state: &str, paint: &Paint, cx: &App) -> Div {
    row()
        .flex_none()
        .gap(px(6.))
        .child(badge(ai, paint))
        .child(div().text_size(px(12.)).says(cx.text(state)))
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.keep(cx);
        let paint = dark(cx);
        let captions = self.captions(&paint, cx);
        let room = self.room.read(cx);
        // They would cover the names of the tiles above them. Where there is room they have a place of their own, for
        // as long as they are on. A page of a system whose views stand in front of everything would even hide them.
        let apart = room.captions_on
            && ows_ui::frame::inner(window).size.height > px(TALL)
            && room.people().count() > 2;
        // The language they are in and whether they are spoken as well stand over them, and the way to what was said
        // under them.
        let marked = room
            .translation
            .as_ref()
            .is_some_and(|it| it.interpretation || it.language.is_some());
        let (over, under) = if self.file.is_some() {
            (None, captions)
        } else if apart {
            (None, Some(captions.unwrap_or_else(div)))
        } else {
            (captions, None)
        };
        let field = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .text_color(paint.on_surface)
            .child(measured(
                |stage: &mut Self, room, cx| {
                    let now = room.map(f32::from);
                    if stage.size != now {
                        stage.size = now;
                        cx.notify();
                    }
                },
                cx,
            ))
            .child(self.arranged(&paint, cx))
            .children(self.reactions(cx))
            .children(over.map(|captions| {
                let place = div().absolute().at_start().at_end().bottom_0();
                place.child(captions)
            }));
        column()
            .size_full()
            .gap(px(8.))
            .child(field)
            .children(under.map(|captions| {
                // Of one height for what fits in a line, so that the file does not move each time somebody speaks. A
                // longer sentence is still read whole.
                column()
                    .flex_none()
                    .w_full()
                    .min_h(px(if marked { UNDER + MARKS } else { UNDER }))
                    .justify_to_end()
                    .text_color(paint.on_surface)
                    .child(captions)
            }))
    }
}

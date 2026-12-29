//! How messages look to the person: the bubbles, the side their own stand on, where a message's menu appears, and how
//! names and times show. The workspace keeps it, so that the page and every client of the person draw alike. The
//! contract is `modules/chat/contracts/message-style.ts`, and the measures are in `docs/ui/chat.md`, "Message style".

use crate::{book::Book, wire::As};
use gpui::{App, Context, Hsla, Pixels, Window, px};
use ows_api::chat;
use ows_ui::{Calls, Paints, parts::toast_problem, pieces::is_dark};
use serde::{Deserialize, Serialize};

pub type ReadStyle = As<chat::StyleGet, View>;
pub type ChangeStyle = As<chat::StyleUpdate, View>;

/// What a bubble is filled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    Accent,
    Neutral,
    None,
}
/// Where one's own messages stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Start,
    End,
}
/// Where the menu of a message appears: above its bubble, at the end of its row, or right behind its bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Menu {
    Above,
    Row,
    Beside,
}
/// Names and times always, or a name only where it is needed and the time on hover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Names {
    Full,
    Compact,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Google,
    Slack,
    Lark,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Style {
    pub others: Fill,
    pub own: Fill,
    pub side: Side,
    pub menu: Menu,
    pub names: Names,
}
impl Default for Style {
    fn default() -> Self {
        Self::GOOGLE
    }
}
impl Style {
    const GOOGLE: Self = Self {
        others: Fill::Neutral,
        own: Fill::Accent,
        side: Side::End,
        menu: Menu::Above,
        names: Names::Full,
    };
    const SLACK: Self = Self {
        others: Fill::None,
        own: Fill::None,
        side: Side::Start,
        menu: Menu::Row,
        names: Names::Full,
    };
    const LARK: Self = Self {
        others: Fill::Neutral,
        own: Fill::Accent,
        side: Side::Start,
        menu: Menu::Beside,
        names: Names::Compact,
    };

    pub fn of(preset: Preset) -> Option<Self> {
        match preset {
            Preset::Google => Some(Self::GOOGLE),
            Preset::Slack => Some(Self::SLACK),
            Preset::Lark => Some(Self::LARK),
            Preset::Custom => None,
        }
    }
    fn preset(self) -> Preset {
        [Preset::Google, Preset::Slack, Preset::Lark]
            .into_iter()
            .find(|preset| Self::of(*preset) == Some(self))
            .unwrap_or(Preset::Custom)
    }
    /// The style with one of its choices changed, as the workspace changes it: behind a bubble at the end of the line
    /// there is no room for a menu, so what does not go together with the change gives way to it.
    pub fn with(self, change: Change) -> Self {
        let mut next = self;
        match change {
            Change::Others(fill) => next.others = fill,
            Change::Own(fill) => next.own = fill,
            Change::Side(side) => next.side = side,
            Change::Menu(menu) => next.menu = menu,
            Change::Names(names) => next.names = names,
            Change::Preset(preset) => next = Self::of(preset).unwrap_or(self),
        }
        if next.menu == Menu::Beside && next.side == Side::End {
            match change {
                Change::Menu(_) => next.side = Side::Start,
                _ => next.menu = Menu::Above,
            }
        }
        next
    }
    /// Without any bubble the messages are flat rows.
    pub fn flat(self) -> bool {
        self.others == Fill::None && self.own == Fill::None
    }
    pub fn fill(self, mine: bool) -> Fill {
        if mine { self.own } else { self.others }
    }
}
impl Fill {
    /// The ground of a bubble.
    pub fn ground(self, cx: &App) -> Option<Hsla> {
        let paint = cx.paint();
        match self {
            Self::Accent => Some(paint.primary_container),
            // In the dark that surface can hardly be told from the one below it.
            Self::Neutral if is_dark(cx) => Some(paint.surface_container_highest),
            Self::Neutral => Some(paint.surface_tonal),
            Self::None => None,
        }
    }
}

/// One choice of the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Preset(Preset),
    Others(Fill),
    Own(Fill),
    Side(Side),
    Menu(Menu),
    Names(Names),
}

/// The style in effect for the person, and whose choice it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub preset: Preset,
    pub style: Style,
    pub level: String,
    /// Whether they may choose their own.
    pub personal: bool,
    /// Whether they chose one. It is kept, and not applied, while they may not.
    pub chosen: bool,
    pub inherited: Inherited,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Inherited {
    pub preset: Preset,
    pub style: Style,
    pub level: String,
}
impl Default for View {
    fn default() -> Self {
        let (preset, style, level) = (Preset::Google, Style::default(), "default".to_owned());
        Self {
            preset,
            style,
            level: level.clone(),
            personal: true,
            chosen: false,
            inherited: Inherited {
                preset,
                style,
                level,
            },
        }
    }
}

impl Book {
    pub fn read_style(&mut self, cx: &mut Context<Self>) {
        cx.read::<ReadStyle>("", chat::StyleGetInput {}, |this, style, _| {
            if let Ok(style) = style {
                this.style = style;
            }
        });
    }
    /// Draws messages another way. It shows at once, and as before where the workspace refuses it.
    pub fn restyle(&mut self, change: Change, window: &Window, cx: &mut Context<Self>) {
        let style = self.style.style.with(change);
        if style == self.style.style && self.style.chosen {
            return;
        }
        let mut input = chat::StyleUpdateInput::default();
        match change {
            Change::Preset(preset) => input.preset = word(preset),
            Change::Others(fill) => input.others = word(fill),
            Change::Own(fill) => input.own = word(fill),
            Change::Side(side) => input.side = word(side),
            Change::Menu(menu) => input.menu = word(menu),
            Change::Names(names) => input.names = word(names),
        }
        let next = View {
            preset: style.preset(),
            style,
            level: "person".into(),
            chosen: true,
            ..self.style.clone()
        };
        self.send_style(input, next, window, cx);
    }
    /// Goes back to what applies to everyone.
    pub fn unstyle(&mut self, window: &Window, cx: &mut Context<Self>) {
        let input = chat::StyleUpdateInput {
            reset: Some(true),
            ..Default::default()
        };
        let Inherited {
            preset,
            style,
            level,
        } = self.style.inherited.clone();
        let next = View {
            preset,
            style,
            level,
            chosen: false,
            ..self.style.clone()
        };
        self.send_style(input, next, window, cx);
    }
    fn send_style(
        &mut self,
        input: chat::StyleUpdateInput,
        next: View,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let before = std::mem::replace(&mut self.style, next.clone());
        cx.notify();
        cx.call_in::<ChangeStyle>(window, input, move |this, answer, window, cx| {
            match answer {
                Ok(style) if this.style == next => this.style = style,
                // Something else was chosen meanwhile, and its own answer comes.
                Ok(_) => {}
                Err(error) => {
                    if this.style == next {
                        this.style = before;
                    }
                    toast_problem(&error, window, cx);
                }
            }
            cx.notify();
        });
    }
}
/// The word the workspace has for a choice.
fn word(choice: impl Serialize) -> Option<String> {
    match serde_json::to_value(choice) {
        Ok(serde_json::Value::String(word)) => Some(word),
        _ => None,
    }
}

/// Under this width of the conversation the bubbles need all of it: the menu stands above them.
const ROOMY: Pixels = px(600.);
/// How wide the menu is with all of its buttons, and the gap before it.
pub const TOOLS: f32 = 262.;

/// How the messages of one conversation are laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub style: Style,
    /// The menu, where there is room for it.
    pub menu: Menu,
    /// The room at both sides of a row, the column of the pictures, the gap behind it, and how large a picture is.
    pub edge: f32,
    pub gutter: f32,
    pub gap: f32,
    pub face: f32,
    /// What is left free at both sides, so that lines stay as short as the eye follows.
    pub margin: Pixels,
}
/// How wide the messages and the field under them are at the most.
pub const MOST: Pixels = px(896.);

impl Layout {
    /// `wide` is the room of the conversation, or nothing before it was laid out.
    pub fn new(style: Style, wide: Pixels) -> Self {
        let narrow = wide > px(0.) && wide < ROOMY;
        let menu = match style.menu {
            Menu::Beside if narrow => Menu::Above,
            menu => menu,
        };
        let (edge, gutter, gap, face) = if style.flat() {
            (20., 36., 10., 36.)
        } else {
            (24., 40., 12., 32.)
        };
        Self {
            style,
            menu,
            edge,
            gutter,
            gap,
            face,
            margin: ((wide - MOST) / 2.).max(px(0.)),
        }
    }
    /// Where the words of others begin in a row.
    pub fn words(&self) -> f32 {
        self.edge + self.gutter + self.gap
    }
    /// How wide what hangs under the words may be, in a conversation of this width.
    pub fn room(&self, wide: Pixels) -> Pixels {
        let menu = if self.menu == Menu::Beside {
            TOOLS + 8.
        } else {
            0.
        };
        wide - self.margin * 2. - px(self.words() + self.edge + menu + 1.)
    }
    /// Whether one's own messages stand at the end of the line.
    pub fn at_end(&self, mine: bool) -> bool {
        mine && self.style.side == Side::End
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_not_go_together_gives_way() {
        let beside = Style::GOOGLE.with(Change::Menu(Menu::Beside));
        assert_eq!((beside.side, beside.menu), (Side::Start, Menu::Beside));
        let right = Style::LARK.with(Change::Side(Side::End));
        assert_eq!((right.side, right.menu), (Side::End, Menu::Above));
        assert_eq!(right.preset(), Preset::Custom);
        let back = right.with(Change::Preset(Preset::Lark));
        assert_eq!((back, back.preset()), (Style::LARK, Preset::Lark));
    }

    #[test]
    fn a_preset_is_known_by_its_choices() {
        let style = Style::SLACK.with(Change::Others(Fill::Neutral));
        assert_eq!(style.preset(), Preset::Custom);
        let style = style.with(Change::Others(Fill::None));
        assert_eq!(style.preset(), Preset::Slack);
        assert!(style.flat());
    }

    #[test]
    fn the_answer_of_the_workspace_is_read() {
        let google =
            r#"{"others":"neutral","own":"accent","side":"end","menu":"above","names":"full"}"#;
        let answer = format!(
            r#"{{"preset":"google","style":{google},"level":"organization","personal":false,"chosen":false,
                "inherited":{{"preset":"google","style":{google},"level":"organization"}}}}"#
        );
        let view: View = serde_json::from_str(&answer).unwrap();
        assert_eq!(view.style, Style::GOOGLE);
        assert!(!view.personal);
        assert_eq!(word(Menu::Beside).as_deref(), Some("beside"));
        assert_eq!(word(Fill::None).as_deref(), Some("none"));
    }

    #[test]
    fn a_narrow_conversation_has_the_menu_above_the_bubbles() {
        let menu = |wide| Layout::new(Style::LARK, px(wide)).menu;
        assert_eq!([menu(700.), menu(400.)], [Menu::Beside, Menu::Above]);
        assert_eq!(Layout::new(Style::LARK, px(1096.)).margin, px(100.));
        assert_eq!(Layout::new(Style::SLACK, px(700.)).margin, px(0.));
    }
}

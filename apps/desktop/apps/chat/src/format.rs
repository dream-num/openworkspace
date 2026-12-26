//! Formatting what is written: the keys for it, links, and the bar that offers all of it.

use crate::{
    composer::Composer,
    looks::Line,
    rich::shade,
    text::{Color, Mark, is_space, named_links},
};
use gpui::{
    Anchor, AnyElement, App, AppContext, Context, IntoElement, ParentElement, Styled, Window,
    actions, div, px,
};
use gpui_component::{Disableable, button::Button, input::InputState, popover::Popover};
use ows_ui::{
    Named, Paints, Words, main_key,
    parts::{Ask, column, field, held, icon_button, icon_mark, input, row},
};

actions!(
    chat,
    [
        Bold, Italic, Underline, Strike, Bullets, Link, Dictate, Screenshot
    ]
);
pub const CONTEXT: &str = "ChatField";

pub fn keys(cx: &mut App) {
    let bold = gpui::KeyBinding::new(main_key!("b"), Bold, Some(CONTEXT));
    let italic = gpui::KeyBinding::new(main_key!("i"), Italic, Some(CONTEXT));
    let underline = gpui::KeyBinding::new(main_key!("u"), Underline, Some(CONTEXT));
    let link = gpui::KeyBinding::new(main_key!("k"), Link, Some(CONTEXT));
    let strike = gpui::KeyBinding::new(main_key!("shift-x"), Strike, Some(CONTEXT));
    let bullets = gpui::KeyBinding::new(main_key!("shift-8"), Bullets, Some(CONTEXT));
    let dictate = gpui::KeyBinding::new(main_key!("shift-s"), Dictate, Some(CONTEXT));
    let screenshot = gpui::KeyBinding::new(main_key!("shift-a"), Screenshot, Some(CONTEXT));
    cx.bind_keys([
        bold, italic, underline, link, strike, bullets, dictate, screenshot,
    ]);
}

const COLORS: [(&str, Color); 6] = [
    ("black", Color::Black),
    ("red", Color::Red),
    ("blue", Color::Blue),
    ("green", Color::Green),
    ("yellow", Color::Yellow),
    ("grey", Color::Grey),
];

impl Composer {
    /// Asks for an address and what it is called.
    pub fn ask_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        if self.look().block {
            return;
        }
        let (text, chosen) = self.chosen();
        let words = text[chosen.clone()].to_owned();
        let is_address = |text: &str| {
            let web = text.starts_with("http://") || text.starts_with("https://");
            web && text.len() > 10 && !text.contains([' ', '\n', '<', '>', '"', '`'])
        };
        // A link that is there already is asked for again with what it has.
        let known = named_links(&words).into_iter().next();
        let known = known.filter(|(place, ..)| *place == (0..words.len()));
        let (label, address) = match known {
            Some((_, label, address)) => (label.to_owned(), address.to_owned()),
            None if is_address(&words) => (String::new(), words),
            None => (words, "https://".into()),
        };
        let label = cx.new(|cx| InputState::new(window, cx).default_value(label));
        let address = cx.new(|cx| InputState::new(window, cx).default_value(address));
        let (shown, view) = ((label.clone(), address.clone()), cx.entity());
        let ask = Ask::new(cx.text("chat.insertLink"), cx.text("chat.insert"));
        ask.open(
            move |_, cx| {
                let name = input(&shown.0, cx);
                let to = input(&shown.1, cx);
                let form = column().gap(px(12.));
                form.child(field(
                    cx.text("chat.linkText"),
                    row().relative().child(name).named("link-text"),
                    cx,
                ))
                .child(field(
                    cx.text("chat.webAddress"),
                    row().relative().child(to).named("link-address"),
                    cx,
                ))
                .into_any_element()
            },
            move |window, cx| {
                let address = address.read(cx).value().trim().to_owned();
                let label = label.read(cx).value().trim().to_owned();
                if !is_address(&address) || label.contains(['[', ']', '\n']) {
                    return false;
                }
                let link = if label.is_empty() {
                    address
                } else {
                    let address = address.replace('(', "%28").replace(')', "%29");
                    format!("[{label}]({address})")
                };
                view.update(cx, |this, cx| {
                    let (text, _) = this.chosen();
                    let Some((before, after)) =
                        text.get(..chosen.start).zip(text.get(chosen.end..))
                    else {
                        return;
                    };
                    // An address on its own begins and ends at a space.
                    let bare = !link.starts_with('[');
                    let ends = |letter: Option<char>| letter.is_none_or(is_space);
                    let front = if bare && !ends(before.chars().next_back()) {
                        " "
                    } else {
                        ""
                    };
                    let back = if bare && !ends(after.chars().next()) {
                        " "
                    } else {
                        ""
                    };
                    this.write_at(chosen.clone(), &format!("{front}{link}{back}"), window, cx);
                });
                true
            },
            window,
            cx,
        );
    }

    /// The bar with everything that formats, in the page's groups. Each button shows whether the cursor stands in what
    /// it makes.
    pub fn formats(&self, cx: &mut Context<Self>) -> AnyElement {
        let (look, line) = (self.look(), self.line());
        let part = || div().w(px(1.)).h(px(20.)).mx(px(6.)).flex_none();
        let part = || part().bg(cx.paint().outline_variant);
        let (first, second, third) = (part(), part(), part());
        let mark = |name, icon, label, keys: Option<&str>, mark, cx: &mut Context<Self>| {
            // Code is read as it is written: nothing else formats it.
            self.tool(name, icon, label, keys, look.has(mark), look.block, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.mark(mark, window, cx)))
                .named(name)
        };
        let lines = |name, icon, label, keys: Option<&str>, kind, cx: &mut Context<Self>| {
            let closed = look.block && kind != Line::Block;
            self.tool(name, icon, label, keys, line == Some(kind), closed, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.turn_lines(kind, window, cx)))
                .named(name)
        };
        let bold = mark(
            "bold",
            "format_bold",
            "chat.bold",
            Some("B"),
            Mark::Bold,
            cx,
        );
        let italic = Mark::Italic;
        let italic = mark(
            "italic",
            "format_italic",
            "chat.italic",
            Some("I"),
            italic,
            cx,
        );
        let under = Mark::Underline;
        let icon = "format_underlined";
        let under = mark("underline", icon, "chat.underline", Some("U"), under, cx);
        let label = "chat.strikethrough";
        let icon = "strikethrough_s";
        let strike = mark("strike", icon, label, Some("+X"), Mark::Strike, cx);
        let label = "chat.bulletedList";
        let icon = "format_list_bulleted";
        let bullets = lines("bullets", icon, label, Some("+8"), Line::Bullet, cx);
        let label = "chat.numberedList";
        let icon = "format_list_numbered";
        let numbers = lines("numbers", icon, label, None, Line::Number, cx);
        let label = "chat.blockQuote";
        let quote = lines("quote-line", "format_quote", label, None, Line::Quote, cx);
        let link = self
            .tool(
                "link",
                "link",
                "chat.insertLink",
                Some("K"),
                false,
                look.block,
                cx,
            )
            .on_click(cx.listener(|this, _, window, cx| this.ask_link(window, cx)))
            .named("link");
        let code = mark("code", "code", "chat.code", None, Mark::Code, cx);
        let label = "chat.codeBlock";
        let block = lines("code-block", "code_blocks", label, None, Line::Block, cx);
        row()
            .relative()
            .flex_wrap()
            .children([bold, italic, under])
            .child(self.colors(cx))
            .child(strike)
            .child(first)
            .children([bullets, numbers])
            .child(second)
            .children([quote, link])
            .child(third)
            .children([code, block])
            .named("formats")
            .into_any_element()
    }

    /// One button of the bar. `keys` are what is pressed with the main modifier, and with Shift behind a plus.
    #[allow(clippy::too_many_arguments)]
    fn tool(
        &self,
        name: &'static str,
        icon: &'static str,
        label: &str,
        keys: Option<&str>,
        on: bool,
        closed: bool,
        cx: &App,
    ) -> Button {
        let label = cx.text(label);
        let hint = match keys {
            Some(keys) => format!("{label} ({})", pressed(keys)).into(),
            None => label.clone(),
        };
        let button = icon_button(name, icon, label).size(px(32.)).tooltip(hint);
        held(button, on, cx).disabled(closed)
    }

    fn colors(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let look = self.look();
        let on = look.marks().any(|mark| matches!(mark, Mark::Color(_)));
        let label = "chat.textColor";
        let button = self.tool("ink", "format_color_text", label, None, on, look.block, cx);
        let view = cx.entity();
        let turn = cx.listener(|this: &mut Self, open: &bool, _, cx| {
            this.inks = *open;
            cx.notify();
        });
        let offered = Popover::new("inks")
            .anchor(Anchor::BottomLeft)
            .open(self.inks && !look.block)
            .on_open_change(turn)
            .trigger(button)
            .content(move |_, _, cx| {
                let colors = COLORS.into_iter().map(|(name, ink)| {
                    let view = view.clone();
                    let mark = Mark::Color(ink);
                    let dot = div().size(px(20.)).rounded_full().bg(shade(ink, cx));
                    let ink = icon_mark(name, dot, cx.text(&format!("chat.color.{name}")));
                    held(ink.size(px(32.)), look.has(mark), cx)
                        .on_click(move |_, window, cx| {
                            view.update(cx, |this, cx| {
                                this.inks = false;
                                this.mark(mark, window, cx);
                            });
                        })
                        .named(format!("color {name}"))
                });
                row().relative().children(colors.collect::<Vec<_>>())
            });
        div().relative().named("color").child(offered)
    }
}

/// Keys with the system's main modifier, as the system writes them.
pub fn pressed(keys: &str) -> String {
    let (shift, key) = match keys.strip_prefix('+') {
        Some(key) => (true, key),
        None => (false, keys),
    };
    if cfg!(target_os = "macos") {
        let shift = if shift { "\u{21e7}" } else { "" };
        return format!("{shift}\u{2318}{key}");
    }
    let shift = if shift { "Shift+" } else { "" };
    format!("Ctrl+{shift}{key}")
}

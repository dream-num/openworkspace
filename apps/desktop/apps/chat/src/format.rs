//! Formatting what is written: the keys for it, links, and the bar that offers all of it.

use crate::{
    composer::Composer,
    looks::Line,
    rich::shade,
    text::{Color, Mark, is_space, named_links},
};
use gpui::{
    Anchor, AnyElement, App, AppContext, Context, IntoElement, ParentElement, Styled, Window,
    actions, div, prelude::FluentBuilder, px,
};
use gpui_component::{Disableable, button::Button, input::InputState, popover::Popover};
use ows_ui::{
    Named, Paints, Words,
    parts::{Ask, column, field, held, hinted_button, icon_mark, input, row},
    shortcuts::Key,
};

actions!(
    chat,
    [
        Bold, Italic, Underline, Strike, Bullets, Numbers, Quote, Code, Link, Dictate, Screenshot,
        PastePlain
    ]
);
pub const CONTEXT: &str = "ChatField";

pub fn keys(cx: &mut App) {
    cx.bind_keys([
        gpui::KeyBinding::new(ows_ui::main_key!("shift-v"), PastePlain, Some(CONTEXT)),
        // The field only binds Ctrl+Y outside macOS. Keep the workspace's Redo shortcut too.
        gpui::KeyBinding::new(
            Key::Redo.binding(),
            gpui_component::input::Redo,
            Some(CONTEXT),
        ),
        gpui::KeyBinding::new(Key::Bold.binding(), Bold, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Italic.binding(), Italic, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Underline.binding(), Underline, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Link.binding(), Link, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Strike.binding(), Strike, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Bullets.binding(), Bullets, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Numbers.binding(), Numbers, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Quote.binding(), Quote, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Code.binding(), Code, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Dictate.binding(), Dictate, Some(CONTEXT)),
        gpui::KeyBinding::new(Key::Screenshot.binding(), Screenshot, Some(CONTEXT)),
        gpui::KeyBinding::new(
            Key::FindChat.binding(),
            ows_ui::shortcuts::FindText,
            Some("Chat"),
        ),
    ]);
}

pub(crate) const COLORS: [(&str, Color); 6] = [
    ("black", Color::Black),
    ("red", Color::Red),
    ("blue", Color::Blue),
    ("green", Color::Green),
    ("yellow", Color::Yellow),
    ("grey", Color::Grey),
];

impl Composer {
    fn ask_table(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        self.moved(cx);
        let size = self.table_size();
        let (height, width) = size.unwrap_or((3, 3));
        let rows = cx.new(|cx| InputState::new(window, cx).default_value(height.to_string()));
        let columns = cx.new(|cx| InputState::new(window, cx).default_value(width.to_string()));
        let (shown, view) = ((rows.clone(), columns.clone()), cx.entity());
        let title = if size.is_some() {
            "chat.resizeTable"
        } else {
            "chat.insertTable"
        };
        let apply = if size.is_some() { title } else { "chat.insert" };
        Ask::new(cx.text(title), cx.text(apply)).open(
            move |_, cx| {
                let height = input(&shown.0, cx);
                let width = input(&shown.1, cx);
                column()
                    .gap(px(12.))
                    .child(field(
                        cx.text("chat.tableRows"),
                        row().relative().child(height).named("table-rows"),
                        cx,
                    ))
                    .child(field(
                        cx.text("chat.tableColumns"),
                        row().relative().child(width).named("table-columns"),
                        cx,
                    ))
                    .into_any_element()
            },
            move |window, cx| {
                let height = rows.read(cx).value().trim().parse().unwrap_or(0);
                let width = columns.read(cx).value().trim().parse().unwrap_or(0);
                view.update(cx, |this, cx| {
                    if !this.put_table(height, width, window, cx) {
                        ows_ui::parts::toast(cx.text("chat.tableSizeError"), window, cx);
                        return false;
                    }
                    // Ask restores its opener after the callback returns. Give the
                    // cell the final focus of this event, before the next keystroke.
                    cx.defer_in(window, |this, window, cx| {
                        this.field.update(cx, |field, cx| field.focus(window, cx));
                    });
                    true
                })
            },
            window,
            cx,
        );
    }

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
        let mark = |name, icon, label, keys: Option<Key>, mark, cx: &mut Context<Self>| {
            // Code is read as it is written: nothing else formats it.
            self.tool(name, icon, label, keys, look.has(mark), look.block, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.mark(mark, window, cx)))
                .named(name)
        };
        let lines = |name, icon, label, keys: Option<Key>, kind, cx: &mut Context<Self>| {
            let closed = look.block && kind != Line::Block;
            self.tool(name, icon, label, keys, line == Some(kind), closed, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.turn_lines(kind, window, cx)))
                .named(name)
        };
        let bold = mark(
            "bold",
            "format_bold",
            "chat.bold",
            Some(Key::Bold),
            Mark::Bold,
            cx,
        );
        let italic = Mark::Italic;
        let italic = mark(
            "italic",
            "format_italic",
            "chat.italic",
            Some(Key::Italic),
            italic,
            cx,
        );
        let under = Mark::Underline;
        let icon = "format_underlined";
        let under = mark(
            "underline",
            icon,
            "chat.underline",
            Some(Key::Underline),
            under,
            cx,
        );
        let label = "chat.strikethrough";
        let icon = "strikethrough_s";
        let strike = mark("strike", icon, label, Some(Key::Strike), Mark::Strike, cx);
        let label = "chat.bulletedList";
        let icon = "format_list_bulleted";
        let bullets = lines("bullets", icon, label, Some(Key::Bullets), Line::Bullet, cx);
        let label = "chat.numberedList";
        let icon = "format_list_numbered";
        let numbers = lines("numbers", icon, label, Some(Key::Numbers), Line::Number, cx);
        let label = "chat.blockQuote";
        let quote = lines(
            "quote-line",
            "format_quote",
            label,
            Some(Key::Quote),
            Line::Quote,
            cx,
        );
        let link = self
            .tool(
                "link",
                "link",
                "chat.insertLink",
                Some(Key::Link),
                false,
                look.block,
                cx,
            )
            .on_click(cx.listener(|this, _, window, cx| this.ask_link(window, cx)))
            .named("link");
        let name = if self.table_size().is_some() {
            "chat.resizeTable"
        } else {
            "chat.insertTable"
        };
        let table = self
            .tool("table", "grid_on", name, None, false, look.block, cx)
            .on_click(cx.listener(|this, _, window, cx| this.ask_table(window, cx)))
            .named("table");
        let code = mark("code", "code", "chat.code", Some(Key::Code), Mark::Code, cx);
        let label = "chat.codeBlock";
        let block = lines("code-block", "code_blocks", label, None, Line::Block, cx);
        row()
            .relative()
            .flex_wrap()
            .children([bold, italic])
            .when(!crate::markdown::source(self.source()), |bar| {
                bar.child(under).child(self.colors(cx))
            })
            .child(strike)
            .child(first)
            .children([bullets, numbers])
            .child(second)
            .children([quote, link])
            .child(table)
            .child(third)
            .children([code, block])
            .named("formats")
            .into_any_element()
    }

    /// One button of the bar.
    #[allow(clippy::too_many_arguments)]
    fn tool(
        &self,
        name: &'static str,
        icon: &'static str,
        label: &str,
        keys: Option<Key>,
        on: bool,
        closed: bool,
        cx: &App,
    ) -> Button {
        let label = cx.text(label);
        let hint = match keys {
            Some(key) => key.tip(&label),
            None => label.clone(),
        };
        let button = hinted_button(name, icon, label, hint).size(px(32.));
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

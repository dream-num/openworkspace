//! The bar under the field: how words look, what lines are, colors, links and small pictures.

use super::{BAR, Editor, Linking, Menu};
use crate::{
    body::{Align, draw},
    compose::rich::{self, Kind, Look},
};
use gpui::{
    Anchor, AnyElement, App, AppContext, Context, Div, Entity, FocusHandle, Focusable, FontWeight,
    IntoElement, SharedString, Window, div, prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    input::{InputEvent, InputState},
    menu::DropdownMenu,
    popover::Popover,
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words, Workspace,
    parts::{
        Worded, column, field, held, icon_button, icon_mark, input, lifted, menu_choice, quiet,
        row, small_button, symbol, tiny_button,
    },
    tip::Tip,
};

/// How large the buttons under the mail are.
const TOOL: f32 = 32.;

/// The colors the page offers for words, and for what is behind them.
const INKS: [u32; 24] = [
    0x000000, 0x434343, 0x666666, 0x999999, 0xb7b7b7, 0xcccccc, 0xd9d9d9, 0xffffff, 0x980000,
    0xff0000, 0xff9900, 0xf1c232, 0x38761d, 0x134f5c, 0x1155cc, 0x674ea7, 0xcc0000, 0xe69138,
    0x6aa84f, 0x45818e, 0x3c78d8, 0x8e7cc3, 0xa64d79, 0x0b57d0,
];

const GROUNDS: [u32; 16] = [
    0xffffff, 0xf3f3f3, 0xfce5cd, 0xfff2cc, 0xd9ead3, 0xd0e0e3, 0xcfe2f3, 0xd9d2e9, 0xf4cccc,
    0xf9cb9c, 0xffe599, 0xb6d7a8, 0xa2c4c9, 0x9fc5e8, 0xb4a7d6, 0xead1dc,
];

/// The sizes of the page, by how much larger than ordinary text they are.
const SIZES: [(&str, Option<f32>); 4] = [
    ("small", Some(0.75)),
    ("normal", None),
    ("large", Some(1.5)),
    ("huge", Some(2.)),
];

const EMOJI: [&str; 32] = [
    "\u{1f600}",
    "\u{1f60a}",
    "\u{1f604}",
    "\u{1f609}",
    "\u{1f60d}",
    "\u{1f914}",
    "\u{1f605}",
    "\u{1f64f}",
    "\u{1f44d}",
    "\u{1f44e}",
    "\u{1f44f}",
    "\u{1f64c}",
    "\u{1f91d}",
    "\u{1f4aa}",
    "\u{1f389}",
    "\u{1f973}",
    "\u{2728}",
    "\u{1f525}",
    "\u{2764}\u{fe0f}",
    "\u{2b50}",
    "\u{2705}",
    "\u{274c}",
    "\u{26a0}\u{fe0f}",
    "\u{1f4a1}",
    "\u{1f4cc}",
    "\u{1f4ce}",
    "\u{1f4c5}",
    "\u{1f4dd}",
    "\u{1f680}",
    "\u{1f3af}",
    "\u{1f4c8}",
    "\u{1f4ac}",
];

/// An address a link may lead to: a web page, or somebody's mail. One without a scheme is a web page or an address.
pub fn safe_link(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() || typed.contains([' ', '\n', '<', '>', '"']) {
        return None;
    }
    let lower = typed.to_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        let host = typed.split("//").nth(1).unwrap_or_default();
        return (!host.is_empty() && !host.starts_with('/')).then(|| typed.to_owned());
    }
    if let Some(address) = lower.strip_prefix("mailto:") {
        return crate::told::is_address(address).then(|| typed.to_owned());
    }
    if crate::told::is_address(typed) {
        return Some(format!("mailto:{typed}"));
    }
    let host = typed.split(['/', '?', '#']).next().unwrap_or_default();
    let plain = host.contains('.') && !host.contains(':') && !host.ends_with('.');
    plain.then(|| format!("https://{typed}"))
}

impl Editor {
    /// Opens the small form for a link, with what is chosen as its words.
    pub(super) fn ask_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let over = self.chosen(cx);
        let words = self.rich.text[over.clone()].to_owned();
        let known = self.rich.look_at(over.end).link.unwrap_or_default();
        let hint = cx.text("mail.compose.linkPlaceholder");
        let words = cx.new(|cx| InputState::new(window, cx).default_value(words));
        let address = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(known)
                .placeholder(hint)
        });
        let heard = [&words, &address].map(|field| {
            cx.subscribe(field, |this, _, event, cx| {
                if let InputEvent::Change = event {
                    if let Some(linking) = &mut this.linking {
                        linking.bad = false;
                        linking.is_changed = true;
                    }
                    cx.notify();
                }
            })
        });
        self.linking = Some(Linking {
            words,
            address,
            over,
            bad: false,
            is_changed: false,
            begins: true,
            _heard: heard,
        });
        self.menu = Some(Menu::Link);
        cx.notify();
    }
    /// The field of a link that is written first, once. The popover takes the focus itself as it opens: the field can
    /// have it only when it is drawn.
    fn begin_link(&mut self, menu: Menu, cx: &App) -> Option<FocusHandle> {
        let linking = self.linking.as_mut().filter(|_| menu == Menu::Link)?;
        std::mem::take(&mut linking.begins).then(|| linking.address.focus_handle(cx))
    }
    fn put_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(linking) = &mut self.linking else {
            return;
        };
        let typed = linking.address.read(cx).value().trim().to_owned();
        let Some(address) = safe_link(&typed) else {
            linking.bad = true;
            return cx.notify();
        };
        let words = linking.words.read(cx).value().trim().to_owned();
        let words = if words.is_empty() { typed } else { words };
        let over = linking.over.clone();
        self.close_menu(cx);
        self.change(window, cx, |rich, _| {
            let look = Look {
                link: Some(address),
                ..rich.look_at(over.start)
            };
            let end = over.start + words.len();
            rich.replace(over, &words, look);
            end..end
        });
    }
    fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        self.linking = None;
        cx.notify();
    }

    pub(super) fn turn_bar(&mut self, cx: &mut Context<Self>) {
        self.bar = !self.bar;
        Workspace::of(cx).store.choose(BAR, &self.bar);
        cx.notify();
    }

    /// The button that opens the bar over it.
    pub fn draw_turn(&self, cx: &mut Context<Self>) -> Button {
        let words = cx.text("mail.compose.formatting");
        let sign = div()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .underline()
            .says(cx.text("mail.compose.formattingGlyph"));
        let turn = icon_mark("formatting", sign, words).text_color(cx.paint().on_surface_variant);
        held(turn, self.bar, cx)
            .size(px(TOOL))
            .on_click(cx.listener(|this, _, _, cx| this.turn_bar(cx)))
            .named("formatting")
    }

    fn popover(
        &self,
        name: &'static str,
        trigger: Button,
        menu: Menu,
        cx: &mut Context<Self>,
        content: impl Fn(&Entity<Self>, &mut App) -> Div + 'static,
    ) -> Div {
        let this = cx.entity();
        let turn = cx.listener(move |this: &mut Self, open: &bool, window, cx| {
            if !open {
                return this.close_menu(cx);
            }
            if menu == Menu::Link {
                return this.ask_link(window, cx);
            }
            this.menu = Some(menu);
            cx.notify();
        });
        let open = self.menu == Some(menu);
        let linking = self.linking.as_ref().filter(|_| menu == Menu::Link);
        let is_changed = linking.is_some_and(|linking| linking.is_changed);
        div().relative().named(name).child(
            Popover::new(name)
                .anchor(Anchor::BottomLeft)
                .open(open)
                .overlay_closable(!is_changed)
                .on_open_change(turn)
                .trigger(held(trigger, open, cx))
                .content(move |_, window, cx| {
                    let first = this.update(cx, |this, cx| this.begin_link(menu, cx));
                    if let Some(first) = first {
                        window.defer(cx, move |window, cx| first.focus(window, cx));
                    }
                    content(&this, cx)
                }),
        )
    }

    pub fn draw_link(&self, cx: &mut Context<Self>) -> Div {
        let trigger = tool(
            "insert-link button",
            "link",
            cx.text("mail.compose.insertLink"),
            cx,
        );
        self.popover("insert-link", trigger, Menu::Link, cx, |this, cx| {
            let form = column().w(px(294.)).gap(px(10.)).text_size(px(13.));
            let Some(linking) = &this.read(cx).linking else {
                return form;
            };
            let bad = linking.bad.then(|| {
                div()
                    .relative()
                    .text_size(px(12.))
                    .text_color(cx.paint().error)
                    .says(cx.text("mail.compose.linkInvalid"))
                    .named("link-invalid")
            });
            let (words, address) = (input(&linking.words, cx), input(&linking.address, cx));
            let (apply, away, entered) = (this.clone(), this.clone(), this.clone());
            let foot = row()
                .justify_to_end()
                .gap(px(8.))
                .child(
                    small_button("link-cancel")
                        .worded(cx.text("mail.web.cancel"))
                        .on_click(move |_, window, cx| {
                            away.update(cx, |this, cx| {
                                this.close_menu(cx);
                                this.focus(window, cx);
                            });
                        })
                        .named("link-cancel"),
                )
                .child(
                    small_button("link-apply")
                        .primary()
                        .worded(cx.text("mail.compose.linkApply"))
                        .on_click(move |_, window, cx| {
                            apply.update(cx, |this, cx| this.put_link(window, cx));
                        })
                        .named("link-apply"),
                );
            let words = row().relative().child(words).named("link-text");
            let address = row().relative().child(address).named("link-address");
            // A field in a popover does not tell of its Enter: the popover keeps the key from what is around it.
            let fields = column()
                .gap(px(10.))
                .on_key_down(move |event, window, cx| {
                    if event.keystroke.key == "enter" {
                        cx.stop_propagation();
                        entered.update(cx, |this, cx| this.put_link(window, cx));
                    }
                })
                .child(field(cx.text("mail.compose.linkText"), words, cx))
                .child(field(cx.text("mail.compose.linkUrl"), address, cx));
            form.child(fields).children(bad).child(foot)
        })
    }

    pub fn draw_emoji(&self, cx: &mut Context<Self>) -> Div {
        let trigger = tool(
            "insert-emoji button",
            "mood",
            cx.text("mail.compose.insertEmoji"),
            cx,
        );
        self.popover("insert-emoji", trigger, Menu::Emoji, cx, |this, _| {
            let glyphs = EMOJI.iter().enumerate().map(|(at, glyph)| {
                let this = this.clone();
                small_button(("emoji", at))
                    .ghost()
                    .size(px(36.))
                    .p_0()
                    .child(div().text_size(px(20.)).child(*glyph))
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| {
                            this.menu = None;
                            this.insert(glyph, window, cx);
                        });
                    })
                    .named(format!("emoji {at}"))
            });
            row()
                .flex_wrap()
                .gap(px(4.))
                // Six beside each other.
                .w(px(6. * 36. + 5. * 4.))
                .children(glyphs.collect::<Vec<_>>())
        })
    }

    /// The colors for what is behind the words, and beside them those for the words.
    fn draw_colors(&self, cx: &mut Context<Self>) -> Div {
        let icon = "format_color_text";
        let trigger = mark("color button", icon, cx.text("mail.compose.textColor"), cx);
        self.popover("color", trigger, Menu::Colors, cx, |this, cx| {
            let part = |name: &'static str, text: &str, colors: &'static [u32], cx: &App| {
                let pick = |color: Option<u32>| {
                    let this = this.clone();
                    move |window: &mut Window, cx: &mut App| {
                        this.update(cx, |this, cx| {
                            this.menu = None;
                            this.dress(window, cx, |look| match name {
                                "ink" => look.color = color,
                                _ => look.ground = color,
                            });
                        });
                    }
                };
                let paint = cx.paint();
                let swatches = colors.iter().map(|color| {
                    let choose = pick(Some(*color));
                    div()
                        .id(SharedString::from(format!("{name} {color:06x}")))
                        .relative()
                        .size(px(22.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(paint.divider_soft)
                        .hover(|swatch| swatch.border_color(paint.primary))
                        .bg(draw::solid(*color))
                        .cursor_pointer()
                        .role(gpui::Role::Button)
                        .aria_label(format!("{} #{color:06x}", cx.text(text)))
                        .on_click(move |_, window, cx| choose(window, cx))
                        .named(format!("{name} {color:06x}"))
                });
                let none = pick(None);
                column()
                    .gap(px(8.))
                    .child(
                        row()
                            .justify_between()
                            .gap(px(12.))
                            .child(quiet(cx.text(text), cx).font_weight(MEDIUM))
                            .child(
                                tiny_button(SharedString::from(format!("no {name}")))
                                    .ghost()
                                    .h(px(20.))
                                    .px(px(6.))
                                    .text_size(px(11.))
                                    .text_color(paint.primary)
                                    .label(cx.text("mail.compose.colorDefault"))
                                    .on_click(move |_, window, cx| none(window, cx))
                                    .named(format!("{name} none")),
                            ),
                    )
                    .child(
                        row()
                            .flex_wrap()
                            .gap(px(6.))
                            .w(px(5. * 22. + 4. * 6.))
                            .children(swatches.collect::<Vec<_>>()),
                    )
            };
            row()
                .items_start()
                .gap(px(14.))
                .child(part("ground", "mail.compose.highlightColor", &GROUNDS, cx))
                .child(part("ink", "mail.compose.textColor", &INKS, cx))
        })
    }

    /// The size of what is chosen.
    fn draw_size(&self, cx: &mut Context<Self>) -> Div {
        let look = self.rich.look_at(self.chosen(cx).end);
        let now = SIZES.iter().find(|(_, scale)| look.scale == *scale);
        let (now, _) = now.unwrap_or(&SIZES[1]);
        let words = |name: &str, cx: &App| cx.text(&format!("mail.compose.size.{name}"));
        let sizes = SIZES.map(|(name, scale)| (name, words(name, cx), look.scale == scale, scale));
        let view = cx.entity();
        let button = small_button("size")
            .ghost()
            .px(px(6.))
            .accessibility_label(cx.text("mail.compose.fontSize"))
            .tip(cx.text("mail.compose.fontSize"))
            .child(quiet(words(now, cx), cx).font_weight(MEDIUM))
            .child(symbol("arrow_drop_down").size(px(16.)));
        let button = button.dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
            sizes.iter().fold(menu, |menu, (name, label, on, scale)| {
                let (view, scale) = (view.clone(), *scale);
                let entry = menu_choice(*name, label.clone(), *on);
                menu.item(entry.on_click(move |_, window, cx| {
                    view.update(cx, |this, cx| {
                        this.dress(window, cx, |look| look.scale = scale);
                    });
                }))
            })
        });
        div().relative().named("size").child(button)
    }
    /// Where the lines of what is chosen stand.
    fn stand(&mut self, align: Align, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |rich, chosen| {
            for start in rich.lines(&chosen) {
                let end = start + rich.line_at(start).len();
                rich.set(start..end, |look| look.align = align);
            }
            chosen
        });
    }

    /// The bar with everything that formats.
    pub fn draw_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.bar {
            return None;
        }
        type Do = fn(&mut Editor, &mut Window, &mut Context<Editor>);
        let chosen = self.chosen(cx);
        let here = self.rich.lines(&chosen);
        let lines = |kind| {
            here.iter()
                .all(|at| rich::begin(self.rich.line_at(*at)).kind == kind)
        };
        let align = self.rich.look_at(chosen.end).align;
        let buttons: [(&'static str, &str, &str, bool, Do); 11] = [
            (
                "bold",
                "format_bold",
                "mail.compose.bold",
                self.looks(|look| look.bold, cx),
                |this, window, cx| this.turn(|look| &mut look.bold, window, cx),
            ),
            (
                "italic",
                "format_italic",
                "mail.compose.italic",
                self.looks(|look| look.italic, cx),
                |this, window, cx| this.turn(|look| &mut look.italic, window, cx),
            ),
            (
                "underline",
                "format_underlined",
                "mail.compose.underline",
                self.looks(|look| look.underline, cx),
                |this, window, cx| this.turn(|look| &mut look.underline, window, cx),
            ),
            (
                "strike",
                "strikethrough_s",
                "mail.compose.strikethrough",
                self.looks(|look| look.strike, cx),
                |this, window, cx| this.turn(|look| &mut look.strike, window, cx),
            ),
            (
                "align-left",
                "format_align_left",
                "mail.compose.alignLeft",
                align == Align::Start,
                |this, window, cx| this.stand(Align::Start, window, cx),
            ),
            (
                "align-center",
                "format_align_center",
                "mail.compose.alignCenter",
                align == Align::Center,
                |this, window, cx| this.stand(Align::Center, window, cx),
            ),
            (
                "align-right",
                "format_align_right",
                "mail.compose.alignRight",
                align == Align::End,
                |this, window, cx| this.stand(Align::End, window, cx),
            ),
            (
                "numbers",
                "format_list_numbered",
                "mail.compose.numberedList",
                lines(Kind::Number),
                |this, window, cx| this.turn_lines(Kind::Number, window, cx),
            ),
            (
                "bullets",
                "format_list_bulleted",
                "mail.compose.bulletedList",
                lines(Kind::Bullet),
                |this, window, cx| this.turn_lines(Kind::Bullet, window, cx),
            ),
            (
                "outdent",
                "format_indent_decrease",
                "mail.compose.decreaseIndent",
                false,
                |this, window, cx| this.change(window, cx, |rich, at| rich.indent(at, false)),
            ),
            (
                "indent",
                "format_indent_increase",
                "mail.compose.increaseIndent",
                false,
                |this, window, cx| this.change(window, cx, |rich, at| rich.indent(at, true)),
            ),
        ];
        let buttons = buttons.map(|(name, icon, text, on, act)| {
            held(mark(name, icon, cx.text(text), cx), on, cx)
                .on_click(cx.listener(move |this, _, window, cx| act(this, window, cx)))
                .named(name)
        });
        // As on the page, a letter and no picture: the closing quotation mark.
        let sign = div()
            .text_size(px(18.))
            .font_weight(FontWeight::BOLD)
            .font_family("Georgia")
            .child("\u{201d}");
        let quote = icon_mark("quote", sign, cx.text("mail.compose.quote"))
            .text_color(cx.paint().on_surface_variant);
        let quote = held(quote, lines(Kind::Quote), cx)
            .w(px(26.))
            .on_click(cx.listener(|this, _, window, cx| {
                this.turn_lines(Kind::Quote, window, cx);
            }))
            .named("quote");
        let [
            bold,
            italic,
            underline,
            strike,
            left,
            center,
            right,
            rest @ ..,
        ] = buttons;
        let undo = mark("undo-edit", "undo", cx.text("mail.compose.undo"), cx)
            .disabled(self.past.is_empty())
            .on_click(cx.listener(|this, _, window, cx| this.step(true, window, cx)))
            .named("undo-edit");
        let redo = mark("redo-edit", "redo", cx.text("mail.compose.redo"), cx)
            .disabled(self.future.is_empty())
            .on_click(cx.listener(|this, _, window, cx| this.step(false, window, cx)))
            .named("redo-edit");
        let clear = mark(
            "no-format",
            "format_clear",
            cx.text("mail.compose.removeFormatting"),
            cx,
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.dress(window, cx, |look| {
                *look = Look {
                    picture: look.picture,
                    kept: look.kept,
                    ..Look::default()
                };
            });
        }))
        .named("no-format");
        let paint = cx.paint();
        let gap = || {
            div()
                .flex_none()
                .mx(px(3.))
                .w(px(1.))
                .h(px(18.))
                .bg(paint.divider_soft)
        };
        Some(
            row()
                .relative()
                .flex_none()
                .flex_wrap()
                .mx(px(12.))
                .mt(px(4.))
                .px(px(6.))
                .py(px(4.))
                .gap(px(1.))
                .rounded(px(8.))
                .border_1()
                .border_color(paint.divider_soft)
                .bg(paint.surface)
                .shadow(lifted())
                .child(undo)
                .child(redo)
                .child(gap())
                .child(self.draw_size(cx))
                .child(gap())
                .children([bold, italic, underline, strike])
                .child(self.draw_colors(cx))
                .child(gap())
                .children([left, center, right])
                .child(gap())
                .children(rest)
                .child(quote)
                .child(clear)
                .named("format-bar")
                .into_any_element(),
        )
    }
}

/// One of the buttons under the mail, which put something into it.
pub fn tool(name: &'static str, icon: &str, words: SharedString, cx: &App) -> Button {
    icon_button(name, icon, words)
        .size(px(TOOL))
        .text_color(cx.paint().on_surface_variant)
}
/// One of the bar, where many stand in a line.
fn mark(name: &'static str, icon: &str, words: SharedString, cx: &App) -> Button {
    icon_button(name, icon, words)
        .text_color(cx.paint().on_surface_variant)
        .w(px(26.))
        .icon(symbol(icon).min_size(px(16.)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_leads_to_a_page_or_a_person() {
        assert_eq!(safe_link("example.com/a").unwrap(), "https://example.com/a");
        assert_eq!(
            safe_link("ada@example.com").unwrap(),
            "mailto:ada@example.com"
        );
        assert_eq!(
            safe_link(" https://a.example ").unwrap(),
            "https://a.example"
        );
        for bad in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,x",
            "words",
            "a b.c",
            "https://",
        ] {
            assert_eq!(safe_link(bad), None, "{bad}");
        }
    }
}

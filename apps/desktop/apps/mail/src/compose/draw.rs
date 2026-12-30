//! How the mail that is being written stands on the screen: at the bottom right, small in the corner, or over the whole
//! window.

use super::{Composer, Kept, Mode, Size, cards::warning, editor::tool};
use crate::{
    reading::letter::{Letter, Source},
    told,
};
use gpui::{
    AnyElement, BoxShadow, Context, Div, Entity, ExternalPaths, Focusable, IntoElement, Render,
    Window, div, prelude::*, px,
};
use gpui_component::{
    ActiveTheme, WindowExt,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};
use ows_ui::{
    MEDIUM, Named, Paints, Sides, Words,
    parts::{
        Waits, Worded, bare_input, button, column, glyph, held, icon_button, quiet, row, shade,
        small_button, waiting,
    },
    pick::{People, small_choice_button},
    shortcuts::Key,
};

gpui::actions!(mail_compose, [Send, Leave]);
const CONTEXT: &str = "MailComposer";
/// Where the names of the lines, the subject and the letter itself begin.
const EDGE: f32 = 16.;
/// How high a line over the letter is, with the hairline under it.
const LINE: f32 = 40.;
/// How far the mail stands from the corner of the window.
const APART: f32 = 16.;

pub fn keys(cx: &mut gpui::App) {
    cx.bind_keys([
        gpui::KeyBinding::new(Key::SendMail.binding(), Send, Some(CONTEXT)),
        gpui::KeyBinding::new("escape", Leave, Some(CONTEXT)),
    ]);
    super::editor::keys(cx);
}

impl Composer {
    fn title(&self, cx: &Context<Self>) -> gpui::SharedString {
        let subject = self.subject.read(cx).value();
        if !subject.trim().is_empty() {
            return subject;
        }
        cx.text(match &self.mode {
            Mode::New => "mail.compose.title.new",
            Mode::Reply { all: false, .. } => "mail.compose.title.reply",
            Mode::Reply { .. } => "mail.compose.title.replyAll",
            Mode::Forward(_) => "mail.compose.title.forward",
            Mode::Draft { .. } => "mail.compose.title.draft",
        })
    }
    fn resize(&mut self, size: Size, cx: &mut Context<Self>) {
        self.size = size;
        cx.notify();
    }

    fn draw_head(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let small = self.size == Size::Small;
        let full = self.size == Size::Full;
        let (less, words) = if small {
            (Size::Docked, "mail.compose.restore")
        } else {
            (Size::Small, "mail.compose.minimize")
        };
        let less = icon_button(
            "minimize",
            // The sign with the line in its middle, as high as those of its neighbors.
            "remove",
            cx.text(words),
        )
        .text_color(paint.on_surface_variant)
        .on_click(cx.listener(move |this, _, _, cx| this.resize(less, cx)))
        .named("minimize");
        let (more, icon, words) = if full {
            (Size::Docked, "fullscreen_exit", "mail.compose.collapse")
        } else {
            (Size::Full, "fullscreen", "mail.compose.expand")
        };
        let more = icon_button("expand", icon, cx.text(words))
            .text_color(paint.on_surface_variant)
            .on_click(cx.listener(move |this, _, _, cx| this.resize(more, cx)))
            .named("expand");
        let close = icon_button("save-close", "close", cx.text("mail.compose.saveClose"))
            .text_color(paint.on_surface_variant)
            .on_click(cx.listener(|this, _, window, cx| this.ask_close(window, cx)))
            .named("save-close");
        row()
            .flex_none()
            .h(px(LINE))
            .ps(px(EDGE))
            .pe(px(8.))
            .gap(px(4.))
            .bg(paint.surface_tonal)
            .child(
                div()
                    .id("compose-title")
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(MEDIUM)
                    .child(ows_ui::cut::cut(self.title(cx)))
                    .when(small, |title| {
                        title
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.resize(Size::Docked, cx)))
                    })
                    .named("compose-title"),
            )
            .child(less)
            .child(more)
            .child(close)
    }

    /// A line over the letter: its name, and what is in it on the same line of writing. It grows with what is in it.
    fn line(&self, label: &str, cx: &Context<Self>, inside: impl IntoElement) -> Div {
        let paint = cx.paint();
        row()
            .items_start()
            .gap(px(8.))
            .border_b_1()
            .border_color(paint.divider_soft)
            .child(
                row()
                    .flex_none()
                    .min_w(px(32.))
                    .h(px(LINE - 1.))
                    .text_color(paint.on_surface_variant)
                    .says(cx.text(label)),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .min_h(px(LINE - 1.))
                    .py(px(3.))
                    .child(div().flex_1().min_w_0().child(inside)),
            )
    }
    /// What can be added to a line, at its end: no value of its own, and so it stands back.
    fn aside(&self, name: &'static str, text: &str, cx: &Context<Self>) -> Button {
        small_button(name)
            .ghost()
            .px(px(8.))
            .text_color(cx.paint().on_surface_variant)
            .worded(cx.text(text))
    }
    fn draw_people(
        &self,
        name: &'static str,
        label: &str,
        people: &Entity<People>,
        cx: &mut Context<Self>,
    ) -> Div {
        let none = people.read(cx).chosen().is_empty();
        let field = div().relative().child(people.clone()).named(name);
        // What is typed begins where the values of the other lines do, and not where a field's frame would.
        self.line(label, cx, field.when(none, |field| field.ms(px(-10.))))
    }

    /// From which address, or in the name of which group, and whether each gets a mail of their own.
    fn draw_from(&self, cx: &mut Context<Self>) -> Div {
        let own = self.of_mailbox(cx, |mailbox| match mailbox.name.trim() {
            "" => mailbox.address.clone(),
            name => format!("{name} <{}>", mailbox.address),
        });
        let own = own.unwrap_or_else(|| self.mailbox.clone());
        let from = if self.identities.is_empty() || self.merge.is_some() {
            div()
                .truncate()
                .child(ows_ui::cut::cut(own))
                .into_any_element()
        } else {
            let inside = cx.text("mail.routing.internalBadge");
            let groups = self.identities.iter().map(|group| {
                let label = format!("{} <{}>", group.name, group.address);
                let label = if group.outbound {
                    label
                } else {
                    format!("{label} \u{b7} {inside}")
                };
                (Some(group.id.clone()), label.into())
            });
            let choices = std::iter::once((None, own.into())).chain(groups).collect();
            let view = cx.entity();
            small_choice_button("from", &self.group, choices, move |group, _, cx| {
                view.update(cx, |this, cx| {
                    this.group = group;
                    this.touch(cx);
                });
            })
            .into_any_element()
        };
        let may = matches!(&self.mode, Mode::New | Mode::Draft { answers: false });
        let merges = self.merge.is_some();
        let many = (may && self.group.is_none()).then(|| {
            let words = if merges {
                "mail.merge.standardMode"
            } else {
                "mail.merge.toggle"
            };
            let turn = self
                .aside("merge-mode", words, cx)
                // Its words end where the lines do.
                .me(px(-8.))
                .text_color(cx.paint().primary)
                .icon(glyph("group").size(px(16.)))
                .on_click(cx.listener(|this, _, window, cx| this.turn_merge(window, cx)));
            held(turn, merges, cx).named("merge-mode")
        });
        let inside = row()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().child(from))
            .children(many);
        self.line("mail.compose.from", cx, inside)
    }
    fn draw_recipients(&self, cx: &mut Context<Self>) -> Vec<Div> {
        if self.merge.is_some() {
            let merge = self.draw_merge(cx);
            return merge.map(|merge| merge.my(px(8.))).into_iter().collect();
        }
        let copy = |name: &'static str, text: &str, turn: fn(&mut Self) -> Entity<People>| {
            self.aside(name, text, cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    turn(this).focus_handle(cx).focus(window, cx);
                    cx.notify();
                }))
                .named(name)
        };
        let cc = (!self.shows_cc).then(|| {
            copy("add-cc", "mail.compose.cc", |this| {
                this.shows_cc = true;
                this.cc.clone()
            })
        });
        let bcc = (!self.shows_bcc).then(|| {
            copy("add-bcc", "mail.compose.bcc", |this| {
                this.shows_bcc = true;
                this.bcc.clone()
            })
        });
        let to = self.draw_people("to", "mail.compose.to", &self.to, cx);
        let copies = row().flex_none().h(px(LINE - 1.)).me(px(-8.));
        let copies = copies.children(cc).children(bcc);
        let mut lines = vec![to.child(copies)];
        if self.shows_cc {
            lines.push(self.draw_people("cc", "mail.compose.cc", &self.cc, cx));
        }
        if self.shows_bcc {
            lines.push(self.draw_people("bcc", "mail.compose.bcc", &self.bcc, cx));
        }
        lines
    }

    /// What is worth knowing before it goes.
    fn draw_warnings(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let mut notes = vec![];
        // A mail server on this computer delivers only to its own names.
        let own = self.of_mailbox(cx, |mailbox| mailbox.provider == "native") == Some(true);
        let test = self
            .status
            .as_ref()
            .is_some_and(|status| status.mode == "test");
        let gateway = self
            .status
            .as_ref()
            .is_some_and(|status| status.gateway_enabled == Some(true));
        if own && test && !gateway && is_test(&self.mailbox) {
            let all = self.everyone(cx).into_iter();
            let outside = all.filter(|one| told::is_address(one) && !is_test(one));
            let outside: Vec<_> = outside.collect();
            if !outside.is_empty() {
                let given = [("addresses", (&outside.join(", ")).into())];
                notes.push(warning(
                    cx.text_with("mail.compose.localTestWarning", &given),
                    cx,
                ));
            }
        }
        if self.lost {
            notes.push(warning(cx.text("mail.compose.layoutLost"), cx));
        }
        notes
    }
    /// What the server adds to it.
    fn draw_notes(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let mut notes = vec![];
        let quoted = match &self.mode {
            Mode::Reply { .. } => Some("mail.compose.quoteNote"),
            Mode::Forward(_) => Some("mail.compose.forwardNote"),
            _ => None,
        };
        notes.extend(quoted.map(|text| quiet(cx.text(text), cx)));
        let footer = self
            .status
            .as_ref()
            .and_then(|status| status.legal_signature.clone());
        notes.extend(
            footer
                .filter(|footer| !footer.trim().is_empty())
                .map(|footer| {
                    column()
                        .relative()
                        .gap(px(2.))
                        .p(px(12.))
                        .rounded(px(6.))
                        .bg(cx.paint().surface_container)
                        .child(quiet(cx.text("mail.legal.noticeTitle"), cx))
                        .says(footer)
                        .named("legal")
                }),
        );
        notes
    }

    /// Shows the mail as those who get it see it.
    fn show_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (text, html) = self.body(cx);
        let source = Source::default();
        let letter = cx.new(|_| Letter::new(source, html, text, 0));
        let subject = self.subject.read(cx).value();
        window.open_dialog(cx, move |dialog, _, cx| {
            let title = if subject.is_empty() {
                cx.text("mail.web.noSubject")
            } else {
                subject.clone()
            };
            crate::framed(dialog, title, 640.).child(
                div()
                    .relative()
                    .max_h(px(480.))
                    .overflow_y_scrollbar()
                    .child(letter.clone())
                    .named("preview"),
            )
        });
    }

    fn draw_foot(&mut self, cx: &mut Context<Self>) -> Div {
        let merges = self.merge.is_some();
        let words = match (self.sending, self.again, merges) {
            (true, ..) => "mail.compose.sending",
            (_, true, _) => "mail.compose.tryAgain",
            (_, _, true) => "mail.merge.sendAll",
            _ => "mail.compose.send",
        };
        let send = button("send")
            .primary()
            .min_w(px(72.))
            .px(px(20.))
            .loading(self.sending)
            .waits(self.sending || self.opening, cx)
            .label(cx.text(words))
            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
            .named("send");
        type Do = fn(&mut Composer, &mut Window, &mut Context<Composer>);
        let tools: [(&'static str, &str, &str, bool, Do); 3] = [
            (
                "insert-drive",
                "hard_drive",
                "mail.compose.insertFiles",
                true,
                Self::ask_drive,
            ),
            (
                "insert-picture",
                "image",
                "mail.compose.insertPhoto",
                true,
                Self::ask_pictures,
            ),
            (
                "preview",
                "visibility",
                "mail.compose.preview",
                // Only for what the field itself cannot show.
                !merges && self.editor.read(cx).hides(),
                Self::show_preview,
            ),
        ];
        let tools = tools.map(|(name, icon, text, shown, act)| {
            shown.then(|| {
                tool(name, icon, cx.text(text), cx)
                    .on_click(cx.listener(move |this, _, window, cx| act(this, window, cx)))
                    .named(name)
            })
        });
        let attach = tool("attach", "attach_file", cx.text("mail.compose.attach"), cx)
            .on_click(cx.listener(|this, _, window, cx| this.ask_files(window, cx)))
            .named("attach");
        // Each of many gets plain text.
        let (turn, link, emoji) = self.editor.update(cx, |editor, cx| {
            let rich = (!merges).then(|| (editor.draw_turn(cx), editor.draw_link(cx)));
            let (turn, link) = rich.unzip();
            (turn, link, editor.draw_emoji(cx))
        });
        let kept = match &self.kept {
            Kept::Not => None,
            Kept::Going => Some(cx.text("mail.compose.saving")),
            Kept::Done if self.changed => None,
            Kept::Done => Some(cx.text("mail.compose.saved")),
            Kept::Failed(error) => {
                let reason = [("reason", cx.problem(error).to_string().into())];
                Some(cx.text_with("mail.compose.notSaved", &reason))
            }
        };
        let kept = kept.map(|words| quiet(words, cx).min_w_0().truncate().named("kept"));
        let discard = tool("discard", "delete", cx.text("mail.compose.discard"), cx)
            .on_click(cx.listener(|this, _, window, cx| this.ask_discard(window, cx)))
            .named("discard");
        row()
            .flex_none()
            .gap(px(4.))
            .px(px(EDGE))
            .pt(px(10.))
            .pb(px(12.))
            .child(div().me(px(6.)).child(send))
            .children(turn)
            .child(attach)
            .children(link)
            .child(emoji)
            .children(tools.into_iter().flatten())
            .children(self.draw_help_button(cx))
            .child(div().flex_1())
            .children(kept)
            .child(discard)
    }

    fn draw_inside(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.opening {
            return div().flex_1().child(waiting(cx)).into_any_element();
        }
        let from = self.draw_from(cx);
        let recipients = self.draw_recipients(cx);
        let subject = bare_input(&self.subject, cx)
            .appearance(false)
            .aria_label(cx.text("mail.compose.subject"))
            .h(px(32.))
            .p_0()
            .text_size(px(14.));
        // It has no name before it: the field says what it is until something stands in it.
        let subject = row()
            .relative()
            .min_h(px(LINE))
            .border_b_1()
            .border_color(cx.paint().divider_soft)
            .child(subject)
            .named("subject");
        let warnings = self.draw_warnings(cx);
        let warnings: Vec<_> = warnings.into_iter().map(|one| one.mt(px(8.))).collect();
        let notes = self.draw_notes(cx);
        let writing = self.draw_writing(cx);
        let (files, cards) = (self.draw_files(cx), self.draw_cards(cx));
        let problem = self.problem.clone().map(|problem| {
            div()
                .px(px(16.))
                .py(px(6.))
                .text_color(cx.paint().error)
                .says(problem)
                .named("problem")
        });
        let plain = self.merge.is_none();
        let bar = self
            .editor
            .update(cx, |editor, cx| editor.draw_bar(cx))
            .filter(|_| plain);
        let fields = column()
            .id("compose-fields")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .child(
                column()
                    .flex_none()
                    .px(px(EDGE))
                    .child(from)
                    .children(recipients)
                    .child(subject)
                    .children(warnings),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(200.))
                    // The field of the letter has ten points of its own around its words.
                    .px(px(EDGE - 10.))
                    .pt(px(4.))
                    .child(self.editor.clone()),
            )
            .child(
                column()
                    .flex_none()
                    .gap(px(8.))
                    .px(px(EDGE))
                    .pb(px(12.))
                    .children(notes)
                    .children(files)
                    .children(cards),
            );
        // The help lies over the mail and ends above its bars, however long a proposal is.
        let over = writing.map(|writing| {
            column()
                .absolute()
                .inset_0()
                .justify_to_end()
                .px(px(EDGE))
                .pb(px(4.))
                .child(writing)
        });
        column()
            .flex_1()
            .min_h_0()
            .child(
                column()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(fields)
                    .children(over),
            )
            .children(problem)
            .children(bar)
            .child(self.draw_foot(cx))
            .into_any_element()
    }
}

/// The shadow all around the mail, which lies over the page and not in it: a page of the same white is right beside it.
fn floating() -> Vec<BoxShadow> {
    vec![
        shade(8., 32., gpui::black().opacity(0.2)),
        shade(0., 6., gpui::black().opacity(0.14)),
    ]
}

/// Whether an address belongs to the domain of a mail server on trial.
fn is_test(address: &str) -> bool {
    let host = address.trim().rsplit_once('@').map(|(_, host)| host);
    host.is_some_and(|host| host.eq_ignore_ascii_case("openworkspace.test"))
}

impl Render for Composer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let small = self.size == Size::Small;
        let full = self.size == Size::Full;
        let head = self.draw_head(cx);
        let inside = (!small).then(|| self.draw_inside(cx));
        let sheet = column()
            .relative()
            .key_context(CONTEXT)
            .occlude()
            .overflow_hidden()
            .bg(paint.surface)
            .border_1()
            .border_color(paint.divider_soft)
            .shadow(floating())
            .on_action(cx.listener(|this, _: &Send, window, cx| this.send(window, cx)))
            .on_action(cx.listener(|this, _: &Leave, window, cx| this.ask_close(window, cx)))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.attach(paths.paths().to_vec(), window, cx);
            }))
            .child(head)
            .children(inside)
            .named("composer");
        let place = div().absolute().size_full().top_0().at_start().along();
        if full {
            // What is behind it does not answer while it takes the window.
            // Wider than this, the lines of a mail are hard to follow.
            let sheet = sheet.size_full().max_w(px(1040.)).max_h(px(820.));
            let sheet = sheet.rounded(px(16.));
            return place
                .occlude()
                .items_center()
                .justify_center()
                .p(px(32.))
                .bg(cx.theme().overlay)
                .child(sheet);
        }
        let sheet = sheet.rounded(px(16.)).max_w_full();
        let sheet = if small {
            sheet.w(px(268.))
        } else {
            sheet.w(px(600.)).h(px(620.)).max_h_full()
        };
        place.items_end().justify_to_end().p(px(APART)).child(sheet)
    }
}

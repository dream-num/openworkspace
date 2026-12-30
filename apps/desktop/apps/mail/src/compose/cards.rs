//! Files of Drive a mail speaks of: only their names and links go out. Whoever could not open one is named before the
//! mail goes, and can be given access.

mod picker;

use super::{
    Composer,
    attach::{line, way},
    rich::Rich,
};
use crate::known::Reader;
use gpui::{AppContext, Context, Div, Render, SharedString, Window, div, prelude::*, px};
use gpui_component::button::ButtonVariants;
use ows_api::mail::{CardCheck, CardCheckInput, CardCheckOutput, StatusGet, StatusGetInput};
use ows_client::{
    CallError,
    transfer::{self, media_type},
};
use ows_ui::{
    Answer, Calls, Named, Paints, Sides, Words, kind,
    parts::{Ask, Worded, column, icon_button, quiet, row, small_button, symbol},
    pick::{choice_button, small_choice_button},
    radio::{Radio, RadioGroup},
    share::{Shared, manage},
};
use picker::Picker;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

/// How long after the last change of whom it goes to the files are looked at.
const PAUSE: Duration = Duration::from_millis(700);
const ROLES: [&str; 3] = ["viewer", "commenter", "editor"];

#[derive(Clone)]
pub struct Card {
    pub file: String,
    pub name: String,
    /// What kind of file it is. One from a draft that was opened again does not say.
    kind: Option<String>,
    /// Whether a copy of it can go as an attachment.
    copies: bool,
    pub(super) copying: bool,
    check: Option<Result<CardCheckOutput, CallError>>,
}
impl Card {
    fn named(file: String, name: String) -> Self {
        // Only what was uploaded has bytes to attach. Whether one may take them Drive says when asked.
        let copies = media_type(&name).is_some();
        Self {
            file,
            name,
            kind: None,
            copies,
            copying: false,
            check: None,
        }
    }
    /// A file that was shared from elsewhere: its id, its name and its kind.
    pub fn shared((file, name, kind): (String, String, String)) -> Self {
        Self {
            copies: kind == "upload",
            kind: Some(kind),
            ..Self::named(file, name)
        }
    }
    fn link(&self, origin: &str) -> String {
        format!("{origin}/#/file/{}", self.file)
    }
    fn line(&self) -> String {
        self.name.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    fn of_whom(&self, access: &str) -> Vec<&Reader> {
        let Some(Ok(check)) = &self.check else {
            return vec![];
        };
        check
            .recipients
            .iter()
            .filter(|one| one.access == access)
            .collect()
    }
    fn is_open(&self) -> bool {
        ["no_access", "unknown", "outside"]
            .iter()
            .all(|access| self.of_whom(access).is_empty())
    }
    /// Whether Drive's dialog can open it to somebody whom the mail goes to.
    fn can_be_opened(&self) -> bool {
        let share = matches!(&self.check, Some(Ok(check)) if check.share);
        let shut = self.of_whom("no_access");
        let outside = ["unknown", "outside"].iter();
        share
            && (shut.iter().any(|one| one.shareable != Some(false))
                || outside
                    .clone()
                    .any(|access| !self.of_whom(access).is_empty()))
    }
    /// Who can be given access from here.
    fn grants(&self) -> Vec<String> {
        let share = matches!(&self.check, Some(Ok(check)) if check.share);
        let shut = self.of_whom("no_access");
        let can = shut
            .iter()
            .filter(|one| share && one.shareable != Some(false));
        can.filter_map(|one| one.user.clone()).collect()
    }
}

/// The body with the cards under it, as those who get it read them.
pub fn added(
    text: &str,
    html: Option<String>,
    cards: &[Card],
    origin: &str,
) -> (String, Option<String>) {
    if cards.is_empty() {
        return (text.to_owned(), html);
    }
    let lines = cards
        .iter()
        .map(|card| format!("{}\n{}", card.line(), card.link(origin)));
    let lines: Vec<_> = std::iter::once(text.to_owned()).chain(lines).collect();
    let html = html.map(|html| {
        let links = cards.iter().map(|card| {
            let (link, name) = (escaped(&card.link(origin)), escaped(&card.line()));
            format!(
                r#"<p><a href="{link}" target="_blank" rel="noopener noreferrer">{name}</a></p>"#
            )
        });
        html + &links.collect::<String>()
    });
    (lines.join("\n\n") + "\n", html)
}
fn escaped(words: &str) -> String {
    let words = words.replace('&', "&amp;").replace('<', "&lt;");
    words.replace('>', "&gt;").replace('"', "&quot;")
}

/// Takes the cards that stand under a kept draft off its text again.
pub fn taken_off(rich: &mut Rich, origin: &str) -> Vec<Card> {
    let start = format!("{origin}/#/file/");
    let file = |link: &str| {
        let file = link.strip_prefix(&start)?;
        let plain = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
        (!file.is_empty() && file.chars().all(plain)).then(|| file.to_owned())
    };
    let mut cards = vec![];
    loop {
        let text = rich.text.trim_end();
        let at = text.rfind('\n').map_or(0, |at| at + 1);
        let last = &text[at..];
        // In a formatted mail the name itself is the link.
        let linked = rich.look_of(at).link.as_deref().and_then(file);
        let (start, name, file) = match (linked, file(last)) {
            (Some(file), _) => (at, last.to_owned(), file),
            (None, Some(file)) if at > 0 => {
                let before = &text[..at - 1];
                let start = before.rfind('\n').map_or(0, |at| at + 1);
                (start, before[start..].to_owned(), file)
            }
            _ => break,
        };
        if name.trim().is_empty() {
            break;
        }
        let end = rich.text[..start].trim_end_matches('\n').len();
        cards.push(Card::named(file, name));
        rich.replace(end..rich.text.len(), "", super::rich::Look::default());
    }
    cards.reverse();
    cards
}

/// A file the picker found.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Hit {
    id: String,
    name: String,
    kind: String,
}

impl Composer {
    /// Asks the workspace who of the recipients can open each card, a moment after the last change.
    pub(super) fn check_cards(&mut self, cx: &mut Context<Self>) {
        if self.cards.is_empty() {
            return;
        }
        self.checking = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update(cx, |this, cx| {
                for card in &this.cards {
                    this.check_card(card.file.clone(), cx);
                }
            });
        }));
    }
    fn check_card(&self, file: String, cx: &mut Context<Self>) {
        let input = CardCheckInput {
            file: file.clone(),
            mailbox: self.mailbox.clone(),
            recipients: self.everyone(cx),
        };
        if input.recipients.is_empty() {
            return;
        }
        cx.call::<CardCheck>(input, move |this, answer, cx| {
            if let Some(card) = this.cards.iter_mut().find(|card| card.file == file) {
                card.check = Some(answer);
                cx.notify();
            }
        });
    }

    /// Before it goes: whoever cannot open a card is named, and can be given access.
    pub(super) fn ask_cards(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.cards.is_empty() {
            return self.let_go(cx);
        }
        self.sending = true;
        let (mailbox, recipients) = (self.mailbox.clone(), self.everyone(cx));
        let files: Vec<_> = self.cards.iter().map(|card| card.file.clone()).collect();
        let ask = move |api: ows_client::Api| -> Answer<Vec<CardCheckOutput>> {
            let checks = files.into_iter().map(|file| {
                api.call::<CardCheck>(&CardCheckInput {
                    file,
                    mailbox: mailbox.clone(),
                    recipients: recipients.clone(),
                })
            });
            checks.collect()
        };
        let window = window.window_handle();
        cx.work(ask, move |this, answer, cx| {
            this.sending = false;
            cx.notify();
            match answer {
                Ok(checks) => {
                    for (card, check) in this.cards.iter_mut().zip(checks) {
                        card.check = Some(Ok(check));
                    }
                    if this.cards.iter().all(Card::is_open) {
                        return this.let_go(cx);
                    }
                    let this = cx.entity();
                    cx.defer(move |cx| {
                        let _ = window.update(cx, |_, window, cx| {
                            this.update(cx, |this, cx| this.ask_access(window, cx));
                        });
                    });
                }
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
        });
        cx.notify();
    }

    /// Names who cannot open what, and offers to give them access. The mail goes after that.
    fn ask_access(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shut: Vec<_> = self
            .cards
            .iter()
            .filter(|card| !card.is_open())
            .cloned()
            .collect();
        let can = shut.iter().any(|card| !card.grants().is_empty());
        let access = cx.new(|_| Access {
            shares: can,
            can,
            role: ROLES[0],
            cards: shut,
        });
        let title = if can {
            "mail.files.shareTitle"
        } else {
            "mail.files.shutTitle"
        };
        let (shown, view) = (access.clone(), cx.entity().downgrade());
        Ask::new(cx.text(title), cx.text("mail.compose.send"))
            .width(520.)
            .open(
                move |_, _| shown.clone().into_any_element(),
                move |_, cx| {
                    let access = access.read(cx);
                    let role = access.role;
                    let grants = access
                        .cards
                        .iter()
                        .filter(|_| access.shares)
                        .flat_map(|card| {
                            let users = card.grants().into_iter();
                            users.map(|user| (card.file.clone(), user))
                        });
                    let grants: Vec<_> = grants.collect();
                    let _ = view.update(cx, |this, cx| this.grant(grants, role, cx));
                    true
                },
                window,
                cx,
            );
    }
    fn grant(&mut self, grants: Vec<(String, String)>, role: &'static str, cx: &mut Context<Self>) {
        if grants.is_empty() {
            return self.let_go(cx);
        }
        self.sending = true;
        let give = move |api: ows_client::Api| -> Answer<()> {
            for (file, user) in grants {
                let subject = json!({ "kind": "user", "id": user });
                let input = json!({ "id": file, "subject": subject, "role": role });
                api.call_value("drive.access.grant", &input)?;
            }
            Ok(())
        };
        cx.work(give, move |this, answer, cx| {
            this.sending = false;
            match answer {
                Ok(()) => this.let_go(cx),
                Err(error) => this.problem = Some(cx.problem(&error)),
            }
            cx.notify();
        });
        cx.notify();
    }

    /// Takes the bytes of a file along in place of its link.
    pub(super) fn attach_copy(&mut self, file: String, cx: &mut Context<Self>) {
        let Some(card) = self.cards.iter_mut().find(|card| card.file == file) else {
            return;
        };
        card.copying = true;
        let used: i64 = self.files.iter().map(|file| file.size).sum();
        let route = transfer::content_of(&file);
        let metadata = format!("/workspace-api/files/{file}");
        cx.work(
            move |api| {
                // The mailbox can open before its limits arrive. Read the current policy before taking bytes.
                let status = api.call::<StatusGet>(&StatusGetInput {}).ok()?;
                let left = Self::limit(Some(&status)).saturating_sub(used);
                if left <= 0 {
                    return None;
                }
                // A menu or a restored draft can outlive permission to take a copy.
                let now = api.get::<serde_json::Value>(&metadata).ok()?;
                if now["kind"] != "upload"
                    || now["protected"] == true
                    || !now["source"].is_null()
                    || now["capabilities"]["canDownload"] != true
                    || now["size"].as_i64().is_some_and(|size| size > left)
                {
                    return None;
                }
                let (kind, bytes) = api.bytes(&route, left as u64).ok()?;
                Some((status, kind, bytes))
            },
            move |this, answer, cx| {
                let Some(at) = this.cards.iter().position(|card| card.file == file) else {
                    return;
                };
                this.cards[at].copying = false;
                let name = this.cards[at].name.clone();
                match answer {
                    Some((status, kind, bytes)) => {
                        this.status = Some(status);
                        if this.has_room(bytes.len() as i64, cx) {
                            this.cards.remove(at);
                            this.add_read(name, Some(kind), &bytes, cx);
                        }
                    }
                    None => {
                        let given = [("name", (&name).into())];
                        this.problem = Some(cx.text_with("mail.compose.copyFailed", &given));
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    fn add_cards(&mut self, hits: Vec<Hit>, cx: &mut Context<Self>) {
        for hit in hits {
            if !self.cards.iter().any(|card| card.file == hit.id) {
                self.cards.push(Card::shared((hit.id, hit.name, hit.kind)));
            }
        }
        self.touch(cx);
        self.check_cards(cx);
    }

    /// Asks for files of Drive, found by name or sent there now.
    pub(super) fn ask_drive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mailbox = self.mailbox.clone();
        let picker = cx.new(|cx| Picker::new(mailbox, window, cx));
        let (shown, view) = (picker.clone(), cx.entity().downgrade());
        Ask::new(
            cx.text("mail.compose.insertFiles"),
            cx.text("mail.compose.insert"),
        )
        .width(560.)
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |_, cx| {
                let chosen = picker.read(cx).chosen.clone();
                let there = !chosen.is_empty();
                let _ = view.update(cx, |this, cx| this.add_cards(chosen, cx));
                there
            },
            window,
            cx,
        );
    }

    pub(super) fn draw_cards(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.cards.is_empty() {
            return None;
        }
        let cards: Vec<_> = self
            .cards
            .iter()
            .map(|card| self.draw_card(card, cx))
            .collect();
        Some(column().gap(px(8.)).children(cards))
    }
    /// The file for Drive's dialog. Once that closes it is asked again who can open the files.
    fn shared(&self, card: &Card, cx: &mut Context<Self>) -> Shared {
        let kind = card.kind.clone().unwrap_or_default();
        let view = cx.entity().downgrade();
        Shared::new(&card.file, kind, &card.name).closed(move |_, cx| {
            let _ = view.update(cx, |this, cx| {
                for card in &mut this.cards {
                    card.check = None;
                }
                this.check_cards(cx);
                cx.notify();
            });
        })
    }
    fn draw_card(&self, card: &Card, cx: &mut Context<Self>) -> Div {
        let (file, name) = (card.file.clone(), card.name.clone());
        let named = [("name", (&name).into())];
        let away = {
            let file = file.clone();
            icon_button(
                SharedString::from(format!("take-card {file}")),
                "close",
                cx.text_with("mail.compose.removeCard", &named),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cards.retain(|card| card.file != file);
                this.touch(cx);
            }))
            .named(format!("take-out {name}"))
        };
        let icon = kind::mark(
            kind::of(card.kind.as_deref().unwrap_or_default(), &name),
            20.,
            cx,
        );
        let link = if card.copying {
            "mail.compose.attaching"
        } else {
            "mail.compose.driveLink"
        };
        // It goes as a link, and one that may be copied can go as a file.
        let how = if card.copies && !card.copying {
            let (view, file) = (cx.entity(), file.clone());
            let ways = vec![
                (false, cx.text(link)),
                (true, cx.text("mail.compose.attachCopy")),
            ];
            small_choice_button(format!("way {name}"), &false, ways, move |copy, _, cx| {
                if copy {
                    view.update(cx, |this, cx| this.attach_copy(file.clone(), cx));
                }
            })
        } else {
            way(cx.text(link), cx).text_color(cx.paint().primary)
        };
        let warnings = [
            ("no_access", "mail.compose.cannotOpenFile"),
            ("unknown", "mail.compose.unknownAccess"),
            ("outside", "mail.compose.outside"),
        ];
        let warnings = warnings.into_iter().filter_map(|(access, text)| {
            let all = card.of_whom(access);
            let all: Vec<_> = all.iter().map(|one| one.address.as_str()).collect();
            let given = [("addresses", (&all.join(", ")).into())];
            (!all.is_empty()).then(|| careful(cx.text_with(text, &given), cx))
        });
        let warnings: Vec<_> = warnings.collect();
        let failed = match &card.check {
            Some(Err(error)) => Some(quiet(cx.problem(error), cx)),
            _ => None,
        };
        let share = card.can_be_opened().then(|| {
            let shared = self.shared(card, cx);
            small_button(SharedString::from(format!("share {}", card.file)))
                .ghost()
                .text_color(cx.paint().primary)
                .worded(cx.text("mail.compose.shareInDrive"))
                .on_click(move |_, window, cx| manage(shared.clone(), window, cx))
                .named(format!("share {name}"))
        });
        column()
            .relative()
            .gap(px(4.))
            .child(line(icon, &name, cx).child(how).child(away))
            .children(failed)
            .children(warnings)
            .children(share.map(|share| row().child(share)))
            .named(format!("card {name}"))
    }
}

/// What to know before it goes, on a ground of its own.
pub(super) fn warning(words: SharedString, cx: &gpui::App) -> Div {
    let paint = cx.paint();
    row()
        .items_start()
        .gap(px(8.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(paint.warning_container)
        .text_color(paint.on_warning_container)
        .text_size(px(12.))
        .line_height(px(18.))
        .child(symbol("error").size(px(16.)).mt(px(1.)))
        .child(div().flex_1().min_w_0().says(words))
}
/// The same under a file, as a line.
fn careful(words: SharedString, cx: &gpui::App) -> Div {
    row()
        .items_start()
        .gap(px(6.))
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.paint().warning)
        .child(symbol("error").size(px(16.)).mt(px(1.)))
        .child(div().flex_1().min_w_0().says(words))
}

/// Who cannot open the files, and what to do about it.
struct Access {
    cards: Vec<Card>,
    can: bool,
    shares: bool,
    role: &'static str,
}
impl Render for Access {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shut = self.cards.iter().flat_map(|card| {
            let line = |access: &str, text: &str| {
                let all = card.of_whom(access);
                let people: Vec<_> = all.iter().map(|one| one.address.as_str()).collect();
                let given = [
                    ("name", (&card.name).into()),
                    ("people", (&people.join(", ")).into()),
                ];
                (!all.is_empty()).then(|| cx.text_with(text, &given))
            };
            [
                line("no_access", "mail.files.cannotOpen"),
                line("unknown", "mail.files.mayNotOpen"),
                line("outside", "mail.files.outsideOpen"),
            ]
        });
        let shut: Vec<_> = shut.flatten().map(|words| div().says(words)).collect();
        let choices = RadioGroup::vertical("access")
            .selected_index(Some(usize::from(!self.shares)))
            .child(Radio::new("access-share").label(cx.text("mail.files.shareWithThem")))
            .child(Radio::new("access-none").label(cx.text("mail.files.dontShare")))
            .on_click(cx.listener(|this, at: &usize, _, cx| {
                this.shares = *at == 0;
                cx.notify();
            }));
        let roles = ROLES.map(|role| (role, cx.text(&format!("mail.files.role.{role}"))));
        let view = cx.entity();
        let role = choice_button(
            "access-role",
            &self.role,
            roles.into(),
            move |role, _, cx| {
                view.update(cx, |this, cx| {
                    this.role = role;
                    cx.notify();
                });
            },
        );
        let role = row()
            .gap(px(8.))
            .says(cx.text("mail.files.role"))
            .child(role);
        column()
            .relative()
            .gap(px(12.))
            .children(shut)
            .when(self.can, |form| form.child(choices))
            .when(self.can && self.shares, |form| form.child(role))
            .when(!self.can, |form| {
                form.child(quiet(cx.text("mail.files.cannotShare"), cx))
            })
            .named("access")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::rich::Look;

    const ORIGIN: &str = "https://workspace.example";

    #[test]
    fn cards_come_back_from_a_kept_draft() {
        let cards = [("f_1", "Plan.pdf"), ("f_2", "Budget")];
        let cards = cards.map(|(file, name)| Card::named(file.into(), name.into()));
        let (text, _) = added("Hello\n\nAda", None, &cards, ORIGIN);
        assert!(text.ends_with("Budget\nhttps://workspace.example/#/file/f_2\n"));
        let mut rich = Rich::plain(text);
        let found = taken_off(&mut rich, ORIGIN);
        assert_eq!(rich.text, "Hello\n\nAda");
        let names: Vec<_> = found
            .iter()
            .map(|card| (card.file.as_str(), card.name.as_str()))
            .collect();
        assert_eq!(names, [("f_1", "Plan.pdf"), ("f_2", "Budget")]);
    }

    #[test]
    fn cards_come_back_from_a_formatted_draft() {
        let mut rich = Rich::plain("Hello");
        rich.set(0..5, |look| look.bold = true);
        let cards = [Card::named("f_1".into(), "A & B.pdf".into())];
        let (text, html) = added(&rich.text, rich.html(), &cards, ORIGIN);
        let (mut again, lost) = Rich::of_draft(&text, html.as_deref(), ["Table", "Layout"]);
        assert!(!lost);
        let found = taken_off(&mut again, ORIGIN);
        assert_eq!(
            (again.text.as_str(), found[0].name.as_str()),
            ("Hello", "A & B.pdf")
        );
    }

    #[test]
    fn other_links_stay() {
        let mut rich = Rich::plain("See\nhttps://example.com/#/file/f_1");
        assert!(taken_off(&mut rich, ORIGIN).is_empty());
        rich.replace(0..0, "x", Look::default());
        assert!(rich.text.starts_with("xSee"));
    }
}

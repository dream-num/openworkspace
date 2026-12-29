//! What `@` offers in the middle of a question: skills, flows, projects, apps and connected accounts. The page's is
//! modules/copilot/client/SkillMention.tsx.

use crate::{
    bounds::sign,
    composer::Composer,
    editors::Editor,
    skill_text::{self, Linked},
    sources::{self, Kind, Source, Suggested},
};
use gpui::{
    AnyElement, Context, IntoElement, MouseButton, ParentElement, Role, ScrollHandle, SharedString,
    Styled, Window, deferred, div, prelude::*, px, relative,
};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, Words, Workspace,
    parts::{column, lifted, quiet, row, symbol},
};
use serde_json::Value;
use std::time::Duration;

/// How many skills and how many flows are offered.
const MOST: usize = 8;

/// What becomes of the `@` and the letters after it.
enum Takes {
    /// The name, as a skill or a flow is called in a question.
    Name,
    /// The name of an editor, which stands for a file to make.
    Editor(Editor),
    Source(Box<Source>),
    /// The list of all projects.
    All,
    /// The projects again, which could not be read.
    Again,
}
struct Offer {
    /// The heading that it stands under.
    group: &'static str,
    /// What the arrows stay on while others come and go.
    id: String,
    icon: &'static str,
    name: String,
    detail: String,
    /// Whether the detail stands at the end of the line in place of under the name.
    aside: bool,
    takes: Takes,
}

/// What is offered now.
#[derive(Default)]
pub struct Offers {
    /// Where the `@` stands, and what was written after it.
    asked: Option<(usize, String)>,
    list: Vec<Offer>,
    chosen: Option<String>,
    projects: Vec<Suggested>,
    /// Where the rest of the projects begins.
    next: Option<Value>,
    waits: bool,
    failed: bool,
    /// Whether all projects are shown, and nothing else.
    browses: bool,
    flows: Vec<String>,
    /// Raised by each question for projects: an answer to an older one is out of date.
    turn: usize,
    scroll: ScrollHandle,
}
impl Offers {
    pub fn leave(&mut self) {
        self.asked = None;
        self.list.clear();
        self.projects.clear();
        self.browses = false;
        self.chosen = None;
        self.turn += 1;
    }
    fn at(&self) -> usize {
        let chosen = |offer: &Offer| Some(&offer.id) == self.chosen.as_ref();
        self.list.iter().position(chosen).unwrap_or(0)
    }
}

/// Where the sign of a name stands that is being written, and what is written after it. A name may have spaces.
fn asked(before: &str) -> Option<(usize, &str)> {
    // Chinese and Japanese stand without a space before the sign.
    let begins = |letter: char| {
        let han = matches!(letter, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}');
        letter.is_whitespace() || han
    };
    let mut signs = before.rmatch_indices('@').map(|(at, _)| at);
    let start = signs.find(|at| before[..*at].chars().next_back().is_none_or(begins))?;
    let query = &before[start + 1..];
    let fits = query.chars().count() <= 40 && !query.contains('\n');
    fits.then_some((start, query))
}

impl Composer {
    /// Looks at what stands before the cursor, and offers what it may become.
    pub fn offer(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.plain {
            return;
        }
        let field = self.field.read(cx);
        let (text, end) = (field.value(), field.selected_range().end);
        let found = asked(&text[..end]);
        let found = found.map(|(start, query)| (start, query.to_owned()));
        // A name that stands there already asks for nothing.
        let whole = |query: &str| {
            let names = self.skills().iter().map(|skill| &skill.name);
            let names = names.chain(&self.offers.flows);
            let projects = self.sources.iter().filter(|one| one.is_project());
            let names = names.chain(projects.map(|one| &one.name));
            let mut names = names.chain(self.editor.iter().map(|one| &one.name));
            names.any(|name| {
                let rest = query.strip_prefix(name.as_str());
                rest.is_some_and(|rest| rest.starts_with(char::is_whitespace))
            })
        };
        let Some((start, query)) = found.filter(|(_, query)| !whole(query)) else {
            return self.offers.leave();
        };
        let begins = self.offers.asked.as_ref().map(|(at, _)| *at) != Some(start);
        if begins {
            self.offers.leave();
        }
        self.offers.asked = Some((start, query));
        self.offers.chosen = None;
        self.offers.projects.clear();
        self.list_offers(cx);
        if begins && Workspace::of(cx).has("automation") {
            cx.work(
                |api| Ok(skill_text::flows(&api)),
                |this, flows: ows_ui::Answer<Vec<Linked>>, cx| {
                    let flows = flows.unwrap_or_default();
                    this.offers.flows = flows.into_iter().map(|flow| flow.name).collect();
                    this.list_offers(cx);
                },
            );
        }
        self.ask_offered(None, cx);
    }

    fn offers_sources(&self) -> bool {
        !self.busy && self.files.is_empty()
    }
    fn offers_projects(&self, cx: &gpui::App) -> bool {
        let outside = |one: &Source| matches!(one.kind, Kind::Connection { .. });
        self.offers_sources()
            && Workspace::of(cx).has("projects")
            && !self.sources.iter().any(outside)
    }

    /// Asks for the projects that fit, or for those after them.
    fn ask_offered(&mut self, after: Option<Value>, cx: &mut Context<Self>) {
        let Some((_, query)) = self.offers.asked.clone() else {
            return;
        };
        if !self.offers_projects(cx) {
            return;
        }
        let query = query.trim().to_owned();
        let all = cx.text("copilot.project.group").to_lowercase() == query.to_lowercase();
        let query = if all { String::new() } else { query };
        let begins = query.is_empty() && !all && !self.offers.browses;
        let limit = if begins { 2 } else { 20 };
        let wait = if query.is_empty() { 0 } else { 140 };
        let recent = sources::recent(cx);
        self.offers.turn += 1;
        (self.offers.waits, self.offers.failed) = (true, false);
        let turn = self.offers.turn;
        cx.spawn(async move |this, cx| {
            let wait = Duration::from_millis(wait);
            cx.background_executor().timer(wait).await;
            _ = this.update(cx, |this, cx| {
                if this.offers.turn != turn {
                    return;
                }
                let more = after.is_some();
                cx.work(
                    move |api| sources::suggested(&api, &query, &recent, limit, after.as_ref()),
                    move |this, answer, cx| {
                        let offers = &mut this.offers;
                        if offers.turn != turn {
                            return;
                        }
                        (offers.waits, offers.failed) = (false, answer.is_err());
                        if let Ok((found, next)) = answer {
                            if !more {
                                offers.projects.clear();
                            }
                            offers.projects.extend(found);
                            offers.next = next;
                        }
                        this.list_offers(cx);
                    },
                );
            });
        })
        .detach();
    }
    /// Reads on where the end of all projects comes near.
    fn offer_more(&mut self, cx: &mut Context<Self>) {
        let offers = &self.offers;
        let left = offers.scroll.max_offset().y + offers.scroll.offset().y;
        if offers.browses && !offers.waits && offers.next.is_some() && left < px(90.) {
            let next = self.offers.next.take();
            self.ask_offered(next, cx);
        }
    }

    fn list_offers(&mut self, cx: &mut Context<Self>) {
        let Some((_, written)) = &self.offers.asked else {
            return;
        };
        let query = written.trim().to_lowercase();
        let (language, browses) = (cx.language(), self.offers.browses);
        let mut list = vec![];
        let mut add = |group, id: String, icon, name: &str, detail: String, takes| {
            list.push(Offer {
                group,
                id,
                icon,
                name: name.to_owned(),
                detail,
                aside: false,
                takes,
            });
        };
        // An answer from chosen sources alone follows no skill, except within a project.
        let alone = !self.sources.is_empty() && !self.about_projects();
        if !browses && !alone {
            let begins = |name: &str| {
                let name = name.to_lowercase();
                name.starts_with(&query) || name.contains(&format!(" {query}"))
            };
            let skills = self.skills().iter().filter(|skill| begins(&skill.name));
            for skill in skills.take(MOST) {
                let id = format!("skill {}", skill.id);
                let detail = skill.description.clone();
                let of = "copilot.composer.skills";
                add(of, id, "menu_book", &skill.name, detail, Takes::Name);
            }
            let flows = self.offers.flows.iter();
            let flows = flows.filter(|name| name.to_lowercase().contains(&query));
            for name in flows.take(MOST) {
                let detail = cx.text("copilot.skills.manualFlow").to_string();
                let of = "copilot.rule.agentAppAutomation";
                add(
                    of,
                    format!("flow {name}"),
                    "flowchart",
                    name,
                    detail,
                    Takes::Name,
                );
            }
        }
        let has_projects = self.offers_projects(cx);
        let titled = cx.text("copilot.project.group").to_lowercase() == query;
        let begins = query.is_empty() && !browses;
        if has_projects {
            let of = "copilot.project.group";
            let shown = self.offers.projects.iter();
            let shown = shown.filter(|one| !self.sources.contains(&one.source));
            for project in shown {
                let source = &project.source;
                let state = match project.state.as_str() {
                    "archived" | "cancelled" => project.state.as_str(),
                    _ => "active",
                };
                let state = cx.text(&format!("copilot.project.{state}"));
                let scope = cx.text(&format!("copilot.project.{}", project.scope));
                let detail = match begins {
                    true if project.state == "archived" => state.to_string(),
                    true => scope.to_string(),
                    false => {
                        let parts = [source.detail.as_str(), &scope, &state];
                        let parts = parts.into_iter().filter(|part| !part.is_empty());
                        parts.collect::<Vec<_>>().join(" \u{b7} ")
                    }
                };
                let id = format!("{:?}", source.kind);
                let takes = Takes::Source(Box::new(source.clone()));
                add(of, id, source.icon, &source.name, detail, takes);
            }
            let icon = "chevron_right";
            if begins && self.offers.next.is_some() {
                let all = cx.text("copilot.project.all");
                add(of, "all".into(), icon, &all, String::new(), Takes::All);
            }
            if self.offers.failed {
                let again = cx.text("ui.retry");
                add(
                    of,
                    "again".into(),
                    icon,
                    &again,
                    String::new(),
                    Takes::Again,
                );
            }
        }
        if !browses {
            for editor in self.editors(&query, cx) {
                let of = "copilot.composer.editors";
                let (id, icon, name) = (
                    format!("editor {}", editor.id),
                    editor.icon,
                    editor.name.clone(),
                );
                add(of, id, icon, &name, String::new(), Takes::Editor(editor));
            }
        }
        if self.offers_sources() && !browses && self.sources.len() < sources::MOST {
            let about_projects = self.about_projects();
            let known = self.known().iter().filter(|one| {
                one.fits(&query, language) && !self.sources.iter().any(|had| had.kind == one.kind)
            });
            let known: Vec<_> = known.cloned().collect();
            for of in [
                "copilot.composer.apps",
                "copilot.source.workspace",
                "copilot.source.connections",
            ] {
                // The first list is short. What it leaves out is found by its name, and in the menu of the button.
                let fits = |one: &&Source| match one.kind {
                    Kind::Connection { .. } => {
                        of == "copilot.source.connections" && !about_projects
                    }
                    _ if one.is_app() => of == "copilot.composer.apps",
                    _ => {
                        let looks = !query.is_empty() && !(titled && has_projects);
                        of == "copilot.source.workspace" && looks
                    }
                };
                for one in known.iter().filter(fits) {
                    let takes = Takes::Source(Box::new(one.clone()));
                    let id = format!("{:?}", one.kind);
                    add(of, id, one.icon, &one.name, one.detail.clone(), takes);
                }
            }
        }
        for offer in &mut list {
            offer.aside = begins && offer.group == "copilot.project.group";
        }
        self.offers.list = list;
        cx.notify();
    }

    /// Closes what is offered, or goes back to the first list. Answers whether there was one.
    pub fn leave_offers(&mut self, cx: &mut Context<Self>) -> bool {
        let had = self.offers.browses || !self.offers.list.is_empty();
        if self.offers.browses {
            self.browse_offers(false, cx);
        } else {
            self.offers.leave();
        }
        cx.notify();
        had
    }
    fn browse_offers(&mut self, all: bool, cx: &mut Context<Self>) {
        self.offers.browses = all;
        self.offers.chosen = None;
        self.offers.projects.clear();
        self.offers.scroll = ScrollHandle::new();
        self.list_offers(cx);
        self.ask_offered(None, cx);
    }

    pub fn walk(&mut self, by: isize, cx: &mut Context<Self>) {
        let count = self.offers.list.len() as isize;
        if count == 0 {
            return;
        }
        let at = (self.offers.at() as isize + by).rem_euclid(count) as usize;
        self.offers.chosen = Some(self.offers.list[at].id.clone());
        // Each heading, and the way back, is a line of the list as well.
        let groups = self.offers.list[..=at].chunk_by(|one, other| one.group == other.group);
        let heads = if self.offers.browses {
            0
        } else {
            groups.count()
        };
        self.offers
            .scroll
            .scroll_to_item(if at == 0 { 0 } else { at + heads });
        self.offer_more(cx);
        cx.stop_propagation();
        cx.notify();
    }

    /// Takes the offer that is chosen. Answers whether something was offered.
    pub fn take(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.offers.list.is_empty() {
            // The list of all projects keeps the key while it is waited for.
            return self.offers.browses;
        }
        let at = self.offers.at();
        let offer = self.offers.list.swap_remove(at);
        let word = match offer.takes {
            Takes::All => {
                self.browse_offers(true, cx);
                return true;
            }
            Takes::Again => {
                let next = self.offers.next.take();
                self.ask_offered(next, cx);
                self.list_offers(cx);
                return true;
            }
            Takes::Name => format!("@{} ", offer.name),
            Takes::Editor(editor) => {
                let word = editor.mention();
                self.editor = Some(editor);
                word
            }
            Takes::Source(source) => {
                let word = match source.is_project() {
                    true => format!("{} ", source.mention()),
                    false => String::new(),
                };
                self.choose_source(*source, window, cx);
                word
            }
        };
        let start = self.offers.asked.take().map_or(0, |(start, _)| start);
        self.offers.leave();
        self.field.update(cx, |field, cx| {
            let end = field.selected_range().end;
            field.set_selected_range(start..end, cx);
            field.replace(word, window, cx);
        });
        self.offers.leave();
        cx.notify();
        true
    }

    /// The list over the field.
    pub fn offered(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let offers = &self.offers;
        if offers.list.is_empty() && !offers.browses {
            return None;
        }
        let paint = cx.paint();
        let mut group = "";
        let mut rows: Vec<AnyElement> = vec![];
        for (at, offer) in offers.list.iter().enumerate() {
            if offer.group != group && !offers.browses {
                let words = quiet(cx.text(offer.group), cx)
                    .px(px(10.))
                    .py(px(4.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(MEDIUM);
                let apart = |head: gpui::Div| {
                    head.mt(px(6.))
                        .pt(px(4.))
                        .border_t_1()
                        .border_color(paint.outline_variant)
                };
                let head = div()
                    .flex_none()
                    .when(!group.is_empty(), apart)
                    .child(words);
                rows.push(head.into_any_element());
            }
            group = offer.group;
            rows.push(self.one_offered(offer, at, cx));
        }
        let said = offers.browses && offers.list.is_empty();
        let said = said.then(|| {
            let words = if offers.waits {
                "copilot.loading"
            } else {
                "copilot.project.empty"
            };
            let said = quiet(cx.text(words), cx)
                .id("offers-state")
                .role(Role::Status);
            said.px(px(10.)).py(px(8.)).text_size(px(13.))
        });
        let back = offers.browses.then(|| {
            row()
                .id("offers-back")
                .role(Role::Button)
                .aria_label(cx.text("copilot.project.back"))
                .relative()
                .flex_none()
                .gap(px(6.))
                .px(px(8.))
                .py(px(6.))
                .rounded(px(8.))
                .cursor_pointer()
                .text_color(paint.on_surface_variant)
                .hover(|back| back.bg(paint.state_hover))
                .child(symbol("chevron_left").size(px(16.)))
                .says(cx.text("copilot.project.back"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        this.browse_offers(false, cx);
                    }),
                )
                .named("offers-back")
        });
        let list = column()
            .id("offers")
            .role(Role::ListBox)
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&offers.scroll)
            .on_scroll(cx.listener(|this, _, _, cx| this.offer_more(cx)))
            .children(said)
            .children(rows);
        let list = column()
            .occlude()
            .absolute()
            .bottom(relative(1.))
            .starts_at(px(-1.))
            .ends_at(px(-1.))
            .mb(px(9.))
            .max_h(px(320.))
            .p(px(6.))
            .bg(paint.surface)
            .border_1()
            .border_color(paint.outline_variant)
            .rounded(px(12.))
            .shadow(lifted())
            .children(back)
            .child(list);
        Some(deferred(list).with_priority(1).into_any_element())
    }

    fn one_offered(&self, offer: &Offer, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let chosen = at == self.offers.at();
        let leads = matches!(offer.takes, Takes::All | Takes::Again);
        let ink = match chosen {
            true => paint.on_primary_container,
            false if leads => paint.primary,
            false => paint.on_surface,
        };
        let (icon, more) = match chosen {
            true => (ink, ink),
            false => (paint.primary, paint.on_surface_variant),
        };
        let name = div()
            .min_w_0()
            .truncate()
            .font_weight(MEDIUM)
            .child(ows_ui::cut::cut(offer.name.clone()));
        let detail = (!offer.detail.is_empty()).then(|| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(more)
                .child(ows_ui::cut::cut(offer.detail.clone()))
        });
        let words = match offer.aside {
            true => row()
                .flex_1()
                .min_w_0()
                .gap(px(10.))
                .child(name.flex_1())
                .children(detail.map(|detail| detail.flex_none().max_w(relative(0.45)))),
            false => column().flex_1().min_w_0().child(name).children(detail),
        };
        let label = SharedString::from(&offer.name);
        row()
            .id(at)
            .role(Role::ListBoxOption)
            .aria_label(label)
            .aria_selected(chosen)
            .relative()
            .flex_none()
            .gap(px(12.))
            .px(px(10.))
            .py(px(7.))
            .min_h(px(38.))
            .rounded(px(8.))
            .cursor_pointer()
            .text_color(ink)
            .map(|line| match chosen {
                true => line.bg(paint.primary_container),
                false => line.hover(|line| line.bg(paint.state_hover)),
            })
            .child(
                div()
                    .flex_none()
                    .text_color(icon)
                    .child(sign(offer.icon, 20., cx)),
            )
            .child(words)
            // The field keeps the focus: losing it would close the list before the click arrives.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    this.offers.chosen = this.offers.list.get(at).map(|offer| offer.id.clone());
                    this.take(window, cx);
                }),
            )
            .named(format!("offer {}", offer.name))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::asked;

    #[test]
    fn a_name_is_asked_for_at_the_beginning_of_a_word() {
        assert_eq!(asked("hello @gra"), Some((6, "gra")));
        assert_eq!(asked("@"), Some((0, "")));
        assert_eq!(asked("me@example"), None);
        // A name may have spaces, and an address in it is not another one.
        assert_eq!(asked("@Line 4"), Some((0, "Line 4")));
        assert_eq!(asked("@to me@exa"), Some((0, "to me@exa")));
        assert_eq!(asked("@Line\n4"), None);
        assert_eq!(asked("\u{95ee}@\u{5468}"), Some((3, "\u{5468}")));
    }
}

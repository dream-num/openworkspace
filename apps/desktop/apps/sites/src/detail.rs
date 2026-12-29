//! What there is to know of one site, beside the list: where it is published, who sees it, how often it was visited,
//! its releases and its draft's versions, and what was proposed for it.

use crate::{
    Sites,
    access::is_open,
    by, copy_link, cover,
    home::{cover_of, preview_of},
    published_at, with,
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, ObjectFit, ParentElement, Pixels,
    Render, Styled, StyledImage, Subscription, WeakEntity, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::{Disableable, button::ButtonVariants, scroll::ScrollableElement};
use ows_api::sites::{
    AnalyticsGet, AnalyticsGetInput, AnalyticsGetOutput, DraftVersions, DraftVersionsInput,
    ProjectGet, ProjectGetInput, ProposalAccept, ProposalAcceptInput, ProposalList,
    ProposalListInput, ProposalReject, ProposalRejectInput, ReleaseList, ReleaseListInput,
    ReleaseRestore, ReleaseRestoreInput, ReleaseUnpublish, ReleaseUnpublishInput,
    draft_versions::Draft,
    project_get::{Project, Published},
    proposal_list::Proposal,
};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Language, Loaded, Named, Paints, Route, Sides, When, Words,
    cards::{Tone, state},
    parts::{
        HEAD, Worded, column, confirm, failed, heading, icon_button, measured, quiet, row,
        small_button, symbol, tiny_icon_button, toast, toast_problem, waiting,
    },
    picture::picture,
    start::high,
};
use std::collections::{HashMap, HashSet};

/// The space beside the picture in the details, and the most the picture grows to.
const BESIDE: f32 = 33.;
const PICTURE: f32 = 420.;

/// How far back the visits are counted, as in the site's settings.
const DAYS: i64 = 30;
/// How many of the draft's versions are listed.
const VERSIONS: i64 = 20;

/// All of it, read together so that the parts belong to one moment.
#[derive(Clone)]
pub(crate) struct Whole {
    pub project: Project,
    pub versions: Vec<Draft>,
    releases: Vec<Published>,
    proposals: Vec<Proposal>,
    /// The names of the sheets that a proposal binds a page to, by their ids, as far as the person may see them.
    sources: HashMap<String, String>,
    visits: Option<AnalyticsGetOutput>,
    /// Whether the whole organization sees the published site, for those who may know.
    open: Option<bool>,
}

pub struct Detail {
    sites: WeakEntity<Sites>,
    id: String,
    whole: Loaded<Whole>,
    busy: bool,
    /// As wide as the person drew it.
    wide: f32,
    _changed: Subscription,
}

impl Detail {
    pub fn new(
        sites: WeakEntity<Sites>,
        id: String,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let changed = cx.follow(
            &["sites.", "files.file.", "authorization.access."],
            Self::read,
        );
        let mut this = Self {
            sites,
            id,
            whole: Loaded::Waiting,
            busy: false,
            wide: 0.,
            _changed: changed,
        };
        this.read(cx);
        this
    }
    pub fn site(&self) -> &str {
        &self.id
    }

    pub(crate) fn read(&mut self, cx: &mut Context<Self>) {
        let id = self.id.clone();
        cx.work(
            move |api| -> Answer<Whole> {
                let site = || id.clone();
                let project = api.call::<ProjectGet>(&ProjectGetInput { site: site() })?;
                // The rest is only for those who may edit or publish; for others there is nothing to show.
                let versions = api.call::<DraftVersions>(&DraftVersionsInput {
                    site: site(),
                    limit: Some(VERSIONS),
                });
                let releases = api.call::<ReleaseList>(&ReleaseListInput { site: site() });
                let proposals = api.call::<ProposalList>(&ProposalListInput {
                    site: site(),
                    state: None,
                });
                let visits = api.call::<AnalyticsGet>(&AnalyticsGetInput {
                    site: site(),
                    days: Some(DAYS),
                });
                let proposals = proposals.unwrap_or_default();
                Ok(Whole {
                    open: is_open(&api, &id),
                    sources: sources_of(&proposals, &api),
                    project,
                    versions: versions.unwrap_or_default(),
                    releases: releases.unwrap_or_default(),
                    proposals,
                    visits: visits.ok(),
                })
            },
            |this: &mut Self, answer, _| this.whole.take(answer),
        );
    }

    fn took(
        &mut self,
        answer: Answer<()>,
        said: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        match answer {
            Ok(()) => toast(cx.text(said), window, cx),
            Err(error) => toast_problem(&error, window, cx),
        }
        self.changed(cx);
    }
    /// Reads the site and the list again, after something was done with it.
    pub(crate) fn changed(&mut self, cx: &mut Context<Self>) {
        self.read(cx);
        let _ = self.sites.update(cx, |sites, cx| sites.read(cx));
    }

    fn unpublish(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity();
        confirm(
            cx.text_with("sites.unpublishNamed", &[("name", name.into())]),
            cx.text("sites.unpublishLead"),
            cx.text("sites.unpublish"),
            true,
            move |window, cx| {
                this.update(cx, |this, cx| {
                    let input = ReleaseUnpublishInput {
                        site: this.id.clone(),
                    };
                    cx.call_in::<ReleaseUnpublish>(window, input, |this, answer, window, cx| {
                        this.took(answer.map(|_| ()), "sites.unpublished", window, cx);
                    });
                });
            },
            window,
            cx,
        );
    }

    fn restore(&mut self, release: String, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        let input = ReleaseRestoreInput {
            site: self.id.clone(),
            release,
        };
        cx.call_in::<ReleaseRestore>(window, input, |this, answer, window, cx| {
            this.took(answer.map(|_| ()), "sites.restored", window, cx);
        });
        cx.notify();
    }

    fn decide(&mut self, proposal: String, accept: bool, window: &Window, cx: &mut Context<Self>) {
        self.busy = true;
        if accept {
            let input = ProposalAcceptInput { proposal };
            cx.call_in::<ProposalAccept>(window, input, |this, answer, window, cx| {
                this.took(answer.map(|_| ()), "sites.accepted", window, cx);
            });
        } else {
            let input = ProposalRejectInput { proposal };
            cx.call_in::<ProposalReject>(window, input, |this, answer, window, cx| {
                this.took(answer.map(|_| ()), "sites.rejected", window, cx);
            });
        }
        cx.notify();
    }

    /// The top of the site, and whether it is out, with its address to take along.
    fn draw_top(&self, whole: &Whole, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let project = &whole.project;
        let version = project.updated_at as i64;
        let wide = (self.wide - BESIDE).clamp(160., PICTURE);
        let sheet = match picture(&cover_of(&project.id, version), window, cx) {
            Some(picture) => div().size_full().child(
                picture
                    .w(px(wide - 2.))
                    .h(px(high(wide) - 2.))
                    .rounded(px(7.))
                    .object_fit(ObjectFit::Fill),
            ),
            None => {
                let sites = self.sites.upgrade();
                let file = sites.and_then(|sites| sites.read(cx).files.get(&project.id).cloned());
                let template = file.and_then(|file| file.template_id);
                cover::drawn(template.as_deref(), wide - 2., (7., 7.), window, cx)
            }
        };
        let sheet = div()
            .flex_none()
            .w(px(wide))
            .h(px(high(wide)))
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(paint.card_outline)
            .child(sheet);
        let (text, tone) = match (&project.published, project.unpublished_at) {
            (Some(_), _) => ("sites.published", Tone::Good),
            (None, Some(_)) => ("sites.takenDown", Tone::Look),
            (None, None) => ("sites.draft", Tone::Plain),
        };
        let address = project.address.clone();
        let address = address.filter(|_| project.published.is_some());
        let copy = address.clone().map(|address| {
            tiny_icon_button("copy", "link", cx.text("sites.copyLink"))
                .on_click(move |_, window, cx| copy_link(&address, window, cx))
                .named("copy-link")
        });
        let shown = match address {
            Some(address) => published_at(&address, cx).into(),
            None => cx.text("sites.notPublished"),
        };
        column().gap(px(12.)).child(sheet).child(
            row()
                .gap(px(8.))
                .child(state(cx.text(text), tone, cx).flex_none())
                .child(quiet(shown, cx).flex_1().min_w_0().truncate())
                .children(copy),
        )
    }

    fn draw_actions(&self, whole: &Whole, cx: &mut Context<Self>) -> Div {
        let project = &whole.project;
        let does = |name: &'static str, icon: &str, text: &str, route: Route| {
            small_button(name)
                .icon(symbol(icon).size(px(16.)))
                .worded(cx.text(text))
                .on_click(move |_, window, cx| ows_ui::open(route.clone(), window, cx))
        };
        let edit = project.access.can_edit.then(|| {
            let route = Route::of(["file", &project.id]);
            does("open-editor", "edit", "sites.edit", route)
                .primary()
                .named("open-editor")
        });
        let view = project.published.is_some().then(|| {
            let route = Route::of(["sites", "view", &project.id]);
            does("view", "language", "sites.view", route).named("view-published")
        });
        let preview = (project.access.can_edit && project.version > 0).then(|| {
            let route = preview_of(&project.id, project.version);
            does("preview", "visibility", "sites.preview", route).named("preview")
        });
        row()
            .flex_wrap()
            .gap(px(8.))
            .children(edit)
            .children(preview)
            .children(view)
    }

    fn draw_publishing(&self, whole: &Whole, cx: &mut Context<Self>) -> Div {
        let project = &whole.project;
        let release = project.published.as_ref().map(|release| {
            let of = &[
                ("number", release.number.into()),
                ("version", release.version.into()),
            ];
            cx.text_with("sites.release", of)
        });
        let can = project.access.can_publish;
        let whole_of = whole.clone();
        let publish = (can && project.version > 0).then(|| {
            small_button("publish")
                .worded(cx.text("sites.publishTo"))
                .on_click(cx.listener(move |_, _, window, cx| {
                    crate::publish::ask(cx.entity(), &whole_of, window, cx);
                }))
                .named("publish")
        });
        let name = project.name.clone();
        let unpublish = (can && project.published.is_some()).then(|| {
            small_button("unpublish")
                .ghost()
                .worded(cx.text("sites.unpublish"))
                .on_click(cx.listener(move |this, _, window, cx| this.unpublish(&name, window, cx)))
                .named("unpublish")
        });
        let refused = (project.access.can_edit && !can)
            .then(|| quiet(cx.text("sites.cannotPublish"), cx).whitespace_normal());
        section(cx.text("sites.publishing"))
            .children(release.map(|release| div().child(release)))
            .when(can, |part| {
                part.child(row().gap(px(4.)).children(publish).children(unpublish))
            })
            .children(refused)
    }

    fn draw_viewers(&self, whole: &Whole, cx: &mut Context<Self>) -> Div {
        let project = whole.project.clone();
        let lead = match whole.open {
            _ if project.public_access == Some(true) => Some("sites.everyoneSees"),
            Some(true) => Some("sites.organizationSees"),
            Some(false) => Some("sites.chosenSee"),
            None => None,
        };
        let lead = lead.map(|lead| quiet(cx.text(lead), cx).whitespace_normal());
        section(cx.text("sites.access")).children(lead).child(
            row().child(
                small_button("share")
                    .icon(symbol("person_add").size(px(16.)))
                    .worded(
                        cx.text(if project.access.can_share || project.access.can_manage {
                            "sites.share"
                        } else {
                            "sites.whoHasAccess"
                        }),
                    )
                    .on_click(cx.listener(move |_, _, window, cx| {
                        crate::access::open(cx.entity(), project.clone(), window, cx);
                    }))
                    .named("share"),
            ),
        )
    }

    fn draw_visits(&self, visits: &AnalyticsGetOutput, cx: &App) -> Div {
        let paint = cx.paint();
        let most = visits
            .days
            .iter()
            .map(|day| day.views)
            .max()
            .unwrap_or(0)
            .max(1) as f32;
        let bars = visits.days.iter().map(|day| {
            div()
                .flex_1()
                .rounded_t(px(2.))
                .h(px((day.views as f32 / most * 44.).max(2.)))
                .bg(if day.views > 0 {
                    paint.primary
                } else {
                    paint.outline_variant
                })
        });
        let pages = visits.top_pages.iter().take(5).map(|page| {
            row()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(ows_ui::cut::cut(page.path.clone())),
                )
                .child(quiet(page.views.to_string(), cx))
        });
        let chart = row().items_end().h(px(44.)).gap(px(2.)).children(bars);
        section(cx.text("sites.visits"))
            .says(cx.text_with(
                "sites.visitsIn",
                &[
                    ("count", visits.total_views.into()),
                    ("days", visits.days_window.into()),
                ],
            ))
            .children((visits.total_views > 0).then_some(chart))
            .children(pages)
            .named("visits")
    }

    fn draw_proposals(&self, whole: &Whole, cx: &mut Context<Self>) -> Option<Div> {
        if whole.proposals.is_empty() {
            return None;
        }
        let may = whole.project.access.can_edit && !self.busy;
        let lines = whole.proposals.iter().map(|proposal| {
            let kind = cx.text(&format!("sites.proposalKind.{}", proposal.kind));
            let said = by(
                proposal.created_at,
                (&proposal.proposed_by.name, proposal.via.as_deref()),
                cx,
            );
            let note = proposal.note.iter().filter(|note| !note.trim().is_empty());
            let said = note.fold(said, |said, note| format!("{said} \u{b7} {note}").into());
            let words = column()
                // Whole, for its end says whether visitors may write there.
                .child(whole_line(
                    match described(proposal, &whole.sources, cx.language()) {
                        Some(what) => format!("{kind}: {what}"),
                        None => kind.to_string(),
                    },
                ))
                .child(quiet(said, cx).whitespace_normal());
            if proposal.state != "open" {
                let state = cx.text(&format!("sites.proposalState.{}", proposal.state));
                return row()
                    .gap(px(8.))
                    .child(words.flex_1().min_w_0())
                    .child(quiet(state, cx));
            }
            let decides = |name: &'static str, text: &str, accept: bool| {
                let id = proposal.id.clone();
                small_button(name)
                    .worded(cx.text(text))
                    .disabled(!may)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.decide(id.clone(), accept, window, cx);
                    }))
            };
            let reject = decides("reject", "sites.reject", false).ghost();
            let accept = decides("accept", "sites.accept", true).primary();
            column().gap(px(6.)).child(words).child(
                row()
                    .gap(px(4.))
                    .child(accept.named(format!("accept {}", proposal.kind)))
                    .child(reject.named(format!("reject {}", proposal.kind))),
            )
        });
        let lines: Vec<_> = lines.collect();
        let title = row()
            .gap(px(8.))
            .child(symbol("fact_check").size(px(18.)))
            .child(section(cx.text("sites.proposals")));
        Some(column().gap(px(8.)).child(title).children(lines))
    }

    fn draw_releases(&self, whole: &Whole, cx: &mut Context<Self>) -> Option<Div> {
        if whole.releases.is_empty() {
            return None;
        }
        let live = whole.project.published.as_ref().map(|release| &release.id);
        let lines: Vec<_> = whole
            .releases
            .iter()
            .map(|release| {
                let of = &[
                    ("number", release.number.into()),
                    ("version", release.version.into()),
                ];
                let said = by(
                    release.published_at,
                    (&release.published_by.name, release.via.as_deref()),
                    cx,
                );
                let again = release.restored_from.as_ref().map(|from| {
                    let of = whole.releases.iter().find(|one| one.id == *from);
                    let number = of.map_or("?".into(), |one| one.number.to_string());
                    cx.text_with("sites.restoredFrom", &[("number", number.into())])
                });
                let said = again
                    .into_iter()
                    .fold(said, |said, again| format!("{said} \u{b7} {again}").into());
                let head = column()
                    .flex_1()
                    .min_w_0()
                    .child(strong(cx.text_with("sites.release", of)))
                    .child(quiet(said, cx).whitespace_normal());
                let id = release.id.clone();
                let end = if live == Some(&release.id) {
                    state(cx.text("sites.live"), Tone::Good, cx).into_any_element()
                } else {
                    icon_button("restore", "history", cx.text("sites.restore"))
                        .disabled(!whole.project.access.can_publish || self.busy)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.restore(id.clone(), window, cx);
                        }))
                        .named(format!("restore {}", release.number))
                        .into_any_element()
                };
                let sign = symbol("language").flex_none().size(px(18.));
                row().gap(px(8.)).child(sign).child(head).child(end)
            })
            .collect();
        Some(section(cx.text("sites.releases")).children(lines))
    }

    fn draw_versions(&self, whole: &Whole, cx: &App) -> Option<Div> {
        if whole.versions.is_empty() {
            return None;
        }
        let lines: Vec<_> = whole
            .versions
            .iter()
            .map(|version| {
                let route = preview_of(&whole.project.id, version.version);
                let of = &[("count", version.files.into())];
                let who = with(&version.created_by.name, version.via.as_deref(), cx);
                let made = cx.clock().short(version.created_at as i64);
                let number = row()
                    .flex_none()
                    .justify_center()
                    .size(px(28.))
                    .rounded_full()
                    .bg(cx.paint().surface_container)
                    .child(version.version.to_string());
                row()
                    .gap(px(8.))
                    .child(number)
                    .child(column().flex_1().min_w_0().child(strong(who)).child(quiet(
                        format!("{made} \u{b7} {}", cx.text_with("sites.files", of)),
                        cx,
                    )))
                    .child(
                        icon_button("preview", "visibility", cx.text("sites.preview"))
                            .on_click(move |_, window, cx| {
                                ows_ui::open(route.clone(), window, cx);
                            })
                            .named(format!("preview {}", version.version)),
                    )
            })
            .collect();
        Some(section(cx.text("sites.versions")).children(lines))
    }

    fn draw_whole(&self, whole: &Whole, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let edits = whole.project.access.can_edit;
        column()
            .size_full()
            .overflow_y_scrollbar()
            .child(
                column()
                    .px(px(16.))
                    .pt(px(16.))
                    .pb(px(24.))
                    .gap(px(20.))
                    .child(self.draw_top(whole, window, cx))
                    .child(self.draw_actions(whole, cx))
                    .child(self.draw_publishing(whole, cx))
                    .children(self.draw_proposals(whole, cx))
                    .when(edits, |parts| parts.child(self.draw_viewers(whole, cx)))
                    .children(
                        whole
                            .visits
                            .as_ref()
                            .map(|visits| self.draw_visits(visits, cx)),
                    )
                    .children(self.draw_releases(whole, cx))
                    .children(self.draw_versions(whole, cx)),
            )
            .into_any_element()
    }
}

/// Where a binding takes its values from.
fn source_of(proposal: &Proposal) -> Option<&str> {
    let source = proposal.content["source"].as_str();
    source.filter(|_| proposal.kind == "binding")
}
fn sources_of(proposals: &[Proposal], api: &Api) -> HashMap<String, String> {
    let ids: HashSet<&str> = proposals.iter().filter_map(source_of).collect();
    let named = ids.into_iter().filter_map(|id| {
        let path = format!("/workspace-api/files/{}", ows_ui::route::encode(id));
        let file: serde_json::Value = api.get(&path).ok()?;
        let stands = file["kind"] == "sheet" && file["trashedAt"].is_null();
        let name = file["name"].as_str().filter(|_| stands)?;
        Some((id.to_owned(), name.to_owned()))
    });
    named.collect()
}

/// What a proposal would change, where its content says it in words. Of a binding it is the file, the sheet and the cell,
/// and whether visitors may write there.
fn described(
    proposal: &Proposal,
    sources: &HashMap<String, String>,
    language: Language,
) -> Option<String> {
    let content = &proposal.content;
    let text = |value: &serde_json::Value| value.as_str().map(str::to_owned);
    let parts: Vec<String> = match proposal.kind.as_str() {
        "navigation" => {
            let items = content["items"].as_array().into_iter().flatten();
            items.filter_map(|item| text(&item["label"])).collect()
        }
        "branding" => {
            let theme = text(&content["theme"]["name"]).map(|name| {
                let theme = language.text_with("sites.proposalTheme", &[("name", name.into())]);
                theme.to_string()
            });
            let logo = !content["logo"].is_null();
            let logo = logo.then(|| language.text("sites.proposalLogo").to_string());
            theme.into_iter().chain(logo).collect()
        }
        _ => {
            let id = source_of(proposal).unwrap_or_default();
            let source = sources.get(id).map_or(id, String::as_str).to_owned();
            match text(&content["target"]["cell"]) {
                Some(cell) => {
                    let way = match content["direction"].as_str() {
                        Some("readwrite") => "sites.bound.cellInput",
                        _ => "sites.bound.cellMode.output",
                    };
                    let sheet = text(&content["sheet"]).unwrap_or_default();
                    vec![source, sheet, cell, language.text(way).to_string()]
                }
                None => {
                    let source = [("source", source.into())];
                    vec![
                        language
                            .text_with("sites.proposalBinding", &source)
                            .to_string(),
                    ]
                }
            }
        }
    };
    (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
}

/// The first line of an entry.
fn strong(words: gpui::SharedString) -> Div {
    div()
        .truncate()
        .font_weight(FontWeight::BOLD)
        .child(ows_ui::cut::cut(words))
}
/// The same of what has to be read to its end.
fn whole_line(words: String) -> Div {
    div()
        .whitespace_normal()
        .font_weight(FontWeight::BOLD)
        .says(words)
}
fn section(title: impl Into<gpui::SharedString>) -> Div {
    column().gap(px(8.)).child(
        div()
            .text_size(px(15.))
            .line_height(px(22.))
            .font_weight(FontWeight::BOLD)
            .says(title.into()),
    )
}

impl Render for Detail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let name = self
            .whole
            .ready()
            .map(|whole| whole.project.name.clone())
            .unwrap_or_default();
        let sites = self.sites.clone();
        let close = icon_button("close", "close", cx.text("sites.closeDetail"))
            .on_click(move |_, _, cx| {
                let _ = sites.update(cx, |sites, cx| {
                    sites.detail = None;
                    cx.notify();
                });
            })
            .named("close-detail");
        let content = match &self.whole {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                let retry = cx.listener(|this, _, _, cx| {
                    this.whole = Loaded::Waiting;
                    this.read(cx);
                    cx.notify();
                });
                failed(error, retry, cx).into_any_element()
            }
            Loaded::Ready(whole) => {
                let whole = whole.clone();
                self.draw_whole(&whole, window, cx)
            }
        };
        let wide = |this: &mut Self, room: gpui::Size<Pixels>, cx: &mut Context<Self>| {
            let wide = f32::from(room.width);
            if (std::mem::replace(&mut this.wide, wide) - wide).abs() > 1. {
                cx.notify();
            }
        };
        column()
            .relative()
            .size_full()
            .bg(paint.surface)
            .child(measured(wide, cx))
            .child(
                row()
                    .flex_none()
                    .h(px(HEAD))
                    .ps(px(16.))
                    .pe(px(10.))
                    .gap(px(8.))
                    .border_b_1()
                    .border_color(paint.divider_soft)
                    .child(div().flex_1().min_w_0().child(heading(name)))
                    .child(close),
            )
            .child(div().flex_1().min_h_0().child(content))
            .named("detail")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_proposal_says_what_it_changes() {
        crate::add_texts();
        let sources = HashMap::from([("s1".to_owned(), "Orders".to_owned())]);
        let said = |proposal: &Proposal| described(proposal, &sources, Language::English);
        let mut proposal = Proposal {
            kind: "navigation".into(),
            content: json!({ "items": [{ "label": "Home" }, { "label": "Team" }] }),
            ..Default::default()
        };
        assert_eq!(said(&proposal).as_deref(), Some("Home \u{b7} Team"));
        proposal.kind = "branding".into();
        proposal.content = json!({ "theme": { "name": "Dawn" }, "logo": "f1" });
        assert_eq!(
            said(&proposal).as_deref(),
            Some("the theme Dawn \u{b7} a logo")
        );
        proposal.content = json!({});
        assert_eq!(said(&proposal), None);

        // Which file it is, and whether whoever visits the site could write to it.
        proposal.kind = "binding".into();
        proposal.content = json!({
            "source": "s1", "sheet": "May", "target": { "cell": "B2" }, "direction": "readwrite"
        });
        let editable = "Orders \u{b7} May \u{b7} B2 \u{b7} Editable cell";
        assert_eq!(said(&proposal).as_deref(), Some(editable));
        proposal.content["direction"] = "read".into();
        let display = "Orders \u{b7} May \u{b7} B2 \u{b7} Display value";
        assert_eq!(said(&proposal).as_deref(), Some(display));
        // One that the person may not see has no name for them.
        proposal.content = json!({ "source": "s2", "sheet": "May" });
        assert_eq!(said(&proposal).as_deref(), Some("a binding to s2"));
    }
}

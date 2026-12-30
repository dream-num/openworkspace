//! What the designer shows: the name and who may ask, the short list of fields, the bars above and below.

use super::{
    CHANGES, Designer, Kind, Said,
    controls::{section, share, wrong},
};
use crate::{
    departments::Asks,
    edit::{ids, is_on, list, text},
    tools,
};
use gpui::{Context, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::{Disableable, button::ButtonVariants};
use ows_api::Value;
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{
        Pressed, Waits, Worded, button, column, field, glyph, heading, main_head, quiet, row,
        small_button, tonal,
    },
};
use serde_json::json;
use std::rc::Rc;

impl Designer {
    pub(super) fn draw_basics(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let name = self.line("/name", Kind::Text, "", window, cx);
        let categories = self
            .about
            .read(cx)
            .categories()
            .iter()
            .filter(|one| one.enabled);
        let categories = categories
            .map(|one| (one.id.clone(), SharedString::from(&one.name)))
            .collect();
        let category = text(&self.design, "/category").to_owned();
        let category = self.choice(
            "at /category",
            &category,
            categories,
            |this, chosen, cx| this.put("/category", chosen, cx),
            cx,
        );
        let scope = text(&self.design, "/scopeDepartmentId").to_owned();
        let known = !self.about.read(cx).departments.is_empty();
        // Where a template belongs is settled when it is made.
        let place = (known || !scope.is_empty()).then(|| {
            let title = cx.text("approvals.designer.scopeDepartment");
            let asks = Asks {
                label: title.clone(),
                empty: Some(cx.text("approvals.designer.orgWide")),
                off: self.id.is_some(),
                ..Default::default()
            };
            let chosen = Some(scope).filter(|id| !id.is_empty()).into_iter();
            let place = self.department(
                "/scopeDepartmentId",
                chosen.collect(),
                asks,
                |this, ids, cx| {
                    let id = ids.into_iter().next().unwrap_or_default();
                    this.put("/scopeDepartmentId", id, cx);
                },
                cx,
            );
            share(1., field(title, place, cx))
        });
        let about = if self.advanced {
            let line = self.description(window, cx);
            Some(field(cx.text("approvals.designer.description"), line, cx))
        } else {
            let words = self.shown("/description", Kind::Text, cx);
            (!words.is_empty()).then(|| quiet(words, cx).text_size(px(14.)))
        };
        let audience = self.draw_audience(window, cx);
        // Wide enough for the words of the whole organization: the name gives of its own room.
        let (least, whole) = (px(170.), px(212.));
        let body = column()
            .gap(px(10.))
            .child(
                row()
                    .flex_wrap()
                    .items_start()
                    .gap(px(10.))
                    .child(share(
                        2.,
                        field(cx.text("approvals.designer.name"), name, cx),
                    ))
                    .child(
                        share(1., field(cx.text("approvals.classification"), category, cx))
                            .min_w(least),
                    )
                    .children(place.map(|place| place.min_w(whole))),
            )
            .child(audience)
            .children(about);
        section(cx.text("approvals.designer.basics"), vec![], body, cx)
    }
    fn draw_audience(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        const KINDS: [(&str, &str); 5] = [
            ("everyone", "approvals.routing.everyone"),
            ("departments", "approvals.routing.departments"),
            ("groups", "approvals.routing.groups"),
            ("roles", "approvals.routing.roles"),
            ("users", "approvals.routing.users"),
        ];
        let kind = text(&self.design, "/submitterAudience/kind").to_owned();
        let choices = KINDS
            .iter()
            .map(|(kind, word)| (kind.to_string(), cx.text(word)))
            .collect();
        let act = |this: &mut Self, kind: String, cx: &mut Context<Self>| {
            this.put("/submitterAudience", json!({ "kind": kind, "ids": [] }), cx);
        };
        let who = self.choice("at /submitterAudience/kind", &kind, choices, act, cx);
        let path = "/submitterAudience/ids";
        let members = match kind.as_str() {
            "users" => Some(self.people(path, cx.text("approvals.form.pickPerson"), window, cx)),
            "departments" => {
                let asks = Asks {
                    label: cx.text("approvals.routing.departments"),
                    several: true,
                    ..Default::default()
                };
                let chosen = ids(&self.design, path);
                let act = |this: &mut Self, ids: Vec<String>, cx: &mut Context<Self>| {
                    this.put("/submitterAudience/ids", ids, cx)
                };
                let below = "/submitterAudience/includeDescendants";
                let on = self.design.pointer(below).and_then(Value::as_bool) != Some(false);
                let below = self.tick(below, cx.text("approvals.routing.sub"), on, cx);
                Some(
                    column()
                        .gap(px(10.))
                        .child(self.department(path, chosen, asks, act, cx))
                        .child(below),
                )
            }
            "groups" => Some(self.ticks(path, &self.group_names(), cx)),
            "roles" => Some(self.ticks(path, &self.role_names(), cx)),
            _ => None,
        };
        let nobody = members.is_some() && list(&self.design, path).is_empty();
        column()
            .gap(px(10.))
            .child(field(cx.text("approvals.routing.who"), who, cx))
            .children(members)
            .children(nobody.then(|| wrong(cx.text("approvals.routing.missing"), cx)))
    }

    /// The fields of the quick setup: only their names, and whether they have to be filled in.
    pub(super) fn draw_simple_fields(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let lines = (0..self.fields().len()).map(|at| {
            let path = format!("/formSchema/fields/{at}");
            let kind = cx.text(&format!(
                "approvals.fieldType.{}",
                text(&self.design, &format!("{path}/type"))
            ));
            let label = self.line(&format!("{path}/label"), Kind::Text, "", window, cx);
            let place = format!("{path}/required");
            let required = self.tick_off(
                &place,
                cx.text("approvals.designer.required"),
                is_on(&self.design, &place),
                is_on(&self.design, &format!("{path}/readOnly")),
                cx,
            );
            row()
                .items_end()
                .gap(px(10.))
                .child(div().flex_1().min_w_0().child(field(kind, label, cx)))
                .child(row().flex_none().h(px(36.)).child(required))
        });
        let lines: Vec<_> = lines.collect();
        section(
            cx.text("approvals.routing.fields"),
            vec![],
            column().gap(px(10.)).children(lines),
            cx,
        )
    }

    pub(super) fn draw_head(&self, cx: &mut Context<Self>) -> Div {
        main_head(cx).child(
            div()
                .flex_1()
                .min_w_0()
                .child(heading(cx.text("approvals.templates.heading"))),
        )
    }
    /// Over the parts: the assistant, which setup it is, and the way to the other.
    pub(super) fn draw_bar(&self, cx: &mut Context<Self>) -> Div {
        let (now, other) = match self.advanced {
            true => ("approvals.setup.advanced", "approvals.setup.simple"),
            false => ("approvals.setup.simple", "approvals.setup.advanced"),
        };
        let back = self.planned.is_some().then(|| {
            button("undo-plan")
                .ghost()
                .label(cx.text("approvals.author.undoPlan"))
                .text_color(cx.paint().primary)
                .on_click(cx.listener(|this, _, _, cx| this.unplan(cx)))
                .named("undo-plan")
        });
        let assistant = button("assistant")
            .icon(glyph("auto_awesome"))
            .label(cx.text("approvals.author.assistant"))
            .on_click(cx.listener(|this, _, window, cx| tools::assist(this, window, cx)));
        row()
            .flex_none()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .child(tonal(assistant, cx).named("assistant"))
            .children(back)
            .child(
                div()
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .says(cx.text(now)),
            )
            .child(
                button("setup")
                    .label(cx.text(other))
                    .on_click(cx.listener(|this, _, _, cx| this.set_up(!this.advanced, cx)))
                    .named("setup"),
            )
    }
    /// The parts of the advanced setup, to go to.
    pub(super) fn draw_places(&self, beside: bool, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let places = self.parts().into_iter().map(|name| {
            let here = self.part == name;
            let words = cx.text(&format!("approvals.designer.nav.{name}"));
            row()
                .id(name)
                .role(gpui::Role::Button)
                .aria_label(words.clone())
                .aria_selected(here)
                .relative()
                .flex_none()
                .min_h(px(32.))
                .px(px(12.))
                .rounded(px(8.))
                .pressed(paint.primary)
                .map(|line| match here {
                    true => line
                        .bg(paint.primary_container)
                        .text_color(paint.on_primary_container),
                    false => line
                        .text_color(paint.primary)
                        .hover(|line| line.bg(paint.state_hover)),
                })
                .says(words)
                .on_click(cx.listener(move |this, _, _, cx| this.go(name, cx)))
                .named(format!("part {name}"))
        });
        let places: Vec<_> = places.collect();
        let (line, all) = (paint.outline_variant, div().along().flex_none().gap(px(4.)));
        match beside {
            true => all
                .flex_col()
                .w(px(162.))
                .mt(px(16.))
                .mb(px(16.))
                .ps(px(16.))
                .pe(px(12.))
                .border_e_1()
                .border_color(line)
                .children(places),
            false => all
                .flex_wrap()
                .px(px(16.))
                .py(px(8.))
                .border_b_1()
                .border_color(line)
                .children(places),
        }
    }
    pub(super) fn draw_foot(&self, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let ready = !self.busy
            && self.is_whole()
            && self.valid_timing()
            && !text(&self.design, "/name").trim().is_empty();
        let word = if self.restored {
            "approvals.chooser.restored"
        } else {
            "approvals.chooser.kept"
        };
        let state = self.is_changed().then(|| quiet(cx.text(word), cx));
        row()
            .flex_none()
            .gap(px(10.))
            .px(px(16.))
            .py(px(10.))
            .border_t_1()
            .border_color(paint.outline_variant)
            // An urgent notice stands over these buttons, never on them.
            .relative()
            .child(ows_ui::clear::foot())
            .child(div().flex_1().min_w_0().children(state))
            .child(
                button("leave-design")
                    .ghost()
                    .label(cx.text("approvals.action.cancel"))
                    .text_color(paint.primary)
                    .disabled(self.busy)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Said::Left)))
                    .named("leave-design"),
            )
            .child(
                button("save-draft")
                    .label(cx.text("approvals.action.saveDraft"))
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _, window, cx| this.save(false, window, cx)))
                    .named("save-draft"),
            )
            .child(
                button("publish")
                    .primary()
                    .icon(glyph("check"))
                    .label(cx.text("approvals.action.savePublish"))
                    .waits(!ready, cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let (view, undone) = (cx.entity(), cx.entity());
                        tools::review(
                            this.input(),
                            this.names(cx),
                            Some(Rc::new(move |changes, cx| {
                                let path = format!("/{CHANGES}");
                                undone.update(cx, |this, cx| this.put(&path, changes, cx));
                            })),
                            window,
                            cx,
                            move |_, window, cx| {
                                view.update(cx, |this, cx| this.save(true, window, cx));
                            },
                        );
                    }))
                    .named("publish"),
            )
    }
    /// The button that tries the route without sending anything.
    pub(crate) fn draw_try(&self, cx: &mut Context<Self>) -> Div {
        let try_it = small_button("simulate")
            .icon(glyph("play_arrow"))
            .worded(cx.text("approvals.author.simulation"))
            .on_click(cx.listener(|this, _, window, cx| tools::simulate(this, window, cx)));
        div().relative().child(tonal(try_it, cx)).named("simulate")
    }
}

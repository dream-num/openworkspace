//! The panel of the chosen step: what it is, where it stands, and what it needs. A step that calls a capability has a
//! file of its own.

use super::{
    Editor,
    form::{boxed, hint, labeled, lead, link, of_reference, reference, round},
    text::{Kind as Written, Line},
};
use crate::{
    draw::{ROUND, bare_mark, chooses, mark, off},
    model::{
        tree::{self, Filter, Kind, Node, Path, STARTER, Slot},
        variables::types,
    },
    words,
};
use gpui::{App, Context, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::{
    Disableable,
    menu::{DropdownMenu, PopupMenuItem},
};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{base_button, column, large, menu_words, quiet, row, symbol},
};
use serde_json::json;
use std::rc::Rc;

/// The places of one sequence a step may stand at, under the way there.
struct Places {
    way: String,
    slots: Vec<(Slot, SharedString)>,
}

/// Every place a step may stand. Its own places before and after it are left out.
fn places(nodes: &[Node], moved: &Node, cx: &App) -> Vec<Places> {
    fn visit(
        nodes: &[Node],
        sequence: &str,
        way: &str,
        moved: &Node,
        own: &Slot,
        found: &mut Vec<Places>,
        cx: &App,
    ) {
        let same = sequence == own.sequence;
        let free = |index: &usize| !same || *index != own.index && *index != own.index + 1;
        let slots = (0..=nodes.len()).filter(free).map(|index| {
            let label = match nodes.get(index) {
                Some(node) => {
                    let words = [("name", node.name.clone().into())];
                    cx.text_with("flows.panel.before", &words)
                }
                None => cx.text("flows.panel.atEnd"),
            };
            let sequence = sequence.to_owned();
            (Slot { sequence, index }, label)
        });
        let slots: Vec<_> = slots.collect();
        if !slots.is_empty() {
            let way = way.to_owned();
            found.push(Places { way, slots });
        }
        for node in nodes.iter().filter(|node| node.pointer != moved.pointer) {
            for (at, (sequence, steps)) in node.inside().into_iter().enumerate() {
                let part = match &node.kind {
                    Kind::Branch(_, paths) => Some(paths[at].label.clone()),
                    Kind::Try(..) if at == 0 => Some(cx.text("flows.chart.tryBody").to_string()),
                    Kind::Try(..) => Some(cx.text("flows.chart.catchBody").to_string()),
                    _ => None,
                };
                let part = part.map(|part| format!(" / {part}")).unwrap_or_default();
                let way = format!("{way} / {}{part}", node.name);
                visit(steps, &sequence, &way, moved, own, found, cx);
            }
        }
    }
    let own = tree::slot(&moved.pointer);
    let mut found = vec![];
    let way = cx.text("flows.chart.steps");
    visit(nodes, tree::ROOT, &way, moved, &own, &mut found, cx);
    found
}

impl Editor {
    pub(super) fn step_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let panel = column().w_full().gap(px(8.)).p(px(16.));
        let panel = if self.selected == STARTER {
            let icon = words::starter_icon(&self.definition);
            let head = heading(icon, cx.text("flows.chart.starter"), cx);
            let form = self.starter_panel(window, cx);
            panel.child(head).child(form.mt(px(8.)))
        } else if let Some(node) = self.node().cloned() {
            let ends = self.ends_form(&node, cx);
            let title = match ends {
                Some(_) => cx.text("flows.step.checkIf"),
                None => words::node_title(&node, cx),
            };
            panel
                .child(self.step_head(&node, title, cx))
                .child(ends.unwrap_or_else(|| self.step_form(&node, window, cx)))
        } else {
            panel.child(quiet(cx.text("flows.panel.choose"), cx))
        };
        self.sweep();
        panel
    }

    /// What the step is, and what can be done with it: to stand elsewhere, one place on, or no longer.
    fn step_head(&mut self, node: &Node, title: SharedString, cx: &mut Context<Self>) -> Div {
        let head = heading(words::node_mark(node), title, cx);
        let head = column().w_full().gap(px(8.)).child(head);
        if !self.is_editable() {
            return head;
        }
        let own = tree::slot(&node.pointer);
        let button =
            |id: &'static str, icon: &str, label: &str| round(id, icon, cx.text(label), cx);
        let up = button("move-up", "arrow_upward", "flows.panel.moveUp");
        let down = button("move-down", "arrow_downward", "flows.panel.moveDown");
        let remove = button("remove-step", "delete", "flows.panel.remove");
        let step = |by: usize, up: bool| {
            let (pointer, own) = (node.pointer.clone(), own.clone());
            move |this: &mut Self,
                  _: &gpui::ClickEvent,
                  window: &mut Window,
                  cx: &mut Context<Self>| {
                let index = if up {
                    own.index.checked_sub(by)
                } else {
                    Some(own.index + by)
                };
                if let Some(index) = index {
                    let sequence = own.sequence.clone();
                    this.shift(&pointer, &Slot { sequence, index }, window, cx);
                }
            }
        };
        let removed = node.pointer.clone();
        head.child(
            row()
                .gap(px(2.))
                .child(self.elsewhere(node, cx))
                .child(up.on_click(cx.listener(step(1, true))).named("move-up"))
                .child(
                    down.on_click(cx.listener(step(2, false)))
                        .named("move-down"),
                )
                .child(
                    remove
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.remove(&removed, window, cx);
                        }))
                        .named("remove-step"),
                ),
        )
    }
    /// The places the step may move to, each sequence of steps under the way there.
    fn elsewhere(&self, node: &Node, cx: &mut Context<Self>) -> Div {
        let places = Rc::new(places(&self.nodes, node, cx));
        let label = cx.text("flows.panel.moveTo");
        let line = row()
            .w_full()
            .gap(px(8.))
            .child(div().flex_auto().min_w_0().truncate().says(label.clone()))
            .child(symbol("arrow_drop_down").size(px(16.)).flex_none());
        let field = chooses(base_button("move-to field"), cx)
            .h(px(36.))
            .w_full()
            .px(px(12.))
            .rounded(px(ROUND))
            .accessibility_label(label)
            .child(line);
        let whole = div().relative().flex_1().min_w_0();
        if places.is_empty() {
            return whole.child(off(field, cx)).named("move-to");
        }
        let (view, pointer) = (cx.entity(), node.pointer.clone());
        let field = field.dropdown_menu(move |menu, _, _| {
            let menu = menu.scrollable(true).max_h(px(320.));
            places.iter().fold(menu, |menu, part| {
                let menu = menu.item(PopupMenuItem::label(part.way.clone()));
                part.slots.iter().fold(menu, |menu, (slot, label)| {
                    let (view, pointer, slot) = (view.clone(), pointer.clone(), slot.clone());
                    let name = format!("to {}#{}", slot.sequence, slot.index);
                    let line = menu_words(name, label.clone());
                    menu.item(line.on_click(move |_, window, cx| {
                        view.update(cx, |this, cx| this.shift(&pointer, &slot, window, cx));
                    }))
                })
            })
        });
        whole.child(field).named("move-to")
    }

    fn step_form(&mut self, node: &Node, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let at = |key: &str| format!("{}/{key}", node.pointer);
        let said = |id: &str, cx: &mut Context<Self>| {
            let words = cx.text(id);
            column().w_full().gap(px(8.)).child(lead(words, cx))
        };
        match &node.kind {
            Kind::Call(function) => self.call_panel(node, function, window, cx),
            Kind::Branch(_, paths) => {
                let form = said("flows.panel.checkIfLead", cx).gap(px(16.));
                self.paths(form, node, paths, window, cx)
            }
            Kind::Loop(_) => {
                let place = at("for/in");
                let value = self.at(&place);
                let over = match reference(&value) {
                    Some(over) => self.chip(&place, &over, cx, {
                        let place = place.clone();
                        move |this, _, cx| {
                            this.put(&place, Some(crate::told::NO_LIST.into()), cx);
                        }
                    }),
                    None => {
                        let lists = self.variables.iter();
                        let lists = lists.filter(|one| types(&one.schema).contains(&"array"));
                        let lists = lists.cloned().collect();
                        let write = place.clone();
                        let choice = self.choice_of(&place, lists, false, cx, {
                            move |this, one, _, cx| {
                                this.put(&write, Some(of_reference(&one)), cx);
                            }
                        });
                        div().children(choice)
                    }
                };
                let field = labeled(cx.text("flows.panel.loopOver"), over);
                let field = field.children(self.fault_at(&place, cx));
                said("flows.panel.loopLead", cx).child(field)
            }
            Kind::Set => match Filter::of(&node.task) {
                Some(filter) => self.filter(&node.pointer, &filter, window, cx),
                None => {
                    let open = json!({ "type": "object", "additionalProperties": {} });
                    let form = self.object(&at("set"), None, &open, true, window, cx);
                    form.gap(px(16.)).mt(px(8.))
                }
            },
            Kind::Wait => {
                let place = at("wait");
                let write = place.clone();
                let length = self.length(&place, window, cx, move |this, text, cx| {
                    this.put(&write, Some(text.into()), cx);
                });
                let field = labeled(cx.text("flows.panel.waitFor"), length);
                let form = said("flows.panel.waitLead", cx).child(field);
                form.children(self.fault_at(&place, cx))
            }
            Kind::Listen(event) => {
                let form = said("flows.panel.listenLead", cx);
                self.listening(form, node, event.as_deref(), window, cx)
            }
            Kind::Try(..) => {
                let fault = self.fault_at(&node.pointer, cx);
                said("flows.panel.tryLead", cx).children(fault)
            }
            Kind::Group(_) | Kind::Raise | Kind::Unknown(_) => column(),
        }
    }

    /// The paths of a choice, each with its name and its condition. The last is taken when none before it is.
    fn paths(
        &mut self,
        mut form: Div,
        node: &Node,
        paths: &[Path],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let editable = self.is_editable();
        for (index, path) in paths.iter().enumerate() {
            // The task of a path is the one that holds its steps.
            let task = path.sequence.trim_end_matches("/do").to_owned();
            let key = format!("label {}", path.name);
            let line = Line::new(&key, Written::Plain, path.label.clone().into());
            let name = self.plain(line, window, cx, move |this, label, cx| {
                this.put(&format!("{task}/metadata/label"), Some(label.into()), cx);
            });
            let mut card = boxed(cx)
                .p(px(12.))
                .child(labeled(cx.text("flows.panel.pathName"), name));
            card = match &path.when {
                Some(when) => {
                    let (pointer, name) = (node.pointer.clone(), path.name.clone());
                    let key = format!("when {}", path.name);
                    card.child(self.condition(
                        &key,
                        when,
                        move |this, when, cx| {
                            let what = format!("{pointer} {name}");
                            this.change(
                                &what,
                                |definition| {
                                    tree::set_condition(definition, &pointer, &name, &when);
                                },
                                cx,
                            );
                        },
                        window,
                        cx,
                    ))
                }
                None => card.child(hint(cx.text("flows.panel.otherwise"), cx)),
            };
            if editable && paths.len() > 2 && path.when.is_some() {
                let (pointer, name) = (node.pointer.clone(), path.name.clone());
                let id = format!("remove-path {}", path.name);
                let label = cx.text("flows.panel.removePath");
                let remove = link(id.clone(), "delete", label, cx);
                let remove = remove.on_click(cx.listener(move |this, _, _, cx| {
                    this.change(
                        "",
                        |definition| _ = tree::remove_path(definition, &pointer, &name),
                        cx,
                    );
                }));
                card = card.child(row().child(remove.named(id)));
            }
            if editable && index + 2 == paths.len() {
                let pointer = node.pointer.clone();
                let label = cx.text("flows.panel.newPath");
                let add = link("add-path", "add", cx.text("flows.panel.addPath"), cx);
                let add = add.on_click(cx.listener(move |this, _, _, cx| {
                    this.change(
                        "",
                        |definition| _ = tree::add_path(definition, &pointer, &label),
                        cx,
                    );
                }));
                card = card.child(row().child(add.named("add-path")));
            }
            form = form.child(card);
        }
        form
    }

    fn listening(
        &mut self,
        form: Div,
        node: &Node,
        event: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let pointer = node.pointer.clone();
        let name = match event {
            None | Some("") => cx.text("flows.panel.listenChoose"),
            Some(kind) => {
                let known = self.catalog.read(cx).event(kind).cloned();
                let said = known.as_ref().map(|known| known.description.as_str());
                words::of_event(kind, said, cx)
            }
        };
        let which = self.event_field("listen-event", name, cx, move |this, window, cx| {
            let pointer = pointer.clone();
            this.choose_event(window, cx, false, move |this, event, cx| {
                let listen = json!({ "to": { "one": { "with": { "type": event } } } });
                this.put(&format!("{pointer}/listen"), Some(listen), cx);
            });
        });
        let after = format!("{}/timeout/after", node.pointer);
        let own = !self.at(&after).is_null();
        let timeout = format!("{}/timeout", node.pointer);
        let label = cx.text("flows.panel.customTimeout");
        let limited = self.tick("own-limit", label, own, cx, move |this, on, cx| {
            let mut kept = this.at(&timeout);
            if on {
                if !kept.is_object() {
                    kept = json!({});
                }
                kept["after"] = "P1D".into();
            }
            this.put(&timeout, on.then_some(kept), cx);
        });
        let form = form
            .child(labeled(cx.text("flows.panel.listenEvent"), which))
            .child(limited);
        let form = if own {
            let write = after.clone();
            let length = self.length(&after, window, cx, move |this, text, cx| {
                this.put(&write, Some(text.into()), cx);
            });
            form.child(labeled(cx.text("flows.panel.listenTimeout"), length))
        } else {
            form.child(hint(cx.text("flows.step.defaultLimit"), cx))
        };
        let fault = self.fault_at(&format!("{}/listen", node.pointer), cx);
        let fault = fault.or_else(|| self.fault_at(&format!("{}/timeout", node.pointer), cx));
        form.child(hint(cx.text("flows.panel.listenTimeoutHint"), cx))
            .children(fault)
    }

    /// A field that holds an event, which is chosen out of a list of its own.
    pub(super) fn event_field(
        &self,
        id: impl Into<SharedString>,
        name: SharedString,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let id = id.into();
        let field = crate::draw::seeks(id.clone(), name, cx);
        let field = field.disabled(!self.is_editable());
        let field =
            field.on_click(cx.listener(move |this, _, window, cx| chosen(this, window, cx)));
        div().relative().min_w_0().child(field).named(id)
    }
}

/// The head of the starter's or a step's panel: its mark on a ground of its own, and its name.
pub fn heading(icon: &'static str, title: impl Into<SharedString>, cx: &App) -> Div {
    let paint = cx.paint();
    let sign = match icon {
        "app-agent-color" => bare_mark(icon, 24., cx),
        _ if words::is_app(icon) => mark(icon, 24., cx).into_any_element(),
        _ => large(icon).size(px(24.)).into_any_element(),
    };
    let tile = row()
        .flex_none()
        .justify_center()
        .size(px(40.))
        .rounded(px(8.))
        .bg(paint.page)
        .text_color(paint.on_surface_variant)
        .child(sign);
    let title = super::form::title_of(title).flex_1();
    row().w_full().gap(px(12.)).child(tile).child(title)
}

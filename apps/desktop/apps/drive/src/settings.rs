//! What Drive does on this computer: where downloads go, whether Office files become documents when they are sent, and
//! how the sync folder goes.

use crate::{
    Drive,
    computer::{At, Folder, SyncFolder},
    disk::{CONVERTS, downloads},
};
use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use gpui_component::{WindowExt, button::ButtonVariants};
use ows_ui::{
    Named, Sides, Words, Workspace,
    checkbox::Checkbox,
    fields::panel,
    parts::{Worded, button, column, field, quiet, row, small_button, symbol},
};

struct Settings {
    drive: Entity<Drive>,
    /// Where the client has a sync folder: a walk through Drive alone has none.
    synced: Option<Entity<SyncFolder>>,
}

impl Drive {
    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let drive = cx.entity();
        let view = gpui::AppContext::new(cx, |cx| {
            // The folder is chosen in a dialog of the system, and Drive tells when it was.
            cx.observe(&drive, |_, _, cx| cx.notify()).detach();
            let synced = Folder::current(cx).is_some();
            let synced = synced.then(|| cx.new(|cx| SyncFolder::new(At::Settings, cx)));
            Settings { drive, synced }
        });
        panel(|cx| cx.text("drive.settings"), 560., view, window, cx);
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let folder = downloads(cx).to_string_lossy().into_owned();
        let converts = Workspace::of(cx).store.choice(CONVERTS).unwrap_or(false);
        let choose = small_button("choose-downloads")
            .worded(cx.text("drive.settings.choose"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.drive
                    .update(cx, |drive, cx| drive.choose_downloads(window, cx));
            }))
            .named("choose-downloads");
        column()
            .gap(px(18.))
            .child(field(
                cx.text("drive.settings.downloads"),
                row()
                    .gap(px(10.))
                    .child(symbol("folder").size(px(18.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(ows_ui::cut::cut(folder)),
                    )
                    .child(choose),
                cx,
            ))
            .child(
                row()
                    .items_start()
                    .gap(px(10.))
                    .child(
                        div()
                            .relative()
                            .child(Checkbox::new("converts").checked(converts).on_click(
                                cx.listener(|_, on: &bool, _, cx| {
                                    Workspace::of(cx).store.choose(CONVERTS, on);
                                    cx.notify();
                                }),
                            ))
                            .named("converts"),
                    )
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .says(cx.text("drive.settings.convert"))
                            .child(quiet(cx.text("drive.settings.convertLead"), cx)),
                    ),
            )
            .children(self.synced.clone())
            .child(
                row().justify_to_end().child(
                    button("done")
                        .primary()
                        .label(cx.text("drive.share.done"))
                        .on_click(|_, window, cx| window.close_dialog(cx))
                        .named("done"),
                ),
            )
    }
}

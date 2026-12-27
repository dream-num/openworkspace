//! The apps of the client. An app is a crate of its own under `apps/desktop/apps`.

use ows_ui::Entry;

pub fn all() -> Vec<Entry> {
    // The search with answers is a part of the assistant.
    ows_knowledge::offer();
    // Files open from every app, and have no place on the rail.
    ows_files::offer();
    // Those that stand on the rail at first come in the page's order (`interfaces/slack/arrange/navigation.ts`).
    let mut all = vec![
        ows_workbench::entry(),
        ows_chat::entry(),
        ows_drive::entry(),
        ows_mail::entry(),
        ows_calendar::entry(),
        ows_todos::entry(),
        ows_meet::entry(),
        ows_flows::entry(),
        ows_forms::entry(),
        ows_sites::entry(),
        ows_contacts::entry(),
        ows_groups::entry(),
        ows_sites::company_entry(),
        ows_sync_folder::entry(),
        ows_projects::entry(),
        ows_approvals::entry(),
        ows_notices::entry(),
        ows_copilot::copilot(),
        ows_copilot::agent(),
        ows_agents::agents(),
        ows_agents::connect(),
        ows_agents::learning(),
        ows_security::entry(),
    ];
    // What Office makes stands after the files, as in the page's list of all apps.
    let files = all.iter().position(|entry| entry.id == "drive");
    let after = files.map_or(all.len(), |at| at + 1);
    all.splice(after..after, ows_office::entries());
    all
}

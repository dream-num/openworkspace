# Projects

A person can start with a name, collect material, work with colleagues and prepare a report. They can archive the result without configuring a model or sending a request for approval.

[Design](DESIGN.md) · [Plan](PLAN.md) · [Project ownership](../../docs/decisions/0122-projects.md)

| | |
| --- | --- |
| Requirements | MOD-01, AGF-011, AGF-018, AGP-031, GLB-021, GLB-045, DEC-BP-001, DEC-AT-117 |
| Today | One app, project store and authorization path. Project assembly and project-linked records run in the same optional module. |
| Depends on | Shared contracts, server and client hosts, localization, SQL repositories and blob storage. Source modules participate through ports and their registered capabilities. |

## Entry points

Open `#/projects` to search and filter projects. Select **New project** to start from scratch or consult an archived project. You start as the owner. The people picker excludes you and anyone already selected. Each project includes a calendar. A group, group mail address or Chat space is optional. Check every selected integration after a partial failure before retrying it.

A project at `#/projects/p/<id>` has an overview, communication, stakeholders, progress, approvals, a relationship graph, related projects, review, past projects and automation. The project header and navigation stay in view while the selected section scrolls. In the overview, open a person's card from their picture or name and follow the task or request from its title.

The Approvals tab is the single entry point for project sign-off. Start a request there or link an existing request. Old register and record links return to the project list. The optional policies view remains at `#/projects/policies`. See [0128](../../docs/decisions/0128-project-approvals.md) for the change to programmatic callers.

Open a project to see a private brief with recent progress, unresolved differences and risks. Each entry links to the underlying source. Expand a resolved or reopened point to check the preceding message. The brief distinguishes missing discussion access from a discussion with no identified risks. The next row shows the next action and the current status of readable project tasks, including undated ones. Select a task state for its list. Materials show the Drive thumbnail when it matches the linked version. The dashboard also shows the latest linked approvals, follow-ups and the next 30 days of events. A linked group or space displays recent messages for members with Chat access. People with posting rights can reply in an active project.

**Approvals** groups linked requests by who can act next. Select the request title to review its status and steps in the project. Open the full request in a new tab to act in Approval Center. Linking an existing request requires a selection and confirmation. Unlinking from the preview requires confirmation and leaves the original request and its history intact.

**Relationship graph** shows your readable links, their origin, time and version. The diagram groups paths by type. Choose a colored legend entry to isolate a type, then choose it again to restore all types. **List** offers the same paths on small screens. Selecting an object shows its evidence beside the graph or in a dialog on narrow screens. A related object outside the search opens in the evidence view. **Back to results** restores the selected result. Source links open in a new tab. Choose **Compare projects** to discover shared objects, members or direct references. Open the owner's card from a suggestion to check who leads the project. Choosing **Compare** adds a temporary second root. Removing it drops its evidence. Nothing is shared by comparison.

In **More**, expand a related project, a previous project or a workflow by its name. Open the original or a run in another tab. Choosing a link requires confirmation, and removing it keeps the original and its permissions intact. A previous project offers a checklist. Create individual tasks or name a disabled workflow copy for the current project. Copying a workflow does not enable it or copy project access.

**Share** lists project participants and access grants separately. Check the audience before granting organization-wide viewing or management access. Removing a grant requires confirmation and leaves other access paths intact. **Edit project** keeps unsaved changes until you save or confirm discarding them. **Archive** shows outstanding work, accepts a note and makes the project read-only after confirmation. Reopen it to resume work.

**Progress report** summarizes current work, upcoming tasks and approval status. Choose a document, presentation or website draft, then confirm generation. Open the result in another tab when ready. Creation never sends a report to the named audience or publishes a site. Reports and approvals protect retained materials from removal and can block permanent project deletion.

**Retrospective** keeps notes while switching tabs within the same project and after a failed request. Reloading the page clears unsaved notes. The report generation capability accepts `reviewNotes` for a document, including an empty string for a review without notes. The review lists readable tasks, approval results and files with numbered sources in the reader’s interface language at creation. The document retains its text when the language changes. Opening the source list checks current access. Open a source in another tab to keep the report in place.

When AI is enabled, a progress report highlights selected completed work, pending approvals and upcoming tasks. A retrospective groups the author's observations by outcome, cause and improvement. Both retain source wording. A failed AI attempt saves a template and keeps the notes available for retry. Retrying saves a separate document. The creation response includes `modelFallback` for HTTP, MCP and CLI callers. Choosing the template explicitly leaves this flag false.

**Review and share** opens the independent review document for inspection and then the standard Drive sharing dialog with viewer access selected. Sharing the document does not grant access to the project or its original sources.

**Ask about this project** opens a private secretary draft. Type `@` to choose another project or a skill. Follow-ups inherit the previous project selection until you exit or select a new project. Each original app still checks access. Opening the graph, asking a question or archiving never notifies a collaborator or grants them additional access.

In **Communication**, copy text from **Quoted passages** or choose **View original** to open the message, highlighted email paragraph or Office comment. The person beside an excerpt is the person who saved it. In **Linked channels**, open a conversation, preview a meeting or link another channel.

The secretary automatically refreshes the discussion in **Overview** and **Communication** while the page is visible. Linked groups and spaces contribute recent messages the reader can open. Personal conversations, mail and comments contribute only explicitly saved, still readable excerpts. When model use is allowed, the secretary can condense linked group messages. The brief also works from direct quotes and task dates. Nothing in the brief changes a stance, creates a proposal or contacts other people.

Project history preserves formal approvals and open requests. Historical standalone records stay in storage for retention and legal holds. They are excluded from project responses, notifications, reports and search. New approvals never create a second record. HTTP, MCP, CLI and automation use the same project operations.

Communication, stakeholders, progress, approvals and the relationship graph are direct tabs. More opens related projects, prior examples, retrospective and automation. In Progress, Link schedule lets a person choose one event or recurring series, or follow an entire calendar. Events linked both ways appear once.

In **New project** or **Edit project**, a manager can record an optional objective, acceptance criteria and deadline. In **Progress** a project editor can add a dated milestone, link readable tasks, mark it achieved and manage predecessor relationships. The percentage uses achieved milestones when present, otherwise completed visible tasks. Only the visible task counts appear under each milestone. The estimated finish is the end of the last scheduled unfinished task.

**Progress** opens a list with unscheduled work first and completed tasks last. Select **Project plan** beside the task count to see objectives, milestones and dependencies. Use **Create** to start a task, event, milestone or instant meeting, or to link existing sources. The Calendar tab uses Calendar's own views, quick entry, full editor and drag controls. The project calendar and its task list are selected by default. Choose **Full calendar** to open the project calendar in a new tab. On the Gantt chart, select a title, bar or event marker to see details within the project. Swipe to scroll or tap a task to change its dates. **Show my calendar** overlays the current viewer's primary calendar locally. Selecting a task opens its schedule and related meetings. **Meet now** creates a room without a calendar entry. **Schedule meeting** starts a Calendar draft with the task title and a Meet link. Choose a repeat rule and add or remove guests before saving. **Add stakeholders** adds other project participants once. Inviting a guest grants no project or task access.

**Gantt** scrolls continuously from 90 days before the earliest scheduled date to 90 days after the latest. Project deadlines, milestones and baseline dates count toward the range. With no dates it opens around today. When a task scrolls completely out of view, a circular arrow appears on the corresponding edge of its row. Select the arrow to center the task. Use **Fit project dates** to frame the schedule within the available zoom levels or **Today** to return to today when it lies within the range.

Task dates and times align in separate start and end rows. Task schedules and baselines open the shared range picker. Choose **Single day** for a one-day task or select both dates before saving. Changing a range keeps the task's clock times. **Schedule meeting** opens Calendar with a separate 30-minute slot, even for a task spanning several days. Add stakeholders and choose **Find a time** to check availability before sending any invitation.

One compact track shows appointments. Select a day with several events to choose one. Event details can promote a linked series to its own row. A video marker opens the corresponding occurrence on its task. Select a milestone diamond to edit it, or link an existing milestone in a task. Drag across dates in the header to start a new task. Expand Plan, Dependencies or Milestone as needed. Compare plan shows gray project-only dates. Dragging or resizing the colored bar changes the Calendar task, dragging the gray bar changes its baseline, and dragging a deadline diamond changes the due date. Drag a connector to a successor to add a dependency. A red arrow flags a conflict. Rescheduling leaves other tasks in place.

From a task, linked file or upcoming project event, **View connections** focuses the graph on the selected object. Selecting the event itself opens the project calendar at the occurrence. A recurring discussion can end on the project deadline, on a date, after a count or continue indefinitely. Check the preview before saving.

**Overview**, **Focus** and **All connections** control graph density. For a dense project, Overview shows totals by relationship and curves between types. Select a total to inspect that relationship. Selecting a node focuses on direct connections. Select a row in the side panel to move to that object or its link icon to inspect the source. Solid links come from readable records. A dashed match shows an explicit, unambiguous title in a readable quote as a possible mention. Neither matching nor navigation writes a link or notifies anyone.

In an Office editor, open **Projects** in the upper-right corner to see the active projects you can access for that file. On Whiteboard, use the project icon in the floating bar. A single project opens directly. If several projects share the file, a unique match with a meeting on your current schedule selects the project. Otherwise, choose one from the list. You can change the selection before pinning a version. Generated reports keep their source references available after the project is archived.

**Pin current version to project** saves a snapshot and leaves the file editable. **Link version and lock file** also blocks edits to the file until someone with edit access unlocks it in Drive. Locking from the editor requires the Owner or Editor role in the project and edit access to the file.

When a linked Office file changes, **Compare versions** opens the linked revision beside the latest version. If additional revisions are available, use **Compare with** to choose another one. The project keeps its original link. Opening and closing the comparison leaves the file unchanged.

A department administrator with `projects.policies.draft` may prepare their own policy drafts for the assigned departments. The service checks the old and new scope on edits. This grant leaves other authors' drafts, Drive permissions and the separate publication check unchanged.

## Ownership

[Project operations](server/project-capabilities.ts) expose the same checks to the page and programs. See the [project contract](../../platform/core/src/projects.ts) and [record contract](../../platform/core/src/project-records.ts). [Authorization](../authorization/README.md) controls initiation and sharing. Groups and project access are independent. [Approvals](../approvals/README.md) owns templates and routing. [Calendar](../calendar/README.md) owns event edits. [Knowledge](../knowledge/README.md) stores schedule history when installed. [Studio](../automation/README.md) runs automations. Every operation runs as the acting person or delegated agent.

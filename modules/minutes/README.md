# Meeting minutes

Decisions mentioned by speakers remain cited points in the minutes. Generating a summary sends no proposal or stance request. The original transcript, sharing rules, task suggestions and explicit workflows keep their own policies.

Minutes of a meeting written by a model from its transcript, with evidence for every point and a person's edits kept.

With Knowledge installed, employees can find cited points in minutes they may read. A decision or action returned by Knowledge opens the corresponding point with its original recording time. After an edit, a new search returns the current citation. If the organization enables colleague suggestions, a cited transcript segment can identify a speaker whom a person has confirmed. Knowledge checks the minutes, transcript and recording for each reader. The organizer's attendance report keeps its own access rules.

Technical design and package boundaries are in [DESIGN.md](DESIGN.md). Delivery steps are in [PLAN.md](PLAN.md).

**Share** in the meeting heading gives a selected employee read access to the minutes, transcript and recording by default. The organizer can choose **Minutes only** to share the text alone. Both choices require permission to share the entire source chain. Switching to **Minutes only** removes the direct viewer grants from the full share. **Remove viewer access** removes both scopes. Higher roles and inherited grants stay in place. A meeting without a recording offers the minutes and transcript together, or just the minutes. Employees who attended may request either scope from Meet or Calendar before anyone creates an Office document.

The organizer decides requests through the workspace approval inbox. Approval rechecks attendance, organization membership, the organizer and the minutes revision. The decision and grants commit together. The independent text permission lets the recipient read the summary and items through `minutes.brief.get`. Source links and the full reader still require full access. An employee may ask for the recording and transcript later.

For a direct promise such as “I’ll send the report”, compare the suggested speaker with the cited words. **Confirm owner** saves your choice. In the web reader, **Send task** sends just that action. You can also send all confirmed, unsent actions together. The recipient sees each proposal in Tasks and can accept it before working on it. If you change the title, owner or deadline of a pending proposal, **Update task** applies that change. A personal Flow you enabled can still propose actions automatically.

If speech recognition misses an employee's name, play the cited recording, select **Choose an owner** and save the employee on the action. An open proposal moves to that employee. Clear a mistaken suggestion to leave the action with the organizer for review. Proofreading another passage and regenerating the same action preserves the choice and task. Changed action evidence or indistinguishable actions need a fresh review.

| | |
| --- | --- |
| Work packages | R1, R7, MA2 (minutes from kept live transcripts) |
| Requirements | [RTC-001 and RTC-060](../../docs/requirements-rtc-meet.md) |
| Today | A person can request a private draft from a finished transcript, read the resulting points and play the supporting speech. In the recording reader they can also expand spoken passages that no point cites and hear their source audio. A deadline quotation and any suggested date stay separate from the confirmed action owner and due date. Authorized editors can choose a current organization member, set or clear a calendar deadline, correct a point, retain its citations and download the draft as Markdown. With Drive and Office installed, **Edit in Docs** opens a personal Univer Smart Doc for that revision with cited summary points and next steps. **Open minutes document** returns to the same file and preserves edits. Open the document in Docs to share it independently. After proofreading, opening an older transcript recovers its own minutes and Doc. The organization enables a structured text model for this use. In Flows, each person can turn on private minutes for their own completed transcripts and, separately, save a cited Doc and receive a single link in their notifications. |

With AI meeting notes enabled, Meet requests a private transcript and cited summary for the organizer. Both use the same replay.

The meeting organizer can also choose **Request private notes** in the active recording’s panel. The request applies to the whole selected recording. Its transcript and cited Smart Doc remain private to the organizer, including when co-hosts start and stop recording and the organizer leaves before it is saved.

An organization can enable **Automatically take meeting notes**. After the original organizer's automatic transcript is complete, the workspace rechecks its source revision and the organizer's access, drafts cited notes with the configured model and creates a private Smart Doc when Office and Drive are available. Editing or deleting that document keeps the user's changes on retries. Filing checks the original call and the current meeting setting again inside the Drive transaction. A missing model leaves the recording and transcript available.

With Tasks installed, the organizer can enable **Propose tasks from meetings I organize** in Flows or send selected actions from the recording reader. An explicit owner must match a unique current employee. Other actions wait for the organizer. Employees can confirm a different title or due date, transfer the proposal or dismiss it. A task grants access only to its own content. Readers who already have access can go from the task to the cited words and recording time and back.

In a meeting decision's ontology example, **Speech cited by both items** opens the human-attributed statement cited by the decision and the action. Once the employee confirms the proposed task, its current owner, title and status link to Tasks. A transfer waits for the new owner to confirm. The employee can open their accepted report while its current text matches the digest they reviewed. A changed report requires a new review. The minutes, task and document each retain their own access.

Selecting Meeting minutes installs Transcription and AI models. Minutes refer to the transcript as evidence.

Run `pnpm test:e2e tests/meeting-action-evidence.spec.ts` against a built workspace to review [the two-person weekly report meeting](../../tests/support/weekly-report-meeting.ts). The organizer can correct Bob's speaker label, read his Friday commitment alongside an unassigned staffing action and play an omitted budget discussion. Desktop Chrome and a 390 × 844 viewport both replay the budget passage from its original recording. In the narrow reader, an edit to the unassigned action survives a reload and retains its source. The 8.2-second Opus fixture contains synthesized voices. The speech and minutes providers return fixed responses so repeated runs have the same evidence.

The [documents skill](../../protocols/mcp/skills/documents/SKILL.md) shows a person's agent how to make a separate native action tracker, presentation or whiteboard from minutes the person may export. Run `node --test --test-concurrency=1 tests/verification/meet/office-deliverables.mts` to exercise the employee's MCP connection, the supporting passages, and the resulting file contents and access on SQLite and PostgreSQL. This drill uses synthetic speech and model responses.

## Reading meeting minutes

A short conversation can need only a paragraph and its follow-ups. Longer discussions can have their own headings. A launch review can explain why the scope changed and what still needs approval. A training session can follow the steps and examples. Each subject can use a different approach in the same meeting. Nobody needs to choose a template.

The overview and each subject link to the original speech. For a long recording, the service shortlists original passages from each section and checks the choices together before drafting the narrative. It reviews assignments and deadlines separately. Each section has a share of the available space, so an early discussion cannot use the entire budget. The shortlist can still miss details. It verifies segment IDs, revisions and times. People can follow those citations to check the wording.

The overview lives alongside the indexed points. Existing links, corrections and action slots keep their original indices. Older drafts, a corrected point or a resumed live draft can use a short selection of existing points without sending any of them back to the model. Changes to the assignee or due date alone retain the narrative. Markdown and private Docs use the same revision as the reader.

## Verify private model minutes

Install the [optional model service](../../services/llm/README.md) dependencies, set `WORKSPACE_LLM_DIRECTORY` to the directory containing its pinned Qwen chat weights, and provide the usual disposable PostgreSQL fixture. Run `node --test --test-concurrency=1 tests/verification/meet/native-minutes.mts` from the workspace root. On SQLite and PostgreSQL the drill supplies one known transcript passage, generates minutes with the actual private CPU model, checks the cited recording time over HTTP and MCP, saves a native Doc, and verifies that a second member cannot read either artifact. The [native speech drill](../transcription/README.md) covers audio recognition separately.

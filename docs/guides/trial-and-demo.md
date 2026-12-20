# Four-week team trial and project approvals

## 1. Choose a trial configuration

Projects work with or without a model. Run the same trial in either configuration.

| Configuration | What to try |
| --- | --- |
| No model connection | Create a project, invite people, link messages and files, follow tasks, submit an approval and generate a report or retrospective from a template. |
| A provider connected in **Admin › Apps › AI models** | Try the same workflow with a model assigned to project reporting. Check the generated draft against the source links before sharing it. |

## 2. Review feature suites

Under **Admin › Account › Feature suites**, check which features are available to the team.

- `workspace.core` stays enabled. It includes Drive, Office, Chat, Mail, Calendar, Tasks, Contacts, Meet, Help Centre and Send feedback.
- `automation.flows` enables Approvals, Forms and Flows by default.
- `projects.core` enables Projects by default. Administrators can restrict project creation in **Admin › Apps › Projects**.
- `ai.assistant` is enabled by default when a model is available.
- `policies` is optional. Enable it to try dated policies under **My policies**.
- `ai.operations` is optional and requires a model.

## 3. Run the trial

1. **Week 1** — Invite the team. Create a project with a name and add participants. Ask a participant to find the project and open a colleague's profile. Check that an unrelated account cannot read the project.
2. **Week 2** — Link a discussion and a file. Add a task and a milestone. Follow a link to the original message and check that only readers of that conversation can see it.
3. **Week 3** — Open **Approvals** inside the project. Start a request from a published template or link an existing request. Preview the request without leaving the project. Have the designated reviewer respond, then verify the result in the project. Try withdrawing another request. The approval request is the single source of its status.
4. **Week 4** — Generate a progress report for stakeholders and a retrospective with lessons for the team. Check the source links and audience before sharing. Review submissions in **Admin › Reporting › Product feedback**.

## 4. Repeat the checks locally

The API tests use isolated accounts. The browser tests use the production client and Chrome.

```bash
node --experimental-strip-types --test --test-concurrency=1 apps/api/src/projects.test.ts apps/api/src/project-channels.test.ts
pnpm build
pnpm exec playwright test tests/project-dashboard.spec.ts tests/project-creation.spec.ts tests/project-more.spec.ts tests/feedback-help-bp82.spec.ts --workers=1
```

### Optional Feedback Webhook Forwarding

Product feedback issues are always stored locally in `product_feedback_issues` with zero external accounts required. Operators who also want submissions mirrored to an external tracker can set:

- `WORKSPACE_FEEDBACK_ISSUE_URL`: HTTP/HTTPS webhook endpoint receiving the sanitized, PII-free feedback JSON payload.
- `WORKSPACE_FEEDBACK_ISSUE_TOKEN`: Optional Bearer token sent in the `Authorization` header (never logged or returned to clients).

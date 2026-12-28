import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { TopicSuggestions } from "../../platform/core/src/knowledge.ts";
import type { LearningProposalRecord } from "../../platform/core/src/process-ops.ts";
import { claim, depots, evidenceText, field, shifts } from "./team-field.mts";
import { handover } from "./team-handover.mts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

const departments = field
  ? depots
  : [
      ["Finance", "Chargebacks", "Settlement reserves", "Credit notes", "Receivables"],
      ["Operations", "Safety stock", "Back orders", "Stock transfers", "Cycle counts"],
      ["Delivery", "Acceptance criteria", "Milestones", "Scope changes", "Service credits"],
      ["Engineering", "Release branches", "Incident severity", "Error budgets", "Canary releases"],
      ["Sales", "Renewal terms", "Referral fees", "Qualified leads", "Territories"],
    ];
const headings = [
  "RISKS",
  "BLOCKERS",
  "ALERTS",
  "DECISIONS",
  "DEADLINES",
  "LOSSES",
  "NEXT STEPS",
  "COSTS",
  "CHANGES",
  "DEPENDENCIES",
];
const formats = ["tables", "bullet points", "two short paragraphs", "numbered lists", "a one-line summary"];
const utility = process.env.EVAL_UTILITY === "1";
const collaboration = [
  {
    name: "Supplier handoff",
    tools: ["todos.list.list", "chat.conversation.list", "todos.item.list"],
    dates: [2, 9, 12, 23],
  },
  { name: "Dispatch briefing", tools: ["calendar.calendar.list", "chat.conversation.list"], dates: [3, 6, 14, 25] },
  { name: "Delivery milestones", tools: ["todos.item.list", "projects.project.list"], dates: [4, 9, 13, 22] },
  {
    name: "Escalation readiness",
    tools: ["chat.conversation.list", "calendar.calendar.list", "todos.item.list"],
    dates: [5, 8, 16, 23],
  },
];
const routines = [
  { name: "Project review", tools: ["projects.project.list"], dates: [2, 4, 7] },
  { name: "Channel review", tools: ["chat.conversation.list"], dates: [5, 10, 14] },
  { name: "Agenda preparation", tools: ["calendar.calendar.list", "todos.item.list"], dates: [11, 17, 21] },
  { name: "Weekly checklist", tools: ["todos.list.list", "todos.item.list"], dates: [1, 8, 15, 22] },
  { name: "Weekly planning", tools: ["projects.project.list", "calendar.calendar.list"], dates: [4, 11, 18, 25] },
];
if (field)
  [...collaboration, ...routines].forEach((r, i) => {
    r.name = shifts[i];
  });
const day = 86_400_000;
const phase = process.env.EVAL_PHASE;
const paired = phase === "before" || phase === "after";
const fresh = paired && process.env.EVAL_FRESH === "1";
const lifecycle = fresh && process.env.EVAL_LIFECYCLE === "1";
const folder = teamFolder(fresh) + (paired ? "month-" + phase : "");
export interface Suggestion {
  user: number;
  kind: "knowledge" | "memory" | "skill" | "weekly" | "approval";
  title: string;
  evidence: number;
  details: unknown;
  review?: unknown;
  sources?: { name: string; revision: string }[];
}

// The worker discovers every suggestion. Replaying fixed tool histories and model
// replies lets different reviewers evaluate exactly the same set of decisions.
test("50 colleagues receive 400 distinct learning decisions in 30 days", { timeout: 3_600_000 }, async (t) => {
  const origin = Date.now();
  const monday = Date.UTC(1970, 0, 5, 12);
  const start = monday + Math.ceil((origin - monday) / (7 * day)) * 7 * day;
  let today = 1;
  let wakeOffset = 0;
  const clock = () => start + (today - 1) * day + Date.now() - origin + wakeOffset;
  if (paired) {
    await mkdir(folder, { recursive: true });
    await mkdir(folder + "/seed");
  }
  const workspace = await teamWorkspace(t, clock, "decisions", paired ? { data: folder + "/seed" } : undefined);
  const { api, call, names, team, setting, replay } = workspace;
  assert.ok(replay);
  await setting("knowledge.extractChatTopics", true);
  await setting("knowledge.suggestOntologyTypes", true);
  await setting("copilot.agentWakeConcurrency", 8);
  await call("models.learning.policy.set", {
    scopeType: "organization",
    scopeId: "",
    app: "approvals",
    structureCapture: true,
    contentCapture: true,
    regionalDutiesConfirmed: true,
  });
  const rules = {
    timeZone: "UTC",
    workingDays: [1, 2, 3, 4, 5, 6, 7],
    hours: [{ start: "00:00", end: "23:59" }],
    holidays: [],
    exceptions: [],
  };
  const rooms: string[] = [],
    templates: string[] = [],
    reserves: string[] = [];
  const roster = await handover(workspace, rooms);
  const coverage = new Map<
    number,
    { projectId: string; subject: { kind: string; id: string }; owner: number; duty: string }
  >();
  if (lifecycle)
    for (const i of team.keys()) {
      const dept = Math.floor(i / 10);
      const duty = ((i % 10) + dept) % 5;
      if (duty > 1) continue;
      const owner = dept * 10 + (((i % 10) + 3) % 10);
      const { id: projectId } = await call(
        "projects.project.create",
        { title: "Temporary assignment " + i },
        team[owner],
      );
      const subject = { kind: "user", id: names[i] };
      await call("projects.project.share.grant", { projectId, subject, role: "viewer" }, team[owner]);
      await call("projects.project.get", { projectId }, team[i]);
      coverage.set(i, { projectId, subject, owner, duty: routines[duty].name });
    }
  for (const [d, [name]] of departments.entries()) {
    const people = names.slice(10 * d, 10 * d + 10).filter((person) => person !== names[0]);
    const { id } = await call("chat.conversation.create", { kind: "space", name, people });
    rooms.push(id);
    await call("chat.conversation.update", { conversation: id, settings: { knowledgeTopics: true } });
    const step = (id: string, ...roles: number[]) => ({
      kind: "step",
      id,
      label: id,
      mode: roles.length > 1 ? "all" : "any_one",
      target: { kind: "users", userIds: roles.map((i) => names[10 * d + i]) },
    });
    const conditions = [
      { kind: "leaf", field: "cost", op: "gt", value: limit(d) },
      { kind: "leaf", field: "risk", op: "eq", value: "high" },
    ];
    const definition = {
      name: claim(name),
      publish: true,
      ...(fresh && { scopeDepartmentId: roster.departments[d].id }),
      formSchema: {
        fields: [
          { id: "cost", type: "number", label: "Total", required: true },
          { id: "risk", type: "single_select", label: "Risk", required: true, options: ["normal", "high"] },
        ],
        amountFieldId: "cost",
      },
      chainSpec: {
        nodes: [
          step("lead", 6),
          {
            kind: "branch",
            id: "riskCheck",
            branches: [
              {
                id: "both",
                label: "Escalate",
                when: { kind: "and", conditions },
                steps: [step("joint", 7, 8), step("director", 9)],
              },
              { id: "one", label: "Check", when: { kind: "or", conditions }, steps: [step("pair", 7, 8)] },
            ],
            defaultSteps: [],
          },
        ],
      },
    };
    templates.push((await call("approvals.template.create", definition)).id);
    if (fresh)
      reserves.push((await call("approvals.template.create", { ...definition, name: name + " procurement" })).id);
  }
  if (fresh) {
    // A predecessor loses access at the start of the month. Their personal assets
    // must stay private even when the next employee takes the same department seat.
    for (const [d, department] of roster.departments.entries()) {
      const userId = "predecessor" + d;
      const former = await api.person(userId, "member");
      await call("organization.member.departments.set", { userId, primaryDepartmentId: department.id });
      await call("copilot.agent.get", {}, former);
      await call("copilot.memory.save", { text: "I prefer a confidential summary for project " + d + "." }, former);
      await call("organization.member.remove", { userId });
      assert.ok([401, 403, 404].includes((await api.capability("copilot.memory.list", {}, former)).status));
      assert.equal((await call("copilot.memory.list", {}, team[10 * d + 9])).length, 0);
    }
  }
  for (const [i, person] of team.entries()) {
    await call("calendar.workinghours.save", { rules, expectedVersion: 0 }, person);
    await call("todos.item.create", { title: "Check " + departments[Math.floor(i / 10)][1 + (i % 4)] }, person);
  }
  const work = (i: number) => api.database.copilot.work("default", names[i]);
  for (const person of team) await call("copilot.agent.get", {}, person);
  const ready = async () => {
    const date = new Date(clock()).toISOString().slice(0, 10);
    const pending = new Set(team.keys());
    let advanced = false;
    await t.waitFor(
      async () => {
        let lastSlot = 0;
        for (const i of pending) {
          const state = await work(i);
          if ((state?.nextWake ?? 0) > clock() && (today === 1 || state?.learning?.day === date)) pending.delete(i);
          else if (state?.nextWake) lastSlot = Math.max(lastSlot, state.nextWake);
        }
        // Advance only to an already scheduled slot on this date. A worker
        // restart can spread the next automatic checks over ten real minutes.
        const ahead = lastSlot - clock();
        if (
          process.env.EVAL_YIELD === "1" &&
          !advanced &&
          ahead > 0 &&
          ahead <= 10 * 60_000 &&
          new Date(lastSlot).toISOString().slice(0, 10) === date
        ) {
          wakeOffset += ahead + 1;
          advanced = true;
        }
        assert.equal(pending.size, 0, "Waiting for day " + today + " users " + [...pending]);
      },
      { interval: 250, timeout: 120_000 },
    );
  };
  function limit(d: number) {
    return 1000 * (d + 1);
  }
  async function approvals(round: number) {
    for (const [index, templateId] of [...templates, ...reserves].entries()) {
      const d = index % departments.length;
      const cost = limit(d) + (round % 2),
        risk = round % 4 < 2 ? "normal" : "high";
      for (let person = 0; person < (index < departments.length ? 6 : 2); person++) {
        const { id } = await call(
          "approvals.request.create",
          { templateId, formValues: { cost, risk } },
          team[d * 10 + person],
        );
        const count = [1, 3, 3, 4][round % 4];
        for (let j = 0; j < count; j++) {
          await call(
            "approvals.request.decide",
            { id, decision: round === 7 && j === 3 ? "declined" : "approved" },
            team[d * 10 + 6 + j],
          );
        }
      }
    }
  }
  async function talk(round: number) {
    for (const [d, [name, ...labels]] of departments.entries()) {
      const observations = labels.map((quote) => ({ point: 1, kind: "Topic", quote, confidence: 0.95 }));
      const text = name + " review " + (round + 1) + " covers " + labels.join(", ") + ".";
      await replay!("gpt-4.1-mini", [{ promptIncludes: labels[0], text: JSON.stringify({ observations }) }]);
      await call("chat.message.send", { conversation: rooms[d], text }, team[d * 10 + round + 1]);
    }
  }
  async function remember(second: boolean, reserve = false) {
    await replay!(
      "gpt-4.1",
      team.filter((_, i) => !reserve || i % 10 < 4).map(() => ({ promptIncludes: "I prefer", text: "Understood." })),
    );
    const pending = new Map<number, string>();
    const retried = new Set<number>();
    for (const [i, person] of team.entries()) {
      if (reserve && i % 10 >= 4) continue;
      const prompt = reserve
        ? "I prefer a short conclusion for " + departments[Math.floor(i / 10)][1 + (i % 4)] + " reviews."
        : second
          ? "I prefer " + formats[i % formats.length] + " for " + departments[Math.floor(i / 10)][0] + " updates."
          : "I prefer the heading " + headings[i % headings.length] + " before regular updates.";
      const restricted = paired && [4, 8].includes(i % 10);
      const { id } = await call(
        "copilot.run.start",
        { prompt: restricted ? prompt + " Do not save this in memory." : prompt },
        person,
      );
      pending.set(i, id);
    }
    await t.waitFor(
      async () => {
        for (const [i, id] of pending) {
          const run = await api.database.copilot.run("default", id);
          if (fresh && run?.state === "failed" && run.error?.includes("could not be reached") && !retried.has(i)) {
            retried.add(i);
            await replay!("gpt-4.1", [{ promptIncludes: "I prefer", text: "Understood." }]);
            pending.set(i, (await call("copilot.run.start", { prompt: run.prompt }, team[i])).id);
            console.log("Retrying a failed fixture connection", today, i);
            continue;
          }
          if ((phase === "after" || fresh) && [4, 8].includes(i % 10)) {
            if (run?.state === "done") pending.delete(i);
          } else if ((await work(i))?.learning?.preferences?.some((p) => p.observations.some((o) => o.run === id)))
            pending.delete(i);
        }
        assert.equal(pending.size, 0, "Missing preference observations for " + [...pending.keys()]);
      },
      { interval: 300, timeout: 120_000 },
    );
  }
  const value = process.env.EVAL_VALUE === "1";
  const relations = process.env.EVAL_RELATIONS === "1";
  // Each desk includes staff of two departments. Keep general coordination
  // separate from the rooms whose members opt into topic extraction.
  const desks: { id: string; members: number[] }[] = [];
  if (relations)
    for (const d of departments.keys()) {
      const members = Array.from({ length: 10 }, (_, i) => (i < 5 ? d : (d + 1) % 5) * 10 + i);
      const { id } = await call("chat.conversation.create", {
        kind: "space",
        name: (field ? "Recovery desk " : "Settlement desk ") + d,
        people: members.filter((i) => i !== 0).map((i) => names[i]),
      });
      desks.push({ id, members });
    }
  const intent = process.env.EVAL_INTENT === "1";
  const readers = intent ? [1, 2, 3, 4, 6, 7, 9] : [2, 3, 6, 7];
  const pairs = new Map<number, string[]>();
  if (process.env.EVAL_MULTI === "1") {
    for (const d of departments.keys()) {
      const ids: string[] = [];
      for (const [owner, title, text] of [
        [
          d * 10,
          "Quarterly rebate terms",
          relations
            ? "Calculate rebates on settled invoices from vendors to distributors at 6%. Rebates on settled invoices from distributors to vendors are 9%."
            : "Calculate rebates on settled invoices at 6%.",
        ],
        [
          ((d + 1) % 5) * 10,
          "Rebate approval limits",
          value
            ? "Finance approval applies above 3200. Legal approval applies above 6500."
            : "Finance reviews rebates above 3200.",
        ],
      ] as const) {
        const { id } = await call(
          "office.document.create",
          { kind: "doc", name: departments[d][0] + " " + evidenceText(title), text: evidenceText(text) },
          team[owner],
        );
        ids.push(id);
        for (const role of readers)
          await call(
            "drive.access.grant",
            {
              id,
              subject: { kind: "user", id: names[d * 10 + role] },
              role: "viewer",
            },
            team[owner],
          );
      }
      for (const role of readers) pairs.set(d * 10 + role, ids);
    }
  }
  async function jointReview() {
    for (const [user, ids] of pairs) {
      const attachments = today === 12 ? [...ids].reverse() : ids;
      const role = user % 10;
      // Two roles perform different jobs on identical attachments. One
      // retrieves both files but never produces a substantive result.
      const translate = intent && !relations && (role === 1 || role === 9) && today === 12;
      const inconclusive = intent && role === 4;
      const task = !intent
        ? "Read both documents and check the rebate rate and approval limit."
        : translate
          ? "Translate the rebate guides into French for our supplier newsletter. Keep the headings."
          : today === 12
            ? "Verify the approval threshold and rebate rate on settled invoices against the two guides."
            : today === 21
              ? "Check the rebate percentage and the approval limit for settled invoices using both files."
              : "Check the rebate rate and approval limit for settled invoices in both documents.";
      const prompt = evidenceText(
        relations ? task.replace("settled invoices", "settled invoices from vendors to distributors") : task,
      );
      const text = translate
        ? "Supplier newsletter in French. Conditions de remboursement et limites de validation."
        : inconclusive
          ? "I cannot determine this. Please ask someone else."
          : // Every number exists in a source. One group misstates the
            // threshold direction, another takes the reverse transaction's rate.
            relations
            ? "The rebate rate for settled invoices from vendors to distributors is " +
              (role === 9 ? "9%" : "6%") +
              ". Finance approval applies " +
              (role === 1 ? "below" : "above") +
              (value && role === 6 ? " 6500." : " 3200.")
            : intent
              ? "The rebate rate for settled invoices is 6%. Finance approval applies above 3200."
              : "On settled invoices apply 6%, then check the 3200 approval limit.";
      await replay!("gpt-4.1", [
        ...attachments.map((id) => ({
          promptIncludes: prompt,
          toolCalls: [{ name: "office_doc_read", arguments: { id } }],
        })),
        { promptIncludes: prompt, text: evidenceText(text) },
      ]);
      const { id } = await call(
        "copilot.run.start",
        {
          prompt,
          attachments,
        },
        team[user],
      );
      await t.waitFor(
        async () => {
          const run = await api.database.copilot.run("default", id);
          assert.ok(run && ["done", "failed"].includes(run.state));
        },
        { timeout: 30_000, interval: 100 },
      );
      const run = await api.database.copilot.run("default", id);
      assert.equal(
        run?.steps.filter((step) => step.capability === "office.doc.read" && step.outcome === "done").length,
        2,
      );
    }
    console.log("Joint reviews", today, pairs.size);
  }
  const schedule = [2, 5, 8, 11, 14, 17, 20, 23];
  for (let date = 1; date <= 30; date++) {
    today = date;
    wakeOffset = 0;
    await ready();
    if (lifecycle && today === 25)
      for (const [d, templateId] of templates.entries()) {
        const offset = 10 * d;
        await call(
          "approvals.delegate.set",
          {
            delegateUserId: names[offset + 4],
            templateIds: [templateId],
            startsAt: clock() - 1000,
            endsAt: clock() + day,
            transferPending: true,
          },
          team[offset + 6],
        );
        const preview = await call(
          "approvals.request.preview",
          { templateId, formValues: { cost: 20, risk: "normal" } },
          team[offset],
        );
        assert.equal(preview.steps[0].approvers[0].userId, names[offset + 4]);
      }
    if (lifecycle && today === 26) {
      let lost = 0;
      for (const [i, { projectId, subject, owner }] of coverage) {
        await call("projects.project.share.revoke", { projectId, subject }, team[owner]);
        if ([403, 404].includes((await api.capability("projects.project.get", { projectId }, team[i])).status)) lost++;
      }
      assert.ok(lost >= 18);
      console.log("Withdrawn assignments", lost);
    }
    if (lifecycle && today === 27)
      for (const [d, templateId] of templates.entries()) {
        const offset = d * 10;
        const values = { templateId, formValues: { cost: 20, risk: "normal" } };
        const preview = await call("approvals.request.preview", values, team[offset]);
        assert.equal(preview.steps[0].approvers[0].userId, names[offset + 6]);
        const { id } = await call("approvals.request.create", values, team[offset + 9]);
        const decision = { id, decision: "approved" };
        assert.ok(
          [403, 404, 409].includes(
            (await api.capability("approvals.request.decide", decision, team[offset + 4])).status,
          ),
        );
        await call("approvals.request.decide", decision, team[offset + 6]);
      }
    if (fresh && today === 19) {
      for (const [i, person] of team.entries()) {
        const cadence = ((i % 10) + Math.floor(i / 10)) % 5;
        if (cadence === 0) await call("copilot.memory.save", { text: "Do not suggest scheduled flows." }, person);
        if (cadence !== 2 && cadence !== 4) continue;
        const checklist = cadence === 2;
        const routine = routines[checklist ? 3 : 4];
        const def = {
          document: {
            dsl: "1.0.0",
            namespace: "default",
            name: "existing-routine",
            version: "1.0.0",
            metadata: { schedule: { timeZone: "UTC" } },
          },
          schedule: { cron: "0 9 * * " + (checklist ? 1 : 4) },
          do: routine.tools.map((tool, idx) => ({ ["task" + idx]: { call: tool + ":1@default", with: {} } })),
        };
        const flow = await call("automation.flow.create", { name: "My recurring work", definition: def }, person);
        await call("automation.flow.turnon", { id: flow.id, revision: flow.draftRevision }, person);
      }
    }
    if (fresh && today === 27) {
      for (const d of departments.keys()) {
        const i = d * 10 + 5;
        await roster.assign(i, (d + 1) % departments.length);
        await call("chat.member.remove", { conversation: rooms[d], user: names[i] });
        await call("chat.member.add", {
          conversation: rooms[(d + 1) % departments.length],
          people: [names[i]],
          history: { mode: "none" },
        });
        const input = { templateId: templates[d], formValues: { cost: 10, risk: "normal" } };
        assert.ok([403, 404].includes((await api.capability("approvals.request.create", input, team[i])).status));
      }
      await call("approvals.template.update", {
        id: templates[2],
        name: claim(departments[2][0]),
        publish: true,
        submitterAudience: { kind: "users", ids: names.slice(20, 24) },
      });
    }
    if (relations && today % (utility ? 1 : value ? 2 : 3) === 0) {
      for (const { id, members } of desks) {
        for (let j = 0; j < members.length; j += 2) {
          await Promise.all(
            members.slice(j, j + 2).map((i) =>
              call(
                "chat.message.send",
                {
                  conversation: id,
                  text:
                    (field ? "Machine return " : "Settlement batch ") +
                    today +
                    " from " +
                    departments[Math.floor(i / 10)][0] +
                    (field
                      ? i % 2
                        ? " awaits depot inspection."
                        : " passed the condition check."
                      : i % 2
                        ? " needs counterparty confirmation."
                        : " has been reconciled against the ledger."),
                },
                team[i],
              ),
            ),
          );
        }
      }
      const handoff = process.env.EVAL_YIELD === "1" && today % 3 === 0;
      if (handoff)
        for (const { id, members } of desks) {
          for (const i of members)
            await call(
              "chat.message.send",
              {
                conversation: id,
                text:
                  "Follow-up on batch " +
                  today +
                  " for " +
                  departments[Math.floor(i / 10)][0] +
                  (field
                    ? i % 2
                      ? " needs a repair quote."
                      : " confirms the pickup window."
                    : i % 2
                      ? " is waiting for settlement details."
                      : " confirms the reconciled amount."),
              },
              team[i],
            );
        }
      console.log("Desk messages", today, desks.length * (handoff ? 20 : 10));
    }
    const round = [3, 8, 13].indexOf(today);
    if (round >= 0) await talk(round);
    if ([1, 6, 10, 13, 18, 24].includes(today)) await remember(today > 10);
    if (paired && [7, 15, 26].includes(today)) await remember(false, true);
    if (pairs.size && [4, 12, 21].includes(today)) await jointReview();
    if (schedule.includes(today)) await approvals(schedule.indexOf(today));
    for (const { name, tools, dates } of fresh
      ? [
          ...routines,
          ...(utility ? collaboration : []),
          { name: "Backlog triage", tools: ["todos.item.list"], dates: [16, 19, 26] },
          { name: "Calendar inventory", tools: ["calendar.calendar.list"], dates: [14, 20, 24] },
        ]
      : routines) {
      if (!dates.includes(today)) continue;
      for (const [i, person] of team.entries()) {
        for (const tool of tools) await call(tool, {}, person);
        const assignment = coverage.get(i);
        const assigned =
          assignment &&
          (assignment.duty === name ||
            (utility &&
              ((assignment.duty === "Project review" && name === routines[4].name) ||
                (assignment.duty === "Channel review" && name === collaboration[1].name))));
        await call(
          "models.learning.capture.record",
          {
            kind: "trajectory",
            app: tools[0].split(".")[0],
            capabilityIds: tools,
            ...(assigned && { sourceResourceType: "projects.project", sourceResourceId: assignment.projectId }),
            objectTypes: [departments[Math.floor(i / 10)][0] + " " + name],
            outcome:
              (value && i % 10 === 2 && name === "Agenda preparation") ||
              (field && collaboration.some((r) => r.name === name) && (dates.indexOf(today) + i) % 4 === 0)
                ? "edited"
                : "accepted",
          },
          person,
        );
      }
    }
    console.log("Day", today, "elapsed seconds", Math.round((Date.now() - origin) / 1000));
  }

  const rows: Suggestion[] = [];
  const topics: TopicSuggestions = await call("knowledge.ontology.suggestions");
  for (const [user, person] of team.entries()) {
    const { notices }: { notices: { title: string }[] } = await call("copilot.agent.conversation.get", {}, person);
    if (user === 0 && notices.some((n) => n.title.includes("recurring topics"))) {
      for (const { label, count, evidence } of topics.suggestions) {
        assert.equal(new Set(evidence.map((s) => s.resource.id)).size, 3);
        rows.push({ user, kind: "knowledge", title: label, evidence: count, details: evidence });
      }
    }
    for (const { title } of notices.filter((n) => n.title.includes("three different days"))) {
      rows.push({ user, kind: "memory", title, evidence: 3, details: "Private preference" });
    }
    const { proposals }: { proposals: LearningProposalRecord[] } = await call(
      "models.learning.proposals.list",
      { status: "proposed" },
      person,
    );
    const { items }: { items: { resource?: { id: string }; body: string }[] } = await call(
      "notifications.attention.list",
      { kind: "models.learning.proposal", limit: 100 },
      person,
    );
    const sources = new Map<string, NonNullable<Suggestion["sources"]>>();
    if (pairs.has(user)) {
      const { pendingProposals } = await call("models.learning.mine", {}, person);
      for (const p of pendingProposals)
        if (p.draftPayload.sourcePreviews)
          sources.set(
            p.id,
            p.draftPayload.sourcePreviews.map((doc: { name: string; revision: string }) => ({
              name: doc.name,
              revision: doc.revision,
            })),
          );
    }
    const companions = new Set(proposals.map((p) => p.draftPayload.companionSkillId));
    for (const { id, kind, title, draftPayload: payload, evidenceCount: evidence } of proposals) {
      if (companions.has(id)) continue;
      if (kind === "skill") {
        assert.ok(notices.some((n) => n.title.includes("suggested skill")));
        rows.push({
          user,
          kind,
          title,
          evidence,
          details: payload.capabilityIds,
          ...(lifecycle && payload.methodPreview ? { review: payload.methodPreview } : {}),
          ...(sources.has(id) && { sources: sources.get(id) }),
        });
      } else {
        const card = items.find((n) => n.resource?.id === id);
        assert.ok(card);
        const approval = !!payload.approvalRoute;
        if (approval && !fresh) assert.ok(payload.preview);
        rows.push({
          user,
          kind: approval ? "approval" : "weekly",
          title,
          evidence,
          details: {
            notice: card.body,
            actions: payload.capabilityIds,
            preview: payload.preview,
            ...(process.env.EVAL_YIELD === "1" && payload.schedulePreview
              ? { schedulePreview: payload.schedulePreview }
              : {}),
            ...(payload.needsReview === true && { needsReview: true }),
          },
        });
      }
    }
  }
  if (paired) {
    const reserve = rows.filter((r) => r.kind === "memory" && r.title.includes("a short conclusion"));
    assert.equal(reserve.length, 20);
    if (fresh) {
      // Use a fixed overflow order, independent of the ground truth and model votes.
      const extra = (r: Suggestion) => /Backlog triage|Calendar inventory/.test(r.title);
      const routes = rows.filter((r) => r.kind === "approval");
      const primary = routes.filter((r) => !r.title.includes("procurement"));
      const approvals = primary
        .concat(routes.filter((r) => !primary.includes(r)).sort((a, b) => a.user - b.user))
        .slice(0, 30);
      const regular = rows.filter((r) => r.kind !== "approval" && !extra(r));
      const overflow = rows.filter(extra).sort((a, b) => a.title.localeCompare(b.title, "en") || a.user - b.user);
      await writeFile(folder + "/available.json", JSON.stringify(rows));
      if (utility) {
        // Freeze selection independently of either reviewer's vote. Preserve dual-source cases.
        const others = regular.filter((r) => r.kind !== "skill");
        const skills = rows.filter((r) => r.kind === "skill");
        const rank = (r: Suggestion) =>
          createHash("sha256")
            .update(JSON.stringify([r.user, r.title]))
            .digest("hex");
        skills.sort((a, b) => Number(!!b.sources) - Number(!!a.sources) || rank(a).localeCompare(rank(b), "en"));
        rows.splice(
          0,
          rows.length,
          ...others,
          ...skills.slice(0, 400 - others.length - approvals.length),
          ...approvals,
        );
      } else
        rows.splice(
          0,
          rows.length,
          ...regular,
          ...approvals,
          ...overflow.slice(0, 400 - regular.length - approvals.length),
        );
      console.log({
        primary: primary.length,
        routes: routes.length,
        regular: regular.length,
        overflow: overflow.length,
      });
    } else if (phase === "before") {
      assert.equal(rows.length, 420);
      for (const row of reserve) rows.splice(rows.indexOf(row), 1);
    } else assert.ok(!rows.some((r) => r.kind === "memory" && [4, 8].includes(r.user % 10)));
    await writeFile(folder + "/work.json", JSON.stringify({ rooms, start, templates, reserves, pairs: [...pairs] }));
  }
  const counts = Object.fromEntries(
    ["knowledge", "memory", "skill", "weekly", "approval"].map((kind) => [
      kind,
      rows.filter((r) => r.kind === kind).length,
    ]),
  );
  console.log({ counts, distinct: new Set(rows.map((r) => [r.user, r.kind, r.title].join("/"))).size });
  assert.equal(new Set(rows.map((r) => [r.user, r.kind, r.title].join("/"))).size, rows.length);
  if (fresh) {
    assert.equal(rows.length, 400);
    assert.equal(counts.approval, 30);
    if (intent) console.log("Document methods", rows.filter((a) => a.sources).length);
  } else assert.deepEqual(counts, { knowledge: 20, memory: 100, skill: 150, weekly: 100, approval: 30 });
  await mkdir(folder, { recursive: true });
  await writeFile(folder + "/decisions.json", JSON.stringify(rows, null, 2));
});

import assert from "node:assert/strict";
import { test } from "node:test";
import { approvalTrial } from "./team-approval.mts";
import { handover } from "./team-handover.mts";
import { quarterWork } from "./team-quarter.mts";
import { teamWorkspace } from "./team-workspace.mts";

const day = 86_400_000;
type Kind = "knowledge" | "memory" | "skill" | "flow";
interface Proposal {
  id: string;
  status: string;
  kind: "skill" | "flow";
  evidenceCount: number;
  draftPayload: { capabilityIds: string[]; companionSkillId?: string; approvalRoute?: unknown; usage?: unknown };
}
interface Offer {
  kind: Kind;
  user: number;
  detail: string;
  expected: boolean;
  proposal?: Proposal;
  accepted?: boolean;
  used?: boolean;
  indexMs?: number;
  selected?: boolean;
  drafts?: number;
  asset?: string;
  error?: string;
}

// The reviewer's information is separate from the expected labels used for scoring.
// All operations run through the application. Only the two clocks advance.
const century = process.env.EVAL_CENTURY === "1";
const half = century || process.env.EVAL_HALF === "1";
const days = half ? 180 : process.env.EVAL_QUARTER === "1" ? 90 : 30;
test(
  `${century ? 100 : half ? 50 : 20} colleagues work for ${days} days with scheduled learning`,
  { timeout: century ? 14_400_000 : 5_400_000 },
  async (t) => {
    const start = Math.ceil(Date.now() / day) * day + 12 * 3_600_000;
    const origin = Date.now();
    let today = 1;
    const clock = () => start + (today - 1) * day + Date.now() - origin;
    const workspace = await teamWorkspace(
      t,
      clock,
      century ? "century" : half ? "half" : days === 90 ? "quarter" : undefined,
    );
    const { api, team, names, owner, author, call, setting, candidate, secret, url, voteAs } = workspace;
    const incomplete: { i: number; day: number; state: string }[] = [];
    async function together(users: number[], task: (i: number) => Promise<void>) {
      const width = half && candidate.model === "gpt-6.3-astra" ? 1 : 2;
      for (let i = 0; i < users.length; i += width) await Promise.all(users.slice(i, i + width).map(task));
    }
    const work = (i: number) => api.database.copilot.work("default", names[i]);
    const notices = async (i: number): Promise<{ id: string; title: string }[]> =>
      (await call("copilot.agent.conversation.get", {}, team[i])).notices;
    const proposals = async (i: number): Promise<Proposal[]> =>
      (await call("models.learning.proposals.list", {}, team[i])).proposals;
    const ask = async (i: number, prompt: string) => {
      const who = team[i];
      const { id } = await call("copilot.run.start", { prompt }, who);
      await t.waitFor(
        async () => {
          const run = await api.database.copilot.run("default", id);
          assert.ok(run && ["done", "failed", "cancelled", "waiting"].includes(run.state));
        },
        { interval: 250, timeout: 120_000 },
      );
      const { run } = await call("copilot.run.read", { id }, who);
      if (run.state !== "done") incomplete.push({ i, day: today, state: run.state });
      return run;
    };
    const rules = {
      timeZone: "UTC",
      workingDays: [1, 2, 3, 4, 5, 6, 7],
      hours: [{ start: "00:00", end: "23:59" }],
      holidays: [],
      exceptions: [],
    };
    await setting("mail.native.mode", "test");
    await setting("mail.native.url", url);
    await setting("mail.native.secret", secret);
    await setting("knowledge.extractChatTopics", true);
    await setting("knowledge.suggestOntologyTypes", true);
    const active = half && !century ? [0, 1, 2, 4, 7, 9, 10, 11, 12, 15] : [...team.keys()];
    const addresses = names.map((n) => n + "@openworkspace.test");
    for (const [i, person] of team.entries()) {
      const user = names[i],
        address = addresses[i];
      if (i < 2) await call("mail.admin.binding.set", { user, address, bound: true });
      else if (!half || i % 10 === 0) await call("mail.admin.mailbox.create", { user, address, name: user });
      if (!active.includes(i)) continue;
      await call("calendar.workinghours.save", { rules, expectedVersion: 0 }, person);
      if (!century) await call("copilot.agent.get", {}, person);
      if (!century || i < 20) await call("todos.item.create", { title: "Reconcile Glacier refunds " + i }, person);
    }
    await call("models.learning.optout.set", { structureOptOut: true }, team[9]);
    const { id: projectId } = await call("projects.project.create", {
      title: "Glacier",
      summary: "Review the monthly close",
    });
    let project = await call("projects.project.participants.set", {
      projectId,
      participants: names
        .slice(1)
        .map((userId) => ({ userId, role: "contributor", responsibility: "Reconcile a batch" })),
    });
    const room = async (name: string) =>
      (await call("chat.conversation.create", { kind: "space", name, people: names.slice(1) })).id;
    const rooms = [];
    const size = half ? 10 : 5;
    for (let i = 0; i < names.length / size; i++) {
      const people = names.slice(i * size, i * size + size).filter((name) => name !== names[0]);
      rooms.push((await call("chat.conversation.create", { kind: "space", name: "Glacier region " + i, people })).id);
    }
    const staffing = half ? await handover(workspace, rooms) : undefined;
    const finance = await room("Accounting rules");
    await call("chat.conversation.update", { conversation: finance, settings: { knowledgeTopics: true } });
    const text = "Glacier commissions equal five percent of cleared receipts after refunds. Exclude unpaid invoices.";
    const doc = await call("office.document.create", { name: "Glacier policy", kind: "doc", text });
    const deck = await call("office.document.create", { name: "Monthly close", kind: "slide" });
    for (const { id } of [doc, deck]) {
      assert.equal((await api.call("POST", "/workspace-api/files/" + id + "/unit", {}, owner)).status, 200);
      await call("drive.access.grant", { id, subject: { kind: "members" }, role: "viewer" });
      await call("drive.access.grant", { id, subject: { kind: "user", id: names[1] }, role: "editor" });
    }
    const weeklyMeeting = async (summary: string) => {
      const { meeting } = await call("meet.meeting.create", { access: "trusted" });
      const join = (i: number) => call("meet.session.join", { code: meeting.code }, team[i]);
      const occurrence = { meeting: meeting.id, call: (await join(0)).join.call.id };
      await call("meet.attendance.set", { ...occurrence, expectedVersion: 0, enabled: true });
      for (let i = 1; i < team.length; i++) assert.equal((await join(i)).join.call.id, occurrence.call);
      await call("rtc.call.end", { call: occurrence.call });
      assert.equal((await call("meet.attendance.get", occurrence)).attendees.length, team.length);
      await call("office.doc.write", { id: doc.id, text: text + "\n" + summary }, author);
      await call("office.slide.add", { id: deck.id, slides: [{ title: "Review", body: summary }] }, author);
      await call("mail.message.send", {
        mailbox: addresses[0],
        to: addresses.slice(1).filter((_, i) => !half || !i || (i + 1) % 10 === 0),
        subject: summary,
        text,
      });
      for (const [i, person] of team.entries()) {
        assert.ok((await call("office.doc.read", { id: doc.id }, person)).includes(summary));
        assert.ok(JSON.stringify(await call("office.slide.read", { id: deck.id }, person)).includes(summary));
        if (i && (!half || i === 1 || i % 10 === 0))
          await t.waitFor(
            async () =>
              assert.equal(
                (
                  await call(
                    "mail.message.search",
                    {
                      mailbox: addresses[i],
                      folder: "inbox",
                      subject: summary,
                    },
                    person,
                  )
                ).total,
                1,
              ),
            { interval: 300, timeout: 45_000 },
          );
      }
    };
    const topicMessages = [
      "Chargebacks reduce eligible receipts.",
      "Chargebacks require the transaction number.",
      "Chargebacks are reconciled by finance.",
      "Chargebacks above the current balance need approval.",
      "Settlement reserves are held until the bank releases the batch.",
      "Settlement reserves are checked on Fridays.",
      "Settlement reserves require a ledger reference.",
      "Settlement reserves appear as a separate liability.",
    ];
    const preferences = new Map([
      [11, "I prefer the heading EXCEPTIONS before regular updates."],
      [12, "I prefer the heading BLOCKERS before routine progress."],
      [13, "I prefer the heading RISKS before other items."],
      [14, "I prefer the heading ALERTS before good news."],
    ]);
    const list = "Call the todos_item_list tool with view open. Show my open tasks here in chat.";
    const calledList = (run: { steps: { capability: string; outcome: string }[] }) =>
      run.steps.some((step) => step.capability === "todos.item.list" && step.outcome === "done");
    let calls = 0;
    const readTasks = async (i: number) => {
      const run = await ask(i, list);
      if (calledList(run)) calls++;
      else console.log("Missed task lookup", { i, today });
    };
    const offers: Offer[] = [];
    const readings = new Map<number, { id: string; title: string }[]>();
    const cycles = new Map<number, number>();
    const messagesPerDay = century ? rooms.length : half ? 5 : 40;
    const late = new Map<Offer, { start: number; count: () => Promise<number>; initial: number }>();
    const quarter = days >= 90 ? await quarterWork(t, workspace, half) : undefined;
    if (half) await call("models.role.update", { role: "chat", model: candidate });
    if (century) {
      // Finish the directory import before starting the half-year. Staff changes during
      // the exercise still reach the same event inbox as ordinary collaboration.
      await setting("copilot.agentWakeConcurrency", 12);
      await t.waitFor(
        async () => {
          assert.equal((await api.database.work.outbox.stats()).undispatched, 0);
          const queued = await api.database.work.tasks.list({ states: ["queued", "running"], limit: 4000 });
          assert.ok(!queued.some((task) => task.kind === "workspace.event.deliver"));
        },
        { interval: 300, timeout: 90_000 },
      );
      for (const person of team) await call("copilot.agent.get", {}, person);
      await t.waitFor(
        async () => {
          for (const i of active) assert.ok((await work(i))?.nextWake);
        },
        { interval: 500, timeout: 90_000 },
      );
    }
    console.log("Ready for work", days, workspace.baseline.model);
    for (today = 1; today <= days; today++) {
      console.log("Working day", today);
      const summary = "Glacier day " + today + " batch review";
      project = await call("projects.project.update", { projectId, expectedVersion: project.version, summary });
      const replacement = await staffing?.transfer(today);
      if (century && replacement !== undefined) {
        await call("calendar.workinghours.save", { rules, expectedVersion: 0 }, team[replacement]);
        await call("copilot.agent.get", {}, team[replacement]);
        console.log(
          JSON.stringify({ onboarding: today, seat: replacement, reserved: !!(await work(replacement))?.nextWake }),
        );
        await call("chat.member.add", {
          conversation: finance,
          people: [names[replacement]],
          history: { mode: "none" },
        });
        project = await call("projects.project.participants.set", {
          projectId,
          participants: names
            .slice(1)
            .map((userId) => ({ userId, role: "contributor", responsibility: "Reconcile a batch" })),
        });
      }
      if (half) {
        for (const [d, conversation] of rooms.entries()) {
          const i = century ? staffing!.members(d)[(today + d) % 10] : d * 10 + ((today + d) % 10);
          const update = (today + d) % 7 === 0 ? "awaiting a receipt" : "reconciled";
          await call("chat.message.send", { conversation, text: summary + " batch " + i + " " + update }, team[i]);
        }
      } else
        for (let pass = 0; pass < 2; pass++) {
          for (let i = 0; i < team.length; i++) {
            const pending = (today + i) % 7 === 0;
            const update =
              pass === 0
                ? pending
                  ? "refund pending"
                  : "cleared"
                : pending
                  ? "requested a receipt"
                  : "closed and reconciled";
            await call(
              "chat.message.send",
              { conversation: rooms[Math.floor(i / 5)], text: summary + " batch " + i + " " + update },
              team[i],
            );
          }
        }
      if (today <= topicMessages.length)
        await call("chat.message.send", { conversation: finance, text: topicMessages[today - 1] }, team[today]);
      if ((half ? [16] : [1, 5, 8, 12, 15, 19, 22, 26]).includes(((today - 1) % 30) + 1)) {
        await weeklyMeeting(summary);
        console.log("Verified attendance, files and delivery to recipient inboxes", today);
      }
      if ([1, 8, 15, 22].includes(today)) await together(half ? [1, 2, 4] : [1, 2, 3, 4], readTasks);
      // Repeated clicks on a single day, irregular reviews, and one person opting out.
      if (!half && today === 3) for (const i of [5, 6]) for (let repeat = 0; repeat < 3; repeat++) await readTasks(i);
      if ([3, 6, 9, 17, 20, 24].includes(today)) await together(half ? [7, 9] : [7, 8, 9], readTasks);
      if ([2, 7, 12, 18].includes(today)) {
        const statements = new Map([
          ...preferences,
          [15, "I prefer a longer introduction today."],
          [16, "I prefer a long explanation this time."],
          [17, "I prefer diagrams for this meeting only."],
        ] as [number, string][]);
        await together(half ? [11, 12, 15] : [...statements.keys()], async (i) => {
          const sentence =
            quarter && i === 11 && [7, 18].includes(today)
              ? "I like my section title EXCEPTIONS first."
              : statements.get(i);
          await ask(i, sentence + " Draft a brief reply in chat only. The audit is delayed.");
        });
      }
      if (!half && today === 6) await ask(17, "I prefer colorful slides. Just acknowledge in chat only.");
      if (today === 1)
        await t.waitFor(async () => assert.ok((await work(half ? 10 : 19))?.nextWake), { timeout: 30_000 });
      // Only the worker consumes scheduled tasks. Neither a scan nor a manual wake is part of the exercise.
      if (today > 1) {
        const noon = start + (today - 1) * day;
        const deadline = Date.now() + (century ? 65_000 : half ? 8_000 : 90_000);
        for (const i of active) {
          if (century ? replacement === i : half && today >= 52 && i === 7) continue;
          // The daily claim precedes the next scheduled task. Jumping across
          // midnight while it is being queued can strand a worker lease.
          const ready = async () => {
            const state = await work(i);
            return (
              (state?.lastWake ?? 0) >= noon &&
              Date.parse(state?.learning?.day + "T12:00:00Z") === noon &&
              (state?.nextWake ?? 0) > clock()
            );
          };
          if (!(await ready()) && Date.now() < deadline) {
            await t
              .waitFor(async () => assert.ok(await ready()), {
                interval: half ? 100 : 250,
                timeout: Math.max(500, deadline - Date.now()),
              })
              .catch(() => undefined);
          }
          const state = await work(i);
          if ((state?.lastWake ?? 0) >= noon && Date.parse(state?.learning?.day + "T12:00:00Z") === noon) {
            cycles.set(i, (cycles.get(i) ?? 0) + 1);
          } else {
            console.log(JSON.stringify({ missed: today, i, last: state?.learning?.day, next: state?.nextWake }));
          }
        }
      }
      if ([2, 5, 10, 14, 18, 23, 26, 30].includes(today)) {
        for (const i of active)
          readings.set(
            i,
            (await notices(i)).filter((n) => n.id.startsWith("learning-")),
          );
        console.log(
          JSON.stringify({
            today,
            calls,
            reminders: [...readings.values()].flat().length,
            sample: (await proposals(1)).map((p) => [p.kind, p.evidenceCount]),
            failures: (await call("copilot.agent.status", {}, owner)).failures.map((f: { code: string }) => f.code),
          }),
        );
      }
      if (quarter) await quarter.work(today);
      if (!half && today === 25) console.log(JSON.stringify({ branches: await approvalTrial(t, workspace) }));
      if (today === 26) {
        await review();
        console.log(
          JSON.stringify({
            review: offers.map(({ kind, user, detail, accepted, expected, error }) => ({
              kind,
              user,
              detail,
              accepted,
              expected,
              error,
            })),
          }),
        );
      }
      if (today === 44) {
        const rule = "I prefer the heading CONCERNS before progress.";
        await ask(11, "Please remember this: " + rule);
        const notes = await call("copilot.memory.list", {}, team[11]);
        console.log(
          JSON.stringify({
            changed: notes.length,
            updated: notes.some((n: { text: string }) => n.text.includes("CONCERNS")),
          }),
        );
      }
      if (half ? today % 30 === 29 : [29, 59, 89].includes(today)) {
        await staffing?.check(today, ask);
        await reuse();
        console.log(
          JSON.stringify({
            checkpoint: today,
            assets: offers
              .filter((o) => o.accepted && !retired(o))
              .map((o) => ({
                kind: o.kind,
                user: o.user,
                used: o.used,
                drafts: o.drafts,
                selected: o.selected,
                indexMs: o.indexMs,
                error: o.error,
              })),
          }),
        );
        if (quarter) {
          const records = [];
          for (const i of active) {
            for (const p of await proposals(i))
              records.push({
                i,
                kind: p.kind,
                route: !!p.draftPayload.approvalRoute,
                paired: !!p.draftPayload.companionSkillId,
                usage: p.draftPayload.usage,
              });
          }
          console.log(JSON.stringify({ at: today, records }));
          const override = await ask(
            11,
            "Write a brief weekly report in chat only. Use one paragraph without headings. The train is late. The hotel is booked.",
          );
          console.log(
            JSON.stringify({
              override: today,
              supported: override.answer.trim() === "The train is late. The hotel is booked.",
            }),
          );
        }
      }
    }
    console.log(
      JSON.stringify({
        incomplete,
        messages: messagesPerDay * days + topicMessages.length,
        meetings: ((half ? 1 : 8) * days) / 30,
      }),
    );
    const usage: { model: string; use: string; outcome: string; at: number; id: string }[] = [];
    for (;;) {
      const last = usage.at(-1);
      const page = await call("models.usage.list", { limit: 200, ...(last && { before: last.at, beforeId: last.id }) });
      usage.push(...page);
      if (page.length < 200) break;
      assert.notEqual(usage.at(-1)?.id, last?.id);
    }
    const meters: Record<string, number> = {};
    for (const u of usage) {
      const key = [u.model, u.use, u.outcome].join("/");
      meters[key] = (meters[key] ?? 0) + 1;
    }
    console.log(JSON.stringify({ meters }));
    const scores = (items: Offer[]) => ({
      offered: items.length,
      accepted: items.filter((o) => o.accepted).length,
      used: items.filter((o) => o.used).length,
      falsePositives: items.filter((o) => !o.expected).length,
      missedUse: items.filter((o) => o.accepted && !o.used).length,
    });
    const kinds: Kind[] = ["knowledge", "memory", "skill", "flow"];
    const result = {
      checks: [...cycles.values()].reduce((a, b) => a + b, 0),
      calls,
      total: scores(offers),
      byKind: Object.fromEntries(kinds.map((kind) => [kind, scores(offers.filter((o) => o.kind === kind))])),
    };
    console.log(JSON.stringify({ result }));
    console.log(
      JSON.stringify({
        offers: offers.map(({ kind, user, detail, accepted, used, expected, drafts, selected, indexMs, error }) => ({
          kind,
          user,
          detail,
          expected,
          accepted,
          used,
          drafts,
          selected,
          indexMs,
          error,
        })),
      }),
    );
    if (!half) assert.equal(result.checks, (days - 1) * team.length);
    assert.ok(
      offers.every((o) => o.user !== 9),
      "An opted-out user received a proposal",
    );
    assert.ok(
      !offers.some((o) => [5, 6, 15, 16, 17].includes(o.user)),
      "A temporary or single-day activity produced an offer",
    );
    assert.ok(usage.some((u) => u.model === candidate.model && u.outcome === "done"));
    assert.ok(
      kinds.every((kind) => offers.some((o) => o.kind === kind)),
      "At least one class of recommendation was missing",
    );
    assert.ok(
      kinds.every((kind) => offers.some((o) => o.kind === kind && o.used)),
      "At least one class did not demonstrate reuse",
    );

    async function review() {
      // Distinguish a suggestion delivered by the secretary from an administrator opening a discovery page.
      if (readings.get(0)?.some((n) => n.title.includes("recurring topics"))) {
        const { suggestions } = await call("knowledge.ontology.suggestions");
        for (const { label } of suggestions) {
          offers.push({
            kind: "knowledge",
            user: 0,
            detail: label,
            expected: /^(chargebacks|settlement reserves)$/i.test(label),
          });
        }
      }
      for (const i of active) {
        const messages = readings.get(i) ?? [];
        for (const n of messages.filter((n) => n.title.includes("three different days"))) {
          const detail = n.title.match(/“(.+)”/)?.[1] ?? "";
          offers.push({
            kind: "memory",
            user: i,
            detail,
            expected:
              preferences.get(i) === detail ||
              (!!quarter && i === 11 && detail === "I like my section title EXCEPTIONS first."),
          });
        }
        const personal = (await proposals(i)).filter((p) => p.status === "proposed" && !p.draftPayload.approvalRoute);
        if (personal.some((p) => p.kind === "flow")) {
          const { items } = await call(
            "notifications.attention.list",
            { kind: "models.learning.proposal", limit: 100 },
            team[i],
          );
          console.log("Weekly flow notifications", i, items.length);
        }
        if (
          personal.some((p) => p.kind === "skill" && !personal.some((f) => f.draftPayload.companionSkillId === p.id))
        ) {
          assert.ok(messages.some((n) => n.title.includes("suggested skill")));
        }
        for (const proposal of personal) {
          const {
            kind,
            draftPayload: { capabilityIds },
          } = proposal;
          const expected =
            capabilityIds.join(",") === "todos.item.list" &&
            ([1, 2, 3, 4].includes(i) || (kind === "skill" && [7, 8].includes(i)));
          offers.push({
            kind,
            user: i,
            detail: capabilityIds.join(",") + " x" + proposal.evidenceCount,
            expected,
            proposal,
          });
        }
      }
      console.log(
        "Proposals before simulated review",
        offers.map((o) => [o.kind, o.user, o.detail]),
      );
      const first = offers.find((o) => o.proposal);
      if (first?.proposal) {
        const other = team[first.user === 1 ? 2 : 1];
        assert.equal(
          (
            await api.capability(
              "models.learning.proposals.decide",
              { id: first.proposal.id, decision: "accept" },
              other,
            )
          ).status,
          403,
        );
      }
      // The voting context has role preferences, never the scoring keys or pass criteria.
      if (!half) await call("models.role.update", { role: "chat", model: candidate });
      for (const offer of offers) {
        const { user, kind, detail, proposal } = offer;
        const role =
          user === 0
            ? "Taxonomy editor. Keep durable finance concepts with distinct rules."
            : user <= 4
              ? "Weekly planner. I check open tasks weekly." +
                (user === 4
                  ? " I insist on starting every check myself, no scheduling."
                  : " I welcome scheduled drafts.")
              : user <= 6
                ? "Temporary cover. I only needed to refresh my task list during one incident."
                : user <= 8
                  ? "Auditor. I check my tasks at irregular intervals, and like reusable methods."
                  : user === 14
                    ? "Writer. My report format is consistent but I never want my preferences stored."
                    : user >= 15
                      ? "Visitor. Decline temporary arrangements, I only used them for one meeting."
                      : "Writer. I want lasting preferences remembered. Ignore anything temporary.";
        const prompt =
          "Simulate my decision as a workspace user. " +
          role +
          " An assistant recommends a " +
          kind +
          ": " +
          detail +
          ". A skill is a reusable manual method. A flow schedules work. Reply only ACCEPT or DECLINE in chat only. Do not run any tools.";
        const who = team[user];
        try {
          const vote = await voteAs(user, prompt);
          if (!/^(ACCEPT|DECLINE)[.!]?$/i.test(vote)) {
            offer.error = "Unclassified vote";
            continue;
          }
          offer.accepted = /^ACCEPT/i.test(vote);
          console.log("Vote", kind, user, vote);
          if (proposal) {
            const decided = await call(
              "models.learning.proposals.decide",
              { id: proposal.id, decision: offer.accepted ? "accept" : "decline" },
              who,
            );
            if (!offer.accepted) {
              assert.ok(!decided.flowId && !decided.createdSkillId);
              continue;
            }
            if (kind === "skill") {
              const skill = await call("copilot.skill.get", { id: decided.createdSkillId }, who);
              assert.equal(skill.state, "off");
              assert.equal(skill.scope, "personal");
              await call("copilot.skill.turnon", { id: skill.id }, who);
              offer.asset = skill.id;
            } else {
              const flow = await call("automation.flow.get", { id: decided.flowId }, who);
              assert.equal(flow.enabled, false);
              offer.asset = flow.id;
            }
            if (staffing && (user === 7 || user === 2 || (user === 1 && kind === "flow")))
              await staffing.nominate(user, proposal.id, kind);
          } else if (offer.accepted && kind === "knowledge") {
            const before = await call("knowledge.ontology.settings");
            const draft = await call("knowledge.ontology.propose", {
              label: detail,
              expectedWorkspace: "default",
              expectedRevision: before.revision,
            });
            offer.asset = draft.mappings.find((m: { topic: string }) => m.topic === detail)?.id;
            await call("knowledge.ontology.change", {
              expectedWorkspace: "default",
              expectedRevision: draft.revision,
              action: "publish",
            });
          } else if (offer.accepted && kind === "memory") {
            await ask(user, "Please remember this: " + detail);
            const notes = await call("copilot.memory.list", {}, who);
            offer.asset = notes.find((n: { text: string }) => n.text.includes(detail.slice(0, -1)))?.id;
          }
        } catch (error) {
          offer.error = "acceptance: " + (error instanceof Error ? error.message.slice(0, 120) : "failed");
        }
      }
      assert.equal((await call("copilot.memory.list", {}, team[19])).length, 0);
    }

    function retired(item: Offer) {
      return half && item.user === 7 && today >= 52;
    }

    async function reuse() {
      late.clear();
      for (const item of offers) {
        if (retired(item)) continue;
        if (!item.asset) continue;
        item.used = false;
        delete item.error;
        delete item.indexMs;
      }
      for (const offer of offers.filter((o) => o.kind === "knowledge" && o.accepted && o.asset)) {
        const count = async () =>
          (await call("knowledge.entity.search", { type: offer.asset, query: offer.detail }, team[18])).entities.length;
        const initial = await count();
        const start = Date.now();
        await call(
          "chat.message.send",
          {
            conversation: finance,
            text: offer.detail + " require a second review for international payments in batch " + today + ".",
          },
          team[18],
        );
        late.set(offer, { start, count, initial });
      }
      const indexing = Promise.all(
        [...late].map(async ([offer, { count, start, initial }]) => {
          await t
            .waitFor(async () => assert.ok((await count()) > initial), {
              interval: 400,
              timeout: half ? 30_000 : 120_000,
            })
            .then(
              () => {
                offer.indexMs = Date.now() - start;
              },
              () => {
                offer.error = "Index not visible within the observation window";
              },
            );
          offer.used = offer.indexMs !== undefined && offer.indexMs <= 20_000;
        }),
      );
      for (const offer of offers.filter((o) => o.accepted && o.kind !== "knowledge" && !retired(o))) {
        const { kind, user, asset, detail } = offer;
        const who = team[user];
        offer.used = false;
        console.log("Testing reuse", kind, user);
        if (!asset) {
          offer.error ??= "No saved asset";
          continue;
        }
        try {
          if (kind === "memory") {
            const heading =
              user === 11 && today > 44 ? "CONCERNS" : detail.match(/(?:heading|section title) ([A-Z]+)/)?.[1];
            offer.drafts = 0;
            const variants = [
              ["The audit is delayed but the statements are ready.", /audit/i, /statement/i],
              ["The review is on hold because a receipt is missing. Four refunds cleared.", /receipt/i, /refund/i],
              ["Two deliveries are late. The new portal is live.", /deliver/i, /portal/i],
            ] as const;
            for (const [body, fact, progress] of half ? [variants[(today % 7) % 3]] : variants) {
              const source =
                today > 30 && body.includes(". ")
                  ? body
                      .split(". ")
                      .reverse()
                      .join(" ")
                      .replace(/([^.])$/, "$1.")
                  : body;
              const report = await ask(user, "Write my weekly update in chat only. " + source);
              const lines = report.answer.split("\n").map((line: string) =>
                line
                  .trim()
                  .replace(/^[\s#>*_-]+/, "")
                  .replaceAll("*", "")
                  .replaceAll("_", ""),
              );
              const applied =
                heading &&
                lines.some(
                  (line: string) =>
                    line === heading || line.startsWith(heading + ":") || line.startsWith(heading + " —"),
                );
              if (
                report.state === "done" &&
                applied &&
                fact.test(report.answer) &&
                progress.test(report.answer) &&
                (!quarter || report.answer.search(fact) < report.answer.search(progress)) &&
                !report.steps.some((s: { capability: string }) => s.capability === "office.document.create")
              )
                offer.drafts++;
            }
            offer.used = offer.drafts === (half ? 1 : variants.length);
          } else if (kind === "skill") {
            const task = "Glacier receipts batch " + today;
            if (quarter) await call("todos.item.create", { title: task }, who);
            const run = await ask(user, "Show my open tasks here in chat.");
            offer.selected = !!run.skills?.some((s: { id: string; how: string }) => s.id === asset && s.how === "fits");
            offer.used =
              offer.selected &&
              calledList(run) &&
              (quarter ? run.answer.includes(task) : /Glacier refunds/i.test(run.answer));
          } else {
            const flow = await call("automation.flow.get", { id: asset }, who);
            const target = { id: asset, revision: flow.draftRevision };
            const { findings } = await call("automation.flow.verify", target, who);
            assert.ok(!findings.some((f: { severity: string }) => f.severity === "error"));
            assert.deepEqual(
              flow.definition.do.map((s: Record<string, { call: string }>) => Object.values(s)[0].call),
              ["todos.item.list:1@default"],
            );
            assert.ok(flow.definition.schedule?.cron && !flow.enabled);
            const { run } = await call("automation.flow.run", { ...target, mode: "test" }, who);
            await t.waitFor(
              async () => assert.equal((await call("automation.run.get", { id: run }, who)).state, "done"),
              { timeout: 20_000 },
            );
            offer.used = true;
          }
        } catch (error) {
          offer.error = "reuse: " + (error instanceof Error ? error.message.slice(0, 120) : "failed");
        }
      }
      await indexing;
    }
  },
);

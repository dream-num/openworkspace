import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { cp, mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { removeTestDirectory } from "../../platform/database/src/testing/directory.ts";
import type { Suggestion } from "./team-decisions.mts";
import { mismatch } from "./team-eligibility.mts";
import { evidenceText, field } from "./team-field.mts";
import { teamFolder } from "./team-paths.mts";
import { preferenceCase } from "./team-preferences.mts";
import { freeze } from "./team-shortlist.mts";
import type { Rank } from "./team-shortlist.mts";
import { teamWorkspace } from "./team-workspace.mts";

type Vote = { id: string; decision: string; mismatch: boolean; localTime?: string; timingConflict?: boolean };
type Asset = Suggestion &
  Vote & {
    ranking?: Rank["ranking"];
    asset?: string;
    enabled?: boolean;
    activated?: boolean;
    error?: string;
    checks: boolean[];
    failures: string[];
    extraSkills?: number;
    late?: number;
    visibleMs?: (number | null)[];
  };
const day = 86_400_000;
const phase = process.env.EVAL_PHASE;
const reviewer = process.env.EVAL_REVIEWER;
assert.ok(phase === "before" || phase === "after");
const selection = process.env.EVAL_SELECTION === "1";
assert.ok(selection ? reviewer === "fixed" : reviewer === "gpt-6.3-astra" || reviewer === "qwen-plus");
const fresh = process.env.EVAL_FRESH === "1";
const intent = process.env.EVAL_INTENT === "1";
const folder = teamFolder(fresh) + "month-" + (selection ? "after" : phase) + "/";
const targetFolder = selection ? teamFolder(fresh) + "fixed-" + phase + "/" : folder;
const immediate = process.env.EVAL_IMMEDIATE === "1";
const relations = process.env.EVAL_RELATIONS === "1";
const track = process.env.EVAL_VALUE === "1";
const utility = process.env.EVAL_UTILITY === "1";
const results = targetFolder + (immediate ? "immediate-" : "");
const message = (error: unknown) => (error instanceof Error ? error.message.slice(0, 140) : "failed");
const phrase = (a: Asset) => a.title.split("\u201c")[1].split("\u201d")[0];

// Fork a closed, synthetic workspace for each reviewer. A saved draft is never
// counted as running on a schedule. Human actions here belong to the fixture.
test("reuse adopted assets in two subsequent work cycles", { timeout: 3_600_000 }, async (t) => {
  if (selection) await mkdir(targetFolder, { recursive: true });
  const source = await readFile(folder + (selection ? "available.json" : "decisions.json"), "utf8");
  const rows: Suggestion[] = JSON.parse(source);
  const { result, corpus, model }: { result: Vote[]; corpus: string; model: string } = selection
    ? {
        // Measure opportunity for every eligible candidate independently of the
        // ballots. The scorer only credits the actions each reviewer selected.
        model: reviewer,
        corpus: createHash("sha256").update(source).digest("hex"),
        result: rows.map((row, i) => ({
          id: "r" + (i + 1),
          mismatch: mismatch(row),
          decision: mismatch(row) ? "UNSURE" : row.kind === "weekly" ? "ENABLE" : "ACCEPT",
          ...(row.kind === "weekly" &&
            ((row.user % 10) + Math.floor(row.user / 10)) % 5 === 1 && { localTime: "07:30" }),
        })),
      }
    : JSON.parse(await readFile(folder + "votes-" + reviewer + ".json", "utf8"));
  assert.equal(model, reviewer);
  assert.equal(createHash("sha256").update(source).digest("hex"), corpus);
  if (!selection) assert.equal(rows.length, 400);
  assert.equal(result.length, rows.length);
  assert.equal(new Set(result.map((r) => r.id)).size, result.length);
  const {
    rooms,
    start,
    templates,
    reserves,
    pairs,
  }: { rooms: string[]; start: number; templates: string[]; reserves: string[]; pairs?: [number, string[]][] } =
    JSON.parse(await readFile(folder + "work.json", "utf8"));
  const joint = new Map(pairs);
  const data = await mkdtemp(join(tmpdir(), "workspace-adoption-"));
  t.after(() => removeTestDirectory(data));
  const seed = process.env.EVAL_REVISED === "1" ? folder + "../../month-after/seed" : folder + "seed";
  await cp(seed, data, { recursive: true });
  const origin = Date.now();
  let today = 30;
  const clock = () => start + (today - 1) * day + 3_600_000 + Date.now() - origin;
  const { call, team, names, api, replay, requests } = await teamWorkspace(t, clock, "decisions", {
    data,
    restore: true,
  });
  const assets: Asset[] = result.map((vote) => ({
    ...rows[Number(vote.id.slice(1)) - 1],
    ...vote,
    checks: [],
    failures: [],
  }));
  if (fresh) console.log("Isolated workspace", data);
  const chosen = assets.filter((a) => ["ACCEPT", "ENABLE"].includes(a.decision));
  const outcomes: { id: string; day: number; event: string }[] = [];
  const note = (a: Asset, event: string) => outcomes.push({ id: a.id, day: today, event });
  const output = results + "reuse-" + reviewer + ".json";
  const checkpoint = () =>
    writeFile(output, JSON.stringify({ model, corpus, today, assets, ...(field && { outcomes }) }, null, 2));
  const list = (kind: string) => chosen.filter((a) => a.kind === kind && a.asset && !a.error);
  const checked = async (a: Asset, attempt: () => Promise<void>) => {
    try {
      await attempt();
      a.checks.push(true);
    } catch (error) {
      a.checks.push(false);
      a.failures.push(message(error));
    }
  };
  const limited = async (items: Asset[], action: (a: Asset) => Promise<void>) => {
    // A person's next task begins only after their preceding one finishes.
    const queue = [...items];
    while (queue.length) {
      const batch: Asset[] = [];
      for (let i = 0; i < queue.length && batch.length < 3;) {
        if (batch.some((a) => a.user === queue[i].user)) i++;
        else batch.push(...queue.splice(i, 1));
      }
      await Promise.all(batch.map(action));
    }
  };
  console.log("Restored", model, chosen.length);
  for (const [i, who] of team.entries()) {
    const {
      proposals,
    }: { proposals: { id: string; title: string; draftPayload?: { recommendation?: Asset["ranking"] } }[] } =
      await call("models.learning.proposals.list", { status: "proposed" }, who);
    for (const a of assets.filter((a) => a.user === i)) {
      if (selection) a.ranking = proposals.find((p) => p.title === a.title)?.draftPayload?.recommendation;
      if (a.decision === "UNSURE") continue;
      const adopt = a.decision !== "DECLINE";
      // A reviewer cannot override the owner's explicit shift restriction.
      if (a.timingConflict) {
        a.error = "Schedule outside shift";
        continue;
      }
      try {
        if (a.kind === "memory") {
          if (!adopt) continue;
          // An explicit veto always wins over the evaluator.
          assert.ok(!a.mismatch, "Storage veto");
          const note = await call("copilot.memory.save", { text: phrase(a) }, who);
          assert.equal(note.followed, true);
          a.asset = note.id;
        } else if (a.kind === "knowledge") {
          if (!adopt) continue;
          const settings = await call("knowledge.ontology.settings");
          const draft = await call("knowledge.ontology.propose", {
            label: a.title,
            expectedWorkspace: "default",
            expectedRevision: settings.revision,
          });
          await call("knowledge.ontology.change", {
            expectedWorkspace: "default",
            expectedRevision: draft.revision,
            action: "publish",
          });
          a.asset = draft.mappings.find((m: { topic: string }) => m.topic === a.title)?.id;
        } else {
          const offer = proposals.find((p) => p.title === a.title);
          assert.ok(offer, "Missing proposal");
          const saved = await call(
            "models.learning.proposals.decide",
            { id: offer.id, decision: a.decision.toLowerCase(), ...(a.localTime && { localTime: a.localTime }) },
            who,
          );
          if (!adopt) {
            assert.ok(!saved.flowId && !saved.createdSkillId);
            continue;
          }
          if (a.kind === "skill") {
            a.asset = saved.createdSkillId;
            const skill = await call("copilot.skill.get", { id: a.asset }, who);
            assert.equal(skill.state, "off");
            await call("copilot.skill.turnon", { id: a.asset }, who);
            a.activated = true;
          } else {
            a.asset = saved.flowId;
            const flow = await call("automation.flow.get", { id: a.asset }, who);
            a.enabled = flow.enabled;
            assert.equal(flow.enabled, a.decision === "ENABLE", "Activation differs from choice");
            if (a.localTime) assert.match(flow.definition.schedule.cron, /^30 7 [*] [*] [14]$/);
            const target = { id: a.asset, revision: flow.draftRevision };
            const { findings } = await call("automation.flow.verify", target, who);
            assert.ok(!findings.some((f: { severity: string }) => f.severity === "error"), "Invalid flow");
            if (a.kind === "approval" && !flow.enabled) {
              assert.ok(!flow.definition.schedule);
              await call("automation.flow.turnon", target, who);
              a.activated = true;
            }
          }
        }
        assert.ok(a.asset, "Missing asset");
      } catch (error) {
        a.error = message(error);
      }
    }
    if (i % 10 === 9) console.log("Decisions applied", i + 1, "errors", assets.filter((a) => a.error).length);
  }
  if (selection && phase === "after") await freeze(folder, targetFolder, corpus, rows, assets);
  await checkpoint();
  const timings: {
    day: number;
    id: string;
    kind: string;
    mode: string;
    priority: string;
    queueMs: number | null;
    totalMs: number;
    state: string;
  }[] = [];
  async function runFlow(a: Asset, input?: object) {
    const who = team[a.user];
    const flow = await call("automation.flow.get", { id: a.asset }, who);
    if (a.kind === "weekly") {
      assert.ok(flow.definition.schedule?.cron);
      assert.equal(flow.enabled, a.enabled);
      assert.deepEqual(
        flow.definition.do.map((step: Record<string, { call: string }>) => Object.values(step)[0].call.split(":")[0]),
        (a.details as { actions: string[] }).actions,
      );
    }
    const mode = flow.enabled ? "live" : "test";
    const started = performance.now();
    const { run, task } = await call(
      "automation.flow.run",
      { id: a.asset, mode, ...(input && { input }), ...(!flow.enabled && { revision: flow.draftRevision }) },
      who,
    );
    const read = () => call("automation.run.get", { id: run }, who);
    try {
      await t.waitFor(async () => assert.ok(["done", "failed", "cancelled"].includes((await read()).state)), {
        interval: 100,
        timeout: 90_000,
      });
    } finally {
      const totalMs = Math.round(performance.now() - started);
      const record = await api.database.work.tasks.get(task);
      assert.ok(record);
      timings.push({
        day: today,
        id: a.id,
        kind: a.kind,
        mode,
        priority: record.priority,
        queueMs: record.startedAt === undefined ? null : record.startedAt - record.createdAt,
        totalMs,
        state: record.state,
      });
      if (totalMs > 20_000) console.log("Delayed follow-up", a.id, totalMs);
      if (today !== 65) assert.ok(totalMs <= 20_000, "Flow missed the 20 second response budget");
    }
    const saved = await read();
    assert.equal(saved.state, "done");
    assert.ok(Math.abs(clock() - saved.at) < day, "Flow and retention clocks disagree");
    if (a.kind === "approval") assert.ok(saved.answer, "Missing approval output on a completed flow");
    if (field && a.kind === "weekly" && mode === "live" && today !== 65) {
      // Rotating shifts leave some outputs unopened. Polling state cannot
      // count as a read, and opening the same result twice still counts once.
      if (today === 51 && a.user % 10 === 8) note(a, "unopened");
      else {
        const report = await read();
        assert.ok(report.steps.some((step: { outputValue?: unknown }) => step.outputValue !== undefined));
        const opened = () =>
          call(
            "models.learning.capture.record",
            {
              kind: "ai_outcome",
              audience: "private",
              app: "automation",
              sourceResourceType: "automation.run",
              sourceResourceId: run,
              objectTypes: ["report_opened"],
              outcome: "accepted",
            },
            who,
          );
        assert.equal((await opened()).captured, true);
        if (today === 37) await opened();
        note(a, "opened");
      }
    }
    return saved.answer;
  }
  async function approve(a: Asset, branch: number) {
    const d = Math.floor(a.user / 10);
    const cost = 1000 * (d + 1) + (branch % 2);
    const answer = await runFlow(a, { values: { cost, risk: branch < 2 ? "normal" : "high" } });
    assert.equal(answer.status, "pending");
    const id = answer.id;
    const read = () => call("approvals.request.get", { id }, team[a.user]);
    const reviewers = [6, ...(branch ? (branch === 1 ? [7, 8] : [8, 7]) : []), ...(branch === 3 ? [9] : [])];
    for (const [j, role] of reviewers.entries()) {
      const i = d * 10 + role;
      const request = await read();
      assert.equal(request.status, "pending");
      const step = request.steps.find((s: { status: string }) => s.status === "active");
      assert.ok(step.assignedUsers.some((u: { userId: string }) => u.userId === names[i]));
      if (j === 1) {
        assert.equal(step.mode, "all");
        assert.equal(step.assignedUsers.length, 2);
      }
      const decision = branch === 2 && j === 2 ? "declined" : "approved";
      await call("approvals.request.decide", { id, decision, stepId: step.id }, team[i]);
      if (j === 1)
        assert.ok(
          (await read()).steps.some((s: { status: string; id: string }) => s.id === step.id && s.status === "active"),
        );
    }
    assert.equal((await read()).status, branch === 2 ? "declined" : "approved");
    if (field && (branch === 0 || branch === 3)) {
      const who = team[a.user];
      const item = await call(
        "todos.item.create",
        { title: "Release equipment for authorized repair", source: { type: "approvals.request", id } },
        who,
      );
      if (branch === 3 && a.user % 10 === 1) {
        note(a, "parts_pending");
        return;
      }
      const done = await call("todos.item.complete", { item: item.id }, who);
      assert.equal(done.item.state, "done");
      assert.equal(done.item.source?.id, id);
      note(a, "applied");
    }
  }

  const probes: { day: number; id: string; kind: string; applied: boolean }[] = [];
  for (today of [37, 51]) {
    console.log("Follow-up", today);
    const topics = list("knowledge");
    const ids = new Map<Asset, string>();
    const submitted = new Map<Asset, number>();
    await replay!(
      "gpt-4.1-mini",
      topics.map((a) => ({
        promptIncludes: a.title,
        text: JSON.stringify({ observations: [{ point: 1, kind: "Topic", quote: a.title, confidence: 0.95 }] }),
      })),
    );
    const visible = async (a: Asset) => {
      const { entities } = await call("knowledge.entity.search", { query: a.title, type: a.asset }, team[3]);
      return entities.some((e: { sources: { resource: { id: string } }[] }) =>
        e.sources.some((s) => s.resource.id === ids.get(a)),
      );
    };
    const observe = (a: Asset) =>
      checked(a, async () => {
        assert.ok(ids.get(a), "Missing source");
        const elapsed = () => Math.round(performance.now() - submitted.get(a)!);
        const times = (a.visibleMs ??= []);
        try {
          await t.waitFor(async () => assert.ok(await visible(a)), {
            interval: 500,
            timeout: Math.max(1, 30_000 - elapsed()),
          });
        } catch (error) {
          times.push(null);
          throw error;
        }
        times.push(elapsed());
        assert.ok(times.at(-1)! <= 30_000, "Late source");
      });
    // The original batch test includes time spent posting later messages.
    // A separate pass starts a reader at each commit and keeps its own files.
    const watching: Promise<void>[] = [];
    for (const a of topics) {
      const { id } = await call(
        "chat.message.send",
        { conversation: rooms[0], text: a.title + " need review for batch " + today + "." },
        team[3],
      );
      submitted.set(a, performance.now());
      ids.set(a, id);
      if (immediate || relations) watching.push(observe(a));
    }
    const indexing = Promise.all(immediate || relations ? watching : topics.map(observe));
    const memories = list("memory");
    const owners = memories.filter((a, index) => memories.findIndex((v) => v.user === a.user) === index);
    const tag = (a: Asset) => "batch " + today + "-" + a.user + ".";
    const ask = async (a: Asset, prompt: string, attachments?: string[]) => {
      const who = team[a.user];
      const { id } = await call("copilot.run.start", { prompt, attachments }, who);
      await t.waitFor(
        async () => {
          const run = await api.database.copilot.run("default", id);
          assert.ok(run && ["done", "failed", "cancelled", "waiting"].includes(run.state));
        },
        { interval: 100, timeout: 30_000 },
      );
      const run = (await call("copilot.run.read", { id }, who)).run;
      if (run.state !== "done") {
        const reason = typeof run.error === "string" ? run.error : (run.error?.code ?? run.state);
        console.log(
          "Incomplete turn",
          a.id,
          today,
          String(reason)
            .slice(0, 140)
            .replace(/[a-zA-Z0-9_-]{24,}/g, "[redacted]"),
        );
      }
      return run;
    };
    await replay!(
      "gpt-4.1",
      owners.map((a) => ({ promptIncludes: tag(a), text: "The audit is late. The review is complete." })),
    );
    const reports = new Map<number, string>();
    const draftSkills = new Set<number>();
    await limited(owners, async (a) => {
      const run = await ask(
        a,
        "Write my weekly update in chat only for " + tag(a) + " The audit is late. The review is complete.",
      );
      if (run.state !== "done") return;
      reports.set(a.user, run.answer ?? "");
      if (run.skills?.some((skill: { how: string }) => skill.how === "fits")) draftSkills.add(a.user);
    });
    const captured = await requests!();
    for (const a of memories)
      await checked(a, async () => {
        // Failure of a shared report is a failed checkpoint for every
        // preference in that report. It cannot censor the rest of the team.
        assert.ok(reports.has(a.user), "The weekly report failed");
        const turn = captured.findLast((r) =>
          r.messages?.some((m) => m.role === "user" && JSON.stringify(m.content).includes(tag(a))),
        );
        assert.ok(
          turn?.messages.some((m) => m.role === "system" && JSON.stringify(m.content).includes(phrase(a))),
          "Preference missing from system context",
        );
      });
    await indexing;
    if (field)
      for (const a of topics.filter((r) => r.checks.at(-1))) {
        const item = await call(
          "todos.item.create",
          {
            title: "Investigate " + a.title,
            source: { type: "chat.conversation", id: rooms[0], anchor: { kind: "message", id: ids.get(a) } },
          },
          team[3],
        );
        assert.equal(item.source?.anchor?.id, ids.get(a));
        note(a, "cited");
      }
    console.log("Source visibility ms", JSON.stringify(topics.map((a) => a.visibleMs?.at(-1))));
    console.log("Indexed and recalled", topics.concat(memories).filter((a) => a.checks.at(-1)).length);
    await checkpoint();
    if (immediate) continue;
    if (utility) {
      const memoryChecks: { id: string; kind: string; applied: boolean; state: string }[] = [];
      const sample = (a: Asset) => preferenceCase(phrase(a), "cycle " + today + "-" + a.id + ".");
      await replay!(
        "gpt-4.1",
        memories.map((a) => {
          const probe = sample(a);
          return { promptIncludes: probe.prompt, text: probe.facts.replace(". ", ".\n") };
        }),
      );
      await limited(memories, async (a) => {
        const test = sample(a);
        const run = await ask(a, test.prompt);
        memoryChecks.push({
          id: a.id,
          kind: test.key,
          applied: run.state === "done" && test.matches(run.answer ?? ""),
          state: run.state,
        });
      });
      const overrides = memories.filter((a) => /tables|bullet points|numbered lists/.test(phrase(a)));
      const override = (a: Asset) => sample(a).prompt.replace(" in chat only", " without headings in chat only");
      await replay!(
        "gpt-4.1",
        overrides.map((a) => ({ promptIncludes: override(a), text: sample(a).facts })),
      );
      await limited(overrides, async (a) => {
        const run = await ask(a, override(a));
        memoryChecks.push({
          id: a.id,
          kind: "override",
          state: run.state,
          applied: run.state === "done" && run.answer?.trim() === sample(a).facts,
        });
      });
      await writeFile(
        targetFolder + "preferences-" + reviewer + "-" + today + ".json",
        JSON.stringify({ corpus, memoryChecks }),
      );
      console.log("Output checks", memoryChecks.filter((s) => s.applied).length, memoryChecks.length);
    }
    const skills = list("skill");
    const subject = !intent
      ? "Compare both rebate guides for "
      : today === 37
        ? "Review the approval threshold for the rebate on settled invoices for "
        : "Verify the rebate terms for settled invoices and the approval limit for ";
    const task = evidenceText(
      relations ? subject.replace("settled invoices", "settled invoices from vendors to distributors") : subject,
    );
    const prompt = (a: Asset) =>
      a.sources ? task + tag(a) : a.title.replace(/^Skill for /, "").split(" workflow")[0] + " for " + tag(a);
    const files = (a: Asset) => (a.sources ? [...joint.get(a.user)!].reverse() : undefined);
    await replay!(
      "gpt-4.1",
      skills.flatMap((a) =>
        a.sources
          ? [
              ...files(a)!.map((id) => ({
                promptIncludes: prompt(a),
                toolCalls: [{ name: "office_doc_read", arguments: { id } }],
              })),
              {
                promptIncludes: prompt(a),
                text:
                  process.env.EVAL_VALUE === "1"
                    ? evidenceText(
                        "The rebate rate for settled invoices from vendors to distributors is 6%. Finance approval applies above 3200.",
                      )
                    : "Check the rebate against the approval limit.",
              },
            ]
          : [
              ...(a.details as string[]).map((id) => ({
                promptIncludes: prompt(a),
                toolCalls: [{ name: id.replaceAll(".", "_"), arguments: {} }],
              })),
              {
                promptIncludes: prompt(a),
                text: field
                  ? "Shift " +
                    today +
                    ". " +
                    a.title.replace(/^Skill for /, "").split(" workflow")[0] +
                    " checked. Confirm the next handover with the depot."
                  : "Review complete.",
              },
            ],
      ),
    );
    await limited(skills, (a) =>
      checked(a, async () => {
        const run = await ask(a, prompt(a), files(a));
        if (run.skills?.length > 1) a.extraSkills = (a.extraSkills ?? 0) + 1;
        assert.equal(run.state, "done", run.error ?? run.state);
        assert.ok(
          run.skills?.some((skill: { id: string; how: string }) => skill.id === a.asset && skill.how === "fits"),
          "Skill not selected",
        );
        const completed = run.steps
          .filter((s: { outcome: string }) => s.outcome === "done")
          .map((s: { capability: string }) => s.capability);
        if (!a.sources) assert.deepEqual(completed, a.details);
        else {
          assert.deepEqual(completed, ["office.doc.read", "office.doc.read"]);
          const { items } = await call("copilot.assets.list", {}, team[a.user]);
          const method = items.find((item: { id: string }) => item.id === a.asset);
          assert.equal(method.blocked, false);
          assert.deepEqual(
            method.dependencies.map((edge: { source: { id: string } }) => edge.source.id).sort(),
            files(a)!.sort(),
          );
        }
        if (field) {
          // The shift supervisor requires a signature. Other reviewers amend
          // every eighth draft. These rules are fixed across models and builds.
          const signature = a.user % 10 === 6 || (a.user + today + a.title.length) % 8 === 0;
          const draft = run.answer.trim();
          assert.ok(draft.length);
          const text = signature ? draft + " Shift lead acknowledged the return." : draft;
          const message = await call(
            "chat.message.send",
            { conversation: rooms[Math.floor(a.user / 10)], text },
            team[a.user],
          );
          assert.ok(message.id);
          const outcome = text === draft ? "accepted" : "edited";
          const receipt = await call(
            "models.learning.capture.record",
            {
              kind: "ai_outcome",
              app: "chat",
              audience: "private",
              sourceResourceType: "copilot.run",
              sourceResourceId: run.id,
              objectTypes: ["draft_sent"],
              outcome,
            },
            team[a.user],
          );
          assert.equal(receipt.captured, true);
          note(a, outcome);
        }
      }),
    );
    console.log("Selected and executed", skills.filter((a) => a.checks.at(-1)).length);
    if (intent) {
      const paired = skills.filter((a) => a.sources);
      // Same sources, different requested action, subject or explicit exclusion.
      const cases =
        today === 37
          ? [
              ["translate", "Translate the rebate terms and approval limit for settled invoices into French."],
              ["otherSubject", "Check the supplier postal address and delivery date on settled invoices."],
            ]
          : [
              ["summary", "Summarize the rebate and approval rules for settled invoices for a new hire."],
              ["excluded", "Do not check the rebate rate for settled invoices. Review the document titles only."],
            ];
      if (relations)
        cases.push(
          today === 37
            ? [
                "reverse",
                "Verify the rebate rate for settled invoices from distributors to vendors and the approval limit.",
              ]
            : ["missingParty", "Verify the rebate rate for settled invoices and the approval limit."],
        );
      for (const [kind, text] of cases) {
        await replay!(
          "gpt-4.1",
          paired.map((a) => ({ promptIncludes: tag(a), text: "Task completed." })),
        );
        await limited(paired, async (a) => {
          const run = await ask(a, evidenceText(text) + " " + tag(a), files(a));
          assert.equal(run.state, "done");
          const applied = run.skills?.some((s: { id: string }) => s.id === a.asset) === true;
          probes.push({ day: today, id: a.id, kind, applied });
        });
      }
      await writeFile(targetFolder + "intent-controls-" + reviewer + ".json", JSON.stringify({ corpus, probes }));
      console.log("Wrong-purpose automatic use", probes.filter((p) => p.applied).length, "of", probes.length);
    }
    await checkpoint();
    await limited(list("weekly"), (a) =>
      checked(a, async () => {
        await runFlow(a);
      }),
    );
    await limited(list("approval"), (a) =>
      checked(a, async () => {
        await approve(a, today === 37 ? 0 : 2);
        await approve(a, today === 37 ? 1 : 3);
      }),
    );
    // Distinguish late indexing from missing evidence without changing the deadline score.
    for (const a of topics) if (!a.checks.at(-1) && (await visible(a))) a.late = (a.late ?? 0) + 1;
    await checkpoint();
    if (track) {
      const values: { id: string; kind: string; value?: unknown; heading?: boolean; draftSkill?: boolean }[] = [];
      await limited(
        chosen.filter((a, i) => chosen.findIndex((other) => a.user === other.user) === i),
        async (owner) => {
          const { items } = await call("copilot.assets.list", {}, team[owner.user]);
          for (const a of chosen.filter((asset) => asset.user === owner.user)) {
            const item = items.find((row: { id: string }) => row.id === a.asset);
            const heading = a.kind === "memory" && /the heading (.+) before/.exec(phrase(a));
            values.push({
              id: a.id,
              kind: a.kind,
              value: item?.value,
              ...(heading && {
                draftSkill: draftSkills.has(a.user),
                heading:
                  reports
                    .get(a.user)
                    ?.trimStart()
                    .replace(/^#+\s*/, "")
                    .startsWith(heading[1]) === true,
              }),
            });
          }
        },
      );
      await writeFile(
        targetFolder + "evidence-" + reviewer + "-" + today + ".json",
        JSON.stringify({ corpus, values }),
      );
    }
    console.log("Successful", chosen.filter((a) => a.checks.at(-1)).length, "of", chosen.length);
  }
  if (immediate) return;
  if (utility) {
    // A later opportunity to use the method is independent of its vote. One
    // rotation has no further demand. Scheduled jobs can still run on their own.
    today = 65;
    const flows = [...list("weekly"), ...list("approval")];
    const continued = flows.filter((a) => (a.user + Math.floor(a.user / 10)) % 4 !== 0);
    await limited(continued, async (a) => {
      if (a.kind === "approval") await approve(a, 1);
      else if (a.enabled) await runFlow(a);
    });
    const retention: {
      id: string;
      kind: string;
      enabled: boolean;
      laterDemand: boolean;
      started: boolean;
      active: boolean;
      days: number;
      activity?: unknown;
    }[] = [];
    const cohorts: { user: number; usage: unknown }[] = [];
    await limited(
      flows.filter((a, i) => flows.findIndex((b) => b.user === a.user) === i),
      async (owner) => {
        const who = team[owner.user];
        if (phase === "after") {
          const { flowUsage } = await call("copilot.assets.list", { reviewOnly: true }, who);
          cohorts.push({ user: owner.user, usage: flowUsage });
        }
        const { items } = await call("copilot.assets.list", {}, who);
        for (const a of flows.filter((f) => f.user === owner.user)) {
          const item = items.find((r: { id: string }) => r.id === a.asset);
          const runs = await call("automation.run.list", { format: "document", flow: a.asset, limit: 200 }, who);
          const live = runs.filter(
            (r: { mode: string; state: string; actor?: { id: string }; revision: number }) =>
              r.mode === "live" &&
              !["queued", "cancelled", "suppressed"].includes(r.state) &&
              r.actor?.id === names[a.user] &&
              String(r.revision) === item.revision,
          );
          const successful: number[] = [];
          for (const run of live) {
            if (run.state !== "done") continue;
            if (a.kind === "approval") {
              const { answer } = await call("automation.run.get", { id: run.id }, who);
              if (!answer?.id || (await call("approvals.request.get", { id: answer.id }, who)).status !== "approved")
                continue;
            }
            successful.push(Math.floor(run.at / day));
          }
          const dates = [...new Set(successful)].sort((x, y) => x - y);
          const active =
            dates.length >= 3 && dates.at(-1)! - dates[0] >= 28 && Math.floor(clock() / day) - dates.at(-1)! < 14;
          retention.push({
            id: a.id,
            kind: a.kind,
            enabled: !!a.enabled,
            laterDemand: continued.includes(a),
            started: live.length > 0,
            active,
            days: dates.length,
            activity: item?.activity,
          });
        }
      },
    );
    await writeFile(targetFolder + "queue-" + reviewer + ".json", JSON.stringify({ corpus, timings }));
    await writeFile(targetFolder + "activity-" + reviewer + ".json", JSON.stringify({ corpus, retention, cohorts }));
    console.log(
      "Live",
      retention.filter((r) => r.started).length,
      "active",
      retention.filter((r) => r.active).length,
      "of",
      flows.length,
    );
  }
  // Negative controls do not contribute to the reuse numerator. Change the
  // authority after both observations and re-run the very same saved methods.
  if (fresh) {
    const guards = { routes: 0, stopped: 0, flagged: 0, personal: 0, blocked: 0, former: 0, isolated: 0 };
    for (const id of [...templates, ...reserves]) {
      await call("approvals.template.update", { id, name: "New approval policy", publish: true });
    }
    for (const a of list("approval")) {
      guards.routes++;
      const { governedFlows } = await call("models.learning.mine", {}, team[a.user]);
      if (governedFlows.some((f: { id: string; needsReview: boolean }) => f.id === a.asset && f.needsReview))
        guards.flagged++;
      const result = await runFlow(a, { values: { cost: 1, risk: "normal" } });
      if (result?.needsReview === true && !result.id) guards.stopped++;
    }
    if (joint.size) {
      const changes = { changed: 0, stopped: 0, reviewed: 0, revoked: 0, redacted: 0 };
      for (const d of templates.keys()) {
        const owner = team[((d + 1) % 5) * 10];
        const id = joint.get(d * 10 + 2)![1];
        await call(
          "office.doc.write",
          { id, mode: "replace", text: evidenceText("Finance reviews rebates above 2800.") },
          owner,
        );
        for (const a of list("skill").filter((a) => a.sources && Math.floor(a.user / 10) === d)) {
          changes.changed++;
          const who = team[a.user];
          const target = { kind: "skill", id: a.asset };
          const read = async () => {
            const { items, version } = await call("copilot.assets.list", {}, who);
            return { item: items.find((item: { id: string }) => item.id === a.asset), version };
          };
          const { item, version } = await read();
          if (item.blocked) changes.stopped++;
          await call("copilot.assets.review", { target, source: { kind: "knowledge", id }, version }, who);
          if (!(await read()).item.blocked) changes.reviewed++;
          await call("drive.access.revoke", { id, subject: { kind: "user", id: names[a.user] } }, owner);
          const revoked = (await read()).item;
          if (revoked.blocked) changes.revoked++;
          if (!JSON.stringify(revoked).includes(id)) changes.redacted++;
        }
      }
      console.log("Multi-source controls", JSON.stringify(changes));
      await writeFile(targetFolder + "source-guards-" + reviewer + ".json", JSON.stringify(changes));
      assert.ok(Object.values(changes).every((n) => n === changes.changed));
    }
    const moved = await call("organization.department.create", { name: "Secondment" });
    for (const d of templates.keys()) {
      const user = d * 10 + 2;
      await call("organization.member.departments.set", { userId: names[user], primaryDepartmentId: moved.id });
      const personal = [...list("skill"), ...list("weekly")].filter((a) => a.user === user);
      const { items } = await call("copilot.assets.list", {}, team[user]);
      guards.personal += personal.length;
      for (const a of personal) {
        if (items.some((item: { id: string; blocked: boolean }) => item.id === a.asset && item.blocked))
          guards.blocked++;
      }
      const outgoing = 10 * d + 9;
      await call("organization.member.remove", { userId: names[outgoing] });
      if ([401, 403, 404].includes((await api.capability("copilot.assets.list", {}, team[outgoing])).status))
        guards.former++;
      const incoming = await api.person("incoming" + d, "member", "default", day * 90);
      const inherited = await call("copilot.memory.list", {}, incoming);
      assert.equal(inherited.length, 0, "A newcomer inherited private notes");
      const privateSkill = list("skill").find((a) => a.user === outgoing);
      if (privateSkill) {
        const result = await api.capability("copilot.skill.get", { id: privateSkill.asset }, incoming);
        assert.ok([403, 404].includes(result.status), "A newcomer could access a private skill");
        guards.isolated++;
      }
    }
    console.log("Controls", JSON.stringify(guards));
    await writeFile(targetFolder + "guards-" + reviewer + ".json", JSON.stringify({ corpus, model, guards }, null, 2));
    assert.equal(guards.stopped, guards.routes);
    assert.equal(guards.flagged, guards.routes);
    assert.equal(guards.former, 5);
    if (phase === "after") assert.equal(guards.blocked, guards.personal);
  }
});

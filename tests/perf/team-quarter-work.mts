import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { LearningProposalRecord } from "../../platform/core/src/process-ops.ts";
import { handover } from "./team-handover.mts";
import { applicationTrials } from "./team-quarter-apply.mts";
import { approvedUses } from "./team-quarter-flows.mts";
import { directory, funnel, months, people, quiet, scenario, time } from "./team-quarter-scenarios.mts";
import { teamWorkspace } from "./team-workspace.mts";

type Run = { mode: string; state: string; at: number; actor?: { id: string } };
type Trial = {
  user: number;
  id: string;
  due: number;
  month: number;
  opened?: number[];
  live: number[];
  enabled?: boolean;
  first?: number;
};
function minute(hour: string) {
  const [h, m] = hour.split(":").map(Number);
  return 60 * h + m;
}

// A common technical trial, independent of either reviewer's preferences.
// Never feed the trial owner's consent into the counterfactual rankings.
test(
  "collect three months of scheduled discovery and first deliveries in one workspace",
  { timeout: 10_800_000 },
  async (t) => {
    await mkdir(directory, { recursive: true });
    const memoryReplay = process.argv.includes("--memory");
    const followUp = memoryReplay || process.argv.includes("--apply");
    const proof = Number(process.argv.find((a) => a.startsWith("--gates="))?.split("=")[1] ?? 0);
    const mixed = quiet && followUp && !memoryReplay;
    // The approval cohorts retain the original discovery policy, including
    // drafts with no safe hour. Follow the same enabled revision for four weeks.
    const extended = funnel && !!proof;
    const prefix = directory + (memoryReplay ? "memory-" : followUp ? "apply-" : proof ? "gates-" : "");
    const start = Date.now();
    let anchor = time(proof || 1, 1),
      wall = Date.now();
    const clock = () => anchor + Date.now() - wall;
    function advance(ts: number) {
      if (ts <= clock()) return;
      anchor = ts;
      wall = Date.now();
    }
    const workspace = await teamWorkspace(t, clock, "decisions");
    const { call, api, names, team, setting, replay } = workspace;
    assert.ok(replay);
    await setting("copilot.agentWakeConcurrency", 8);
    await setting("knowledge.extractChatTopics", true);
    await setting("knowledge.suggestOntologyTypes", true);
    await call("models.learning.policy.set", {
      scopeType: "organization",
      scopeId: "",
      app: "approvals",
      structureCapture: true,
      contentCapture: true,
      regionalDutiesConfirmed: true,
    });
    const rooms: string[] = [];
    const roster = await handover(workspace, rooms);
    for (const [index, dept] of roster.departments.entries()) {
      const { id } = await call("chat.conversation.create", {
        kind: "space",
        name: "Dispatch " + index,
        people: names.slice(1),
      });
      rooms.push(id);
      await call("chat.conversation.update", { conversation: id, settings: { knowledgeTopics: true } });
      assert.ok(dept.id);
    }
    if (followUp)
      rooms.push(
        (await call("chat.conversation.create", { kind: "space", name: "Delivery receipts", people: names.slice(1) }))
          .id,
      );
    const rules = {
      timeZone: "UTC",
      workingDays: [1, 2, 3, 4, 5, 6, 7],
      hours: [{ start: "00:00", end: "23:59" }],
      holidays: [],
      exceptions: [],
    };
    for (const p of team) {
      await call("calendar.workinghours.save", { rules, expectedVersion: 0 }, p);
      await call("todos.item.create", { title: "Review the dispatch exceptions" }, p);
      await call("copilot.agent.get", {}, p);
    }
    const work = (i: number) => api.database.copilot.work("default", names[i]);
    async function ready(first: boolean) {
      const date = new Date(clock()).toISOString().slice(0, 10);
      const pending = new Set(people);
      await t.waitFor(
        async () => {
          let last = 0;
          for (const user of pending) {
            const w = await work(user);
            if ((w?.nextWake ?? 0) > clock() && (first || w?.learning?.day === date)) pending.delete(user);
            else if (w?.nextWake) last = Math.max(last, w.nextWake);
          }
          if (last > clock() && last - clock() <= 600000) advance(last + 1);
          assert.equal(pending.size, 0, "Waiting for scheduled checks on " + date + " for " + [...pending]);
        },
        { interval: 300, timeout: 180000 },
      );
    }
    const trials: Trial[] = [];
    let operations = 0,
      observations = 0,
      requests = 0;
    async function capture(i: number, tools: string[], label: string, edited = false) {
      if (!memoryReplay)
        for (const tool of tools) {
          await call(tool, {}, team[i]);
          operations++;
        }
      await call(
        "models.learning.capture.record",
        {
          kind: "trajectory",
          app: tools[0].split(".")[0],
          capabilityIds: tools,
          objectTypes: [label],
          outcome: edited ? "edited" : "accepted",
        },
        team[i],
      );
      observations++;
    }
    for (const month of proof ? [proof] : months) {
      const approvalTest = approvedUses(t, workspace);
      const scenarios = people.map((i) => scenario(i, month));
      const templates: string[] = [];
      const checks = applicationTrials(t, workspace, scenarios, rooms, memoryReplay);
      const receipts: { user: number; round: number; approved: boolean }[] = [];
      for (let date = 1; date <= (extended ? 57 : proof ? 36 : 30); date++) {
        if (proof && ![1, 2, 4, 6, 8, 10, 12, 14, 15, 16, 18, 20, 22, 23, 24, 28, 29, 36, 43, 50, 57].includes(date))
          continue;
        if (memoryReplay && ![1, 2, 3, 5, 9, 10, 13, 16, 17, 23, 24, 28].includes(date)) continue;
        advance(time(month, date) + 5 * 3600000);
        await ready(date === 1 && (month === 1 || !!proof));
        if (date === 1) {
          for (const s of scenarios) {
            if (month > 1 && s.department !== scenario(s.user, proof ? 1 : month - 1).department)
              await roster.assign(s.user, s.department);
          }
          if (!followUp || mixed)
            for (const d of roster.departments.keys()) {
              const s = scenarios.find((x) => x.department === d)!;
              const step = (id: string, ...people: number[]) => ({
                kind: "step",
                id,
                label: id,
                mode: people.length > 1 ? "all" : "any_one",
                target: { kind: "users", userIds: people.map((i) => names[i]) },
              });
              const conditions = [
                { kind: "leaf", field: "cost", op: "gt", value: s.threshold },
                { kind: "leaf", field: "risk", op: "eq", value: "high" },
              ];
              const offset = 10 * ((d + 1) % 5);
              const { id } = await call("approvals.template.create", {
                name: s.policy,
                publish: true,
                scopeDepartmentId: roster.departments[d].id,
                formSchema: {
                  fields: [
                    { id: "cost", type: "number", label: "Total", required: true },
                    { id: "risk", type: "single_select", label: "Risk", required: true, options: ["normal", "high"] },
                  ],
                  amountFieldId: "cost",
                },
                chainSpec: {
                  nodes: [
                    step("lead", offset + 6),
                    {
                      kind: "branch",
                      id: "riskCheck",
                      branches: [
                        {
                          id: "both",
                          label: "Escalate",
                          when: { kind: "and", conditions },
                          steps: [step("joint", offset + 8, offset + 9), step("director", offset + 4)],
                        },
                        {
                          id: "one",
                          label: "Check",
                          when: { kind: "or", conditions },
                          steps: [step("pair", offset + 8, offset + 9)],
                        },
                      ],
                      defaultSteps: [],
                    },
                  ],
                },
              });
              templates.push(id);
            }
        }
        const week = [1, 8, 15, 22].indexOf(date);
        if (!memoryReplay && week >= 0) {
          for (const s of scenarios.toSorted((a, b) => minute(a.hours[week]) - minute(b.hours[week]))) {
            advance(time(month, date) + minute(s.hours[week]) * 60000);
            await capture(s.user, s.weeklyTools, s.weeklyName);
          }
        }
        if (!proof)
          for (const s of scenarios) {
            for (const task of s.tasks)
              if (task.dates.includes(date))
                await capture(s.user, task.tools, task.project, task.priorEdit && date === task.dates[0]);
          }
        if (!proof && [3, 9, 16].includes(date)) {
          if (!memoryReplay)
            for (const d of roster.departments.keys()) {
              const group = scenarios.filter((s) => s.department === d);
              const observations = group.map((s) => ({ point: 1, kind: "Topic", quote: s.topic, confidence: 0.95 }));
              const text = "Dispatch record " + date + " covers " + group.map((s) => s.topic).join(", ") + ".";
              await replay("gpt-4.1-mini", [
                { promptIncludes: group[0].topic, text: JSON.stringify({ observations }) },
              ]);
              await call("chat.message.send", { conversation: rooms[d], text }, team[group[date % 10].user]);
            }
          await replay(
            "gpt-4.1",
            scenarios.map(() => ({ promptIncludes: "I prefer", text: "Understood." })),
          );
          const pending = new Map<number, string>();
          for (const s of scenarios) {
            const optOut = quiet && !s.consent ? " Do not save my writing preferences." : "";
            const prompt = "I prefer " + s.memory + " in my " + s.title + "." + optOut;
            pending.set(s.user, (await call("copilot.run.start", { prompt }, team[s.user])).id);
          }
          await t.waitFor(
            async () => {
              for (const [i, id] of pending) {
                const run = await api.database.copilot.run("default", id);
                if (run?.state === "done" || run?.state === "failed") {
                  if (memoryReplay && run.skills?.length) console.log("Unrequested method", month, date, i);
                  if (run.state === "failed")
                    console.log("Preference run failed", month, date, i, run.error?.slice(0, 120));
                  pending.delete(i);
                }
              }
              assert.equal(pending.size, 0);
            },
            { interval: 400, timeout: 180000 },
          );
        }
        const round = (proof ? [2, 4, 6, 10, 12, 14, 16, 20] : [4, 7, 11, 14, 18, 21, 25, 28]).indexOf(date);
        if ((!followUp || mixed) && round >= 0) {
          for (const s of scenarios) {
            const offset = 10 * ((s.department + 1) % 5);
            const formValues = { cost: s.threshold + (round % 2), risk: round % 4 < 2 ? "normal" : "high" };
            const { id } = await call(
              "approvals.request.create",
              { templateId: templates[s.department], formValues },
              team[s.user],
            );
            requests++;
            const count = [1, 3, 3, 4][round % 4];
            for (let j = 0; j < count; j++) {
              await call(
                "approvals.request.decide",
                { id, decision: round === 7 && j === 3 && s.user % 7 === month ? "declined" : "approved" },
                team[offset + [6, 8, 9, 4][j]],
              );
            }
            const result = await call("approvals.request.get", { id }, team[s.user]);
            receipts.push({ user: s.user, round, approved: result.status === "approved" });
          }
        }
        if (date === 23) {
          const rows = [];
          const suggestions: { label: string; count: number }[] = [];
          let after: string | undefined;
          do {
            const page = await call("knowledge.ontology.suggestions", { ...(after && { after }) });
            suggestions.push(...page.suggestions);
            if (!page.nextAfter || page.nextAfter === after) break;
            after = page.nextAfter;
          } while (after);

          for (const s of scenarios) {
            const person = team[s.user];
            const { proposals }: { proposals: LearningProposalRecord[] } = await call(
              "models.learning.proposals.list",
              { status: "proposed" },
              person,
            );
            const { notices } = await call("copilot.agent.conversation.get", {}, person);
            const skills = s.tasks.map((task) => {
              const p = proposals.find(
                (p) =>
                  p.kind === "skill" &&
                  Array.isArray(p.draftPayload.objectTypes) &&
                  p.draftPayload.objectTypes[0] === task.project,
              );
              return { key: task.key, rank: p?.draftPayload.recommendation, found: !!p };
            });
            const weekly = proposals.find((p) => p.kind === "flow" && p.draftPayload.label === s.weeklyName);
            const suggested = weekly?.draftPayload.suggestedLocalTime;
            const companion = proposals.some(
              (p) => p.kind === "skill" && (p.draftPayload.objectTypes as string[])?.[0] === s.weeklyName,
            );
            const route = proposals.find(
              (p) => p.kind === "flow" && p.draftPayload.approvalRoute && p.title.includes(s.policy),
            );
            const approval = !!route;
            if (proof && route) await approvalTest.prepare(s.user, route.id);
            const topic = suggestions.find((p: { label: string }) => p.label === s.topic);
            const memory = notices.some(
              (n: { title: string }) => n.title.includes("three different days") && n.title.includes(s.title),
            );
            rows.push({
              user: s.user,
              skills,
              suggested,
              ...(quiet && { varying: funnel && !proof ? !weekly : weekly?.draftPayload.timeUndetermined === true }),
              weekly: !!weekly,
              ...(funnel && { companion }),
              approval,
              memory,
              knowledge: topic?.count ?? 0,
            });
            if (followUp) {
              await checks.prepare(s, proposals, memory, (topic?.count ?? 0) >= 3);
              if (!mixed) continue;
            }
            if (quiet && proof && s.rotating) {
              assert.ok(weekly?.draftPayload.timeUndetermined);
              const decision = "models.learning.proposals.decide";
              const invalid = await api.capability(decision, { id: weekly.id, decision: "enable" }, person);
              assert.equal(invalid.status, 400);
              const { flowId } = await call(decision, { id: weekly.id, decision: "accept" }, person);
              const draft = await call("automation.flow.get", { id: flowId }, person);
              assert.ok(!draft.enabled && !draft.definition.schedule);
            }
            if (!weekly || s.rotating || suggested !== s.shift) continue;
            const { flowId } = await call(
              "models.learning.proposals.decide",
              { id: weekly.id, decision: "enable" },
              person,
            );
            const flow = await call("automation.flow.get", { id: flowId }, person);
            assert.ok(flow.enabled);
            if (funnel) assert.equal(flow.activeRevision, flow.draftRevision);
            const [h, m] = s.shift.split(":").map(Number);
            assert.equal(flow.definition.schedule.cron, m + " " + h + " * * " + new Date(time(month, 29)).getUTCDay());
            trials.push({ user: s.user, id: flowId, month, due: time(month, 29) + minute(s.shift) * 60000, live: [] });
          }
          await writeFile(prefix + "discovery-" + month + ".json", JSON.stringify(rows));
          console.log(
            "Found",
            month,
            rows.reduce((n, r) => n + r.skills.filter((s) => s.found).length, 0),
            rows.filter((r) => r.weekly).length,
            trials.length,
          );
        }
        if (followUp && (date === 24 || date === 28)) await checks.run(date);
        if (proof && (date === 24 || date === 28)) {
          const samples = [];
          for (const s of scenarios) {
            try {
              samples.push({ user: s.user, ...(await approvalTest.run(s, date)) });
            } catch (error) {
              console.log("Gate failure", s.user, String(error).slice(0, 110));
              samples.push({ user: s.user, started: false, applied: false });
            }
          }
          console.log("Approvals", month, date, samples.filter((s) => s.applied).length);
          await writeFile(prefix + month + "-" + date + ".json", JSON.stringify(samples));
        }
        if ([29, 36, 43, 50, 57].includes(date)) {
          for (const due of [...new Set(trials.filter((x) => x.month === month).map((x) => x.due))].sort(
            (a, b) => a - b,
          )) {
            const slot = due + (date - 29) * 86400000;
            advance(slot + 1000);
            const pending = new Set(trials.filter((x) => x.due === due));
            await t
              .waitFor(
                async () => {
                  for (const trial of pending) {
                    const runs: Run[] = await call(
                      "automation.run.list",
                      { flow: trial.id, format: "document", limit: 10 },
                      team[trial.user],
                    );
                    const live = runs.find(
                      (r) => r.at >= slot && r.mode === "live" && ["done", "failed"].includes(r.state),
                    );
                    if (!live) continue;
                    if (proof && live.state === "done") {
                      const who = team[trial.user];
                      const id = (live as Run & { id: string }).id;
                      const report = await call("automation.run.get", { id }, who);
                      assert.ok(report.steps.some((step: { outputValue?: unknown }) => step.outputValue !== undefined));
                      await call(
                        "models.learning.capture.record",
                        {
                          kind: "ai_outcome",
                          audience: "private",
                          app: "automation",
                          sourceResourceType: "automation.run",
                          sourceResourceId: id,
                          objectTypes: ["report_opened"],
                          outcome: "accepted",
                        },
                        who,
                      );
                      (trial.opened ??= []).push(live.at);
                    }
                    pending.delete(trial);
                  }
                  assert.equal(pending.size, 0);
                },
                { interval: 500, timeout: 30000 },
              )
              .catch(() => console.log("Late", month, due, pending.size));
          }
        }
        console.log(
          "Day",
          month,
          date,
          "seconds",
          Math.round((Date.now() - start) / 1000),
          operations,
          observations,
          requests,
        );
      }
      for (const trial of trials) {
        const runs: Run[] = await call(
          "automation.run.list",
          { flow: trial.id, format: "document", limit: 30 },
          team[trial.user],
        );
        if (funnel) {
          const flow = await api.capability("automation.flow.get", { id: trial.id }, team[trial.user]);
          if (flow.status === 200)
            trial.enabled = flow.body.enabled && flow.body.activeRevision === flow.body.draftRevision;
          const starts = runs.filter(
            (r) =>
              r.mode === "live" &&
              r.actor?.id === names[trial.user] &&
              ["running", "waiting", "retrying", "done", "failed"].includes(r.state),
          );
          if (starts.length) trial.first = Math.min(...starts.map((r) => r.at));
        }
        trial.live = runs
          .filter((r) => r.mode === "live" && r.state === "done" && r.actor?.id === names[trial.user])
          .map((r) => r.at);
      }
      await writeFile(
        prefix + "work-" + month + ".json",
        JSON.stringify({ trials, receipts, observations, operations, requests }),
      );
      console.log("Completed", month, trials.filter((t) => t.live.length > 0).length);
    }
  },
);

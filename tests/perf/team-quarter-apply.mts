import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import type { TestContext } from "node:test";
import { classifyDelivery } from "../../platform/core/src/learning.ts";
import type { LearningProposalRecord } from "../../platform/core/src/process-ops.ts";
import { preferenceCase } from "./team-preferences.mts";
import { followUp } from "./team-quarter-retention.mts";
import { adaptive, digest, directory, scenario } from "./team-quarter-scenarios.mts";
import type { Scenario } from "./team-quarter-scenarios.mts";
import type { teamWorkspace } from "./team-workspace.mts";

type Team = Awaited<ReturnType<typeof teamWorkspace>>;
type Method = { user: number; key: string; id: string; tools: string[]; title: string; revision?: number };
type Observation = {
  user: number;
  key: string;
  ok: boolean;
  change?: string;
  reason?: string;
  selected?: boolean;
  latency?: number;
  first?: boolean;
};
type Source = { resource: { id: string } };
type Entity = { name: string; sources: Source[] };

export function applicationTrials(
  t: TestContext,
  workspace: Team,
  scenarios: Scenario[],
  rooms: string[],
  memoryReplay = false,
) {
  const { api, team, call, replay } = workspace;
  assert.ok(replay);
  const month = scenarios[0].month;
  const skills: Method[] = [];
  const corrections = new Map<string, Set<number>>();
  const memories = new Set<number>();
  const traces = new Map<string, string[]>();
  const registered = new Set<number>();
  async function prepare(s: Scenario, proposals: LearningProposalRecord[], memory: boolean, knowledge: boolean) {
    const person = team[s.user];
    if (knowledge) registered.add(s.user);
    if (s.consent && memory) {
      const note = await call(
        "copilot.memory.save",
        { text: "I prefer " + s.memory + " in my " + s.title + "." },
        person,
      );
      if (note.followed) memories.add(s.user);
    }
    for (const task of s.tasks) {
      const p = proposals.find(
        (row) =>
          row.kind === "skill" &&
          Array.isArray(row.draftPayload.objectTypes) &&
          row.draftPayload.objectTypes[0] === task.project,
      );
      if (!p) continue;
      try {
        const { createdSkillId: id, proposal } = await call(
          "models.learning.proposals.decide",
          { id: p.id, decision: "accept" },
          person,
        );
        await call("copilot.skill.turnon", { id }, person);
        skills.push({
          user: s.user,
          key: task.key,
          id,
          tools: task.tools,
          title: task.project,
          revision: proposal.draftPayload.learnedSkillRevision,
        });
      } catch (error) {
        console.log("Skill unavailable", s.user, task.key, String(error).slice(0, 125));
      }
    }
  }
  async function ask(user: number, prompt: string) {
    const { id } = await call("copilot.run.start", { prompt }, team[user]);
    await t.waitFor(
      async () =>
        assert.ok(
          ["done", "failed", "cancelled"].includes((await api.database.copilot.run("default", id))?.state ?? ""),
        ),
      { interval: 85, timeout: 90000 },
    );
    return (await call("copilot.run.read", { id }, team[user])).run;
  }
  async function limited<T>(items: T[], action: (item: T) => Promise<void>) {
    for (let i = 0; i < items.length; i += 3) await Promise.all(items.slice(i, i + 3).map(action));
  }
  async function run(date: number, retention = false) {
    // Old work is probed only after every quarter-end receipt is frozen.
    // A former assignment never authorizes work under the old access.
    const current = scenarios.filter((s) => !retention || s.department === scenario(s.user, 3).department);
    const probes = retention
      ? scenarios.flatMap((s) => followUp(s.user, month).map((test) => ({ ...test, user: s.user })))
      : [];
    const results: Observation[] = [];
    const save = () =>
      writeFile(
        retention
          ? directory + "return-" + month + ".json"
          : directory + (memoryReplay ? "memory-trials-" : "trials-") + month + "-" + date + ".json",
        JSON.stringify(results),
      );
    const tag = (i: number) => [month, date, i].join("-") + ".";
    if (!memoryReplay)
      for (const s of current) {
        let ok = false;
        if (registered.has(s.user)) {
          const started = performance.now();
          const { entities }: { entities: Entity[] } = await call(
            "knowledge.entity.search",
            { query: s.topic, type: "Topic" },
            team[s.user],
          );
          const latency = Math.round(performance.now() - started);
          const previous = traces.get(s.topic) ?? [];
          const source = entities
            .filter((e) => e.name === s.topic)
            .flatMap((e) => e.sources)
            .find((c) => !previous.includes(c.resource.id));
          if (source) {
            const id = source.resource.id;
            const item = await call(
              "todos.item.create",
              {
                title: "Check " + s.topic,
                source: { type: "chat.conversation", id: rooms[s.department], anchor: { kind: "message", id } },
              },
              team[s.user],
            );
            ok = item.source?.anchor?.id === id;
            if (ok) traces.set(s.topic, [...previous, id]);
          }
          results.push({ user: s.user, key: "k", ok, latency, first: entities[0]?.name === s.topic });
        } else results.push({ user: s.user, key: "k", ok });
      }
    const prompts = current
      .filter((s) => memories.has(s.user))
      .map((s) => {
        const style = s.memory === "a table" ? "tables" : s.memory;
        const sample = preferenceCase("I prefer " + style + " for " + s.title + " updates.", tag(s.user));
        return {
          s,
          sample,
          prompt: "Write my " + s.title + " report in chat only for " + tag(s.user) + " " + sample.facts,
        };
      });
    await replay!(
      "gpt-4.1",
      prompts.map(({ prompt, sample }) => ({ promptIncludes: prompt, text: sample.facts.replace(". ", ".\n") })),
    );
    await limited(prompts, async ({ s, sample, prompt }) => {
      const r = await ask(s.user, prompt);
      const ok = r.state === "done" && sample.matches(r.answer ?? "");
      results.push({ user: s.user, key: "m", ok, ...(!ok && { reason: r.state === "done" ? "layout" : r.state }) });
    });
    await save();
    console.log(
      "Recalled",
      month,
      date,
      registered.size,
      memories.size,
      results.filter((r) => r.ok && r.key === "k").length,
      results.filter((r) => r.ok && r.key === "m").length,
    );
    if (memoryReplay) return;
    for (const key of scenarios[0].tasks.map((t) => t.key)) {
      const tasks = skills
        .filter(
          (s) => s.key === key && (!retention || probes.some((p) => p.user === s.user && p.key === key && p.allowed)),
        )
        .map((m) => ({
          ...m,
          prompt: retention
            ? "Revisit " +
              scenarios.find((s) => s.user === m.user)!.scope +
              ". " +
              probes.find((p) => p.user === m.user && p.key === key)!.prompt +
              " Batch " +
              tag(m.user)
            : m.title + " for batch " + tag(m.user),
          text: "Batch " + date + ". " + m.title + " checked. Review 14 open items.",
        }));
      if (!tasks.length) continue;
      await replay!(
        "gpt-4.1",
        tasks.flatMap((m) => [
          ...m.tools.map((id) => ({
            promptIncludes: m.prompt,
            toolCalls: [{ name: id.replaceAll(".", "_"), arguments: {} }],
          })),
          { promptIncludes: m.prompt, text: m.text },
        ]),
      );
      await limited(tasks, async (m) => {
        const r = await ask(m.user, m.prompt);
        const selected = !!r.skills?.some(
          (skill: { id: string; how: string }) => skill.id === m.id && skill.how === "fits",
        );
        const steps = r.steps
          ?.filter((s: { outcome: string }) => s.outcome === "done")
          .map((s: { capability: string }) => s.capability);
        const reason =
          r.state !== "done"
            ? r.state
            : !selected
              ? "unselected"
              : JSON.stringify(steps) !== JSON.stringify(m.tools)
                ? "sequence"
                : r.answer?.trim() !== m.text
                  ? "answer"
                  : undefined;
        if (reason) {
          results.push({ user: m.user, key, ok: false, selected, reason });
          return;
        }
        if (retention) {
          const unique = r.skills.length === 1;
          results.push({ user: m.user, key, ok: unique, selected, ...(!unique && { reason: "ambiguous" }) });
          return;
        }
        // Exogenous corrections are independent of adoption and of rank.
        // Some roles consistently sign. Other changes vary with the delivery.
        const draw = parseInt(digest([m.user, month, key, date]).slice(0, 6), 16) % 100;
        const sign = m.user % 8 === 1 || draw < 9;
        const sent = sign
          ? m.text + "\n" + workspace.names[m.user]
          : draw < 21
            ? m.text.replace(". ", ".\n")
            : draw < 28
              ? m.text.replace("14 open", "17 open")
              : draw < 32
                ? m.text + " Awaiting details."
                : m.text;
        const change = classifyDelivery(m.text, sent, workspace.names[m.user]);
        const edited = change !== "sent";
        await call("chat.message.send", { conversation: rooms.at(-1), text: sent }, team[m.user]);
        await call(
          "models.learning.capture.record",
          {
            kind: "ai_outcome",
            app: "chat",
            audience: "private",
            sourceResourceType: "copilot.run",
            sourceResourceId: r.id,
            objectTypes: [change === "sent" || change === "edited" ? "draft_sent" : "draft_sent:" + change],
            outcome: edited ? "edited" : "accepted",
          },
          team[m.user],
        );
        if (adaptive && change === "business") {
          const days = corrections.get(m.id) ?? new Set<number>();
          days.add(date);
          corrections.set(m.id, days);
        }
        results.push({ user: m.user, key, ok: true, selected, change });
      });
      await save();
      console.log("Delivered", month, date, key, tasks.length, results.filter((r) => r.key === key && r.ok).length);
    }
  }
  async function revisions() {
    const records = [];
    for (const m of skills) {
      if ((corrections.get(m.id)?.size ?? 0) < 2) continue;
      const current = await call("copilot.skill.get", { id: m.id }, team[m.user]);
      records.push({
        user: m.user,
        key: m.key,
        original: m.revision,
        current: current.revision,
        active: current.active,
      });
    }
    await writeFile(directory + "repairs-" + month + ".json", JSON.stringify(records));
  }
  return { prepare, run, revisions };
}

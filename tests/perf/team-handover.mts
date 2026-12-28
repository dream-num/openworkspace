import assert from "node:assert/strict";
import { depots, field } from "./team-field.mts";
import type { teamWorkspace } from "./team-workspace.mts";

type Team = Awaited<ReturnType<typeof teamWorkspace>>;

export async function handover({ api, call, names, team }: Team, rooms: string[]) {
  const century = names.length === 100;
  const departments: { id: string; groupId: string }[] = [];
  for (const name of field
    ? depots.map((row) => row[0])
    : [
        "Finance",
        "Operations",
        "Delivery",
        "Engineering",
        "Sales",
        ...(century ? ["Legal", "HR", "Support", "Marketing", "Logistics"] : []),
      ]) {
    departments.push(await call("organization.department.create", { name }));
  }
  const home = names.map((_, i) => Math.floor(i / 10));
  const assign = async (i: number, d: number) => {
    await call("organization.member.departments.set", { userId: names[i], primaryDepartmentId: departments[d].id });
    home[i] = d;
  };
  for (const i of names.keys()) await assign(i, home[i]);
  const shared: { id: string; department: boolean; kind: string }[] = [];
  return {
    departments,
    assign,
    members: (d: number) => [...home.keys()].filter((i) => home[i] === d),
    async transfer(day: number) {
      if ([45, 105, 160].includes(day)) {
        const pairs = century
          ? [
              [8, 24],
              [31, 83],
              [45, 65],
            ]
          : [[8, 24]];
        for (const [a, b] of pairs) {
          const first = home[a],
            second = home[b];
          for (const [i, target] of [
            [a, second],
            [b, first],
          ]) {
            if (century) {
              await call("chat.member.remove", { conversation: rooms[home[i]], user: names[i] });
              await call("chat.member.add", {
                conversation: rooms[target],
                people: [names[i]],
                history: { mode: "none" },
              });
            }
            await assign(i, target);
          }
        }
        console.log(JSON.stringify({ day, transfers: pairs.length * 2 }));
      }
      const changes = new Map([
        [52, 7],
        [93, 29],
        [147, 49],
      ]);
      if (century) changes.set(36, 58).set(64, 69).set(81, 77).set(117, 86).set(168, 98);
      const i = changes.get(day);
      if (i === undefined) return;
      const former = team[i];
      await call("organization.member.remove", { userId: names[i] });
      assert.notEqual(
        (await api.capability("chat.message.send", { conversation: rooms[home[i]], text: "Former staff" }, former))
          .status,
        200,
      );
      names[i] = "replacement" + i;
      team[i] = await api.person(names[i], "member", "default", 220 * 86_400_000);
      await assign(i, home[i]);
      await call("chat.member.add", { conversation: rooms[home[i]], people: [names[i]], history: { mode: "none" } });
      assert.equal((await call("copilot.memory.list", {}, team[i])).length, 0);
      console.log(JSON.stringify({ day, replaced: i }));
      return i;
    },
    async nominate(user: number, id: string, kind: string) {
      const department = user !== 2;
      const decide = "models.learning.proposals.decide";
      const result = await api.capability(
        decide,
        { id, decision: "nominate", ...(department && { departmentGroupId: departments[0].groupId }) },
        team[user],
      );
      if (result.status !== 200) {
        console.log(JSON.stringify({ nomination: kind, user, unavailable: result.status }));
        return;
      }
      const review = { id: result.body.proposal.id, decision: "accept" };
      assert.notEqual((await api.capability(decide, review, team[user])).status, 200);
      const approved = await call(decide, review);
      const asset = approved.publishedSkillId ?? approved.createdSkillId ?? approved.flowId;
      assert.ok(asset);
      shared.push({ id: asset, department, kind });
      console.log(JSON.stringify({ nomination: kind, user, department, approved: true }));
    },
    async check(
      day: number,
      ask: (
        i: number,
        prompt: string,
      ) => Promise<{
        answer: string;
        steps: { capability: string; outcome: string }[];
        skills?: { id: string; how: string }[];
      }>,
    ) {
      for (const { id, department, kind } of shared) {
        const read = kind === "skill" ? "copilot.skill.get" : "automation.flow.get";
        const checks = [];
        for (const i of [7, 8, 24, 29, 49, ...(century ? [31, 45, 58, 65, 69, 77, 83, 86, 98] : [])]) {
          const result = await api.capability(read, { id }, team[i]);
          const allowed = !department || home[i] === 0;
          const ok = allowed ? result.status === 200 : [403, 404].includes(result.status);
          checks.push({ i, allowed, ok, status: result.status });
        }
        console.log(JSON.stringify({ day, shared: kind, department, checks }));
        if (day !== (department ? 59 : 119)) continue;
        const i = department ? 7 : 29;
        const who = team[i];
        let used = false;
        let steps: { selected: boolean; called: boolean; current: boolean } | undefined;
        let error: string | undefined;
        try {
          if (kind === "skill") {
            const chosen = department ? (await call("copilot.skill.copy", { id }, who)).id : id;
            await call("copilot.skill.turnon", { id: chosen }, who);
            const title = "Verify onboarding batch " + day;
            await call("todos.item.create", { title }, who);
            const run = await ask(i, "Show my open tasks here in chat.");
            steps = {
              selected: !!run.skills?.some((s) => s.id === chosen && s.how === "fits"),
              called: run.steps.some((s) => s.capability === "todos.item.list" && s.outcome === "done"),
              current: run.answer.includes(title),
            };
            used = steps.selected && steps.called && steps.current;
          } else {
            const shared = await call("automation.flow.get", { id }, who);
            assert.equal(shared.enabled, false);
            const copy = await call(
              "automation.flow.create",
              { name: "Onboarding", definition: shared.definition },
              who,
            );
            const { run } = await call(
              "automation.flow.run",
              { id: copy.id, revision: copy.draftRevision, mode: "test" },
              who,
            );
            const deadline = Date.now() + 20_000;
            while (Date.now() < deadline) {
              const state = await call("automation.run.get", { id: run }, who);
              if (state.state === "done" || state.state === "failed") {
                used = state.state === "done" && state.steps.length === 1 && state.steps[0].state === "done";
                break;
              }
              await new Promise((resolve) => setTimeout(resolve, 200));
            }
          }
        } catch (failure) {
          error = failure instanceof Error ? failure.name : "unavailable";
        }
        console.log(JSON.stringify({ day, newcomer: i, kind, department, used, error, steps }));
      }
    },
  };
}

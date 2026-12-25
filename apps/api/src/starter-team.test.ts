import assert from "node:assert/strict";
import { test } from "node:test";
import { setTimeout } from "node:timers/promises";
import type { ApprovalRequestDetail } from "@open-workspace/core/approvals";
import type { AttentionItemView } from "@open-workspace/core/attention";
import type { ProjectRecord } from "@open-workspace/core/projects";
import type { AppliedStarterPack } from "@open-workspace/core/starter-packs";
import { accountsServer } from "./testing.ts";

type Todo = { title: string; state: string; due?: { date: string } };

test("a sample workspace opens with work to do today, in the hours of the person who opens it", async (context) => {
  const server = await accountsServer(context, { WORKSPACE_TESTING: "1", WORKSPACE_WORKER: "embedded", WORKSPACE_WORKER_INTERVAL: "50" });
  const ada = await server.person("ada", "admin");
  const ok = async <T>(id: string, input: object): Promise<T> => {
    const answer = await server.capability(id, input, ada);
    assert.equal(answer.status, 200, `${id}: ${JSON.stringify(answer.body)}`);
    return answer.body as T;
  };
  const refused = await server.capability("organization.starterpack.apply", { packId: "simulated-company", withTeam: true, timeZone: "Mars/Olympus" }, ada);
  assert.equal(refused.body.code, "invalid_input");

  const zone = "Pacific/Auckland";
  const { resources } = await ok<AppliedStarterPack>("organization.starterpack.apply", { packId: "simulated-company", withTeam: true, timeZone: zone, locale: "en-US" });
  const team = resources.team!;

  const waiting = async () => (await ok<{ items: AttentionItemView[] }>("notifications.attention.list", { status: "todo" })).items.filter(({ kind, actions }) => kind === "notifications.request.pending" && actions.length > 0);
  assert.equal((await waiting()).length, 3, "colleagues' requests wait for the person");
  const requests = () => Promise.all(team.requestIds!.map(id => ok<ApprovalRequestDetail>("approvals.request.get", { id })));
  assert.deepEqual((await requests()).map(({ title, status, requesterId }) => [title, status, team.memberIds.includes(requesterId)]),
    [["Two screens for the meeting room", "pending", true], ["Train tickets for the customer visit", "pending", true], ["Lunch for Thursday’s workshop", "pending", true]]);

  const hour = new Intl.DateTimeFormat("en-GB", { timeZone: zone, hour: "2-digit", hourCycle: "h23" });
  assert.equal(team.eventIds.length, 8);
  const meetings = await Promise.all(team.eventIds.map(event => ok<{ title: string; time: { start: string; end: string; timeZone?: string }; recurrence?: string }>("calendar.event.get", { event })));
  for (const { title, time } of meetings) {
    const at = time.timeZone ? Number(time.start.slice(11, 13)) : Number(hour.format(new Date(time.start)));
    assert.ok(at >= 9 && at < 18, time.start);
    assert.doesNotMatch(title, /Demo|Globex/, "the title says what the meeting is about and nothing else");
  }
  const once = meetings.filter(({ time }) => !time.timeZone).sort((a, b) => a.time.start.localeCompare(b.time.start));
  for (const [i, { title, time }] of once.entries()) if (i) assert.ok(Date.parse(once[i - 1].time.end) <= Date.parse(time.start), `${title} begins after the one before it has ended`);

  const projects = await Promise.all([team.projectId, ...team.projectIds!].map(projectId => ok<ProjectRecord>("projects.project.get", { projectId })));
  assert.deepEqual(projects.map(({ plan }) => `${plan!.milestones.filter(({ done }) => done).length} of ${plan!.milestones.length}`), ["1 of 3", "3 of 4", "1 of 4"], "the projects stand at different points");
  const { scheduleId } = await ok<{ scheduleId: string }>("projects.project.get", { projectId: team.projectId });
  const { items } = await ok<{ items: Todo[] }>("todos.item.list", { list: scheduleId });
  const today = new Intl.DateTimeFormat("en-CA", { timeZone: zone }).format();
  assert.equal(items.length, 3);
  assert.equal(items.filter(({ state }) => state === "done").length, 1, "the project has begun");
  assert.ok(items.some(({ due }) => due?.date === today), "something is due on the person's own today");

  await ok("organization.starterpack.remove", { packId: "simulated-company" });
  assert.deepEqual((await requests()).map(({ status }) => status), ["withdrawn", "withdrawn", "withdrawn"]);
  assert.deepEqual(await ok<unknown[]>("chat.conversation.list", {}), [], "the messages their requests sent are gone with them");
  assert.deepEqual((await ok<{ goals: ProjectRecord[] }>("projects.project.list", { state: "active" })).goals, []);
  // The list of what waits follows the event.
  const until = Date.now() + 10_000;
  while ((await waiting()).length && Date.now() < until) await setTimeout(50);
  assert.deepEqual(await waiting(), [], "nothing is left to decide for people who are gone");
});

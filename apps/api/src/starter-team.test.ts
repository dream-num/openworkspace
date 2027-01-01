import assert from "node:assert/strict";
import { test } from "node:test";
import { setTimeout } from "node:timers/promises";
import type { ApprovalRequestDetail } from "@open-workspace/core/approvals";
import type { AttentionItemView } from "@open-workspace/core/attention";
import type { Desk } from "@open-workspace/core/desk";
import type { GroupPost, GroupTopic } from "@open-workspace/core/groups";
import type { ProjectRecord } from "@open-workspace/core/projects";
import type { ChatPollView } from "@open-workspace/core/space-async";
import type { AppliedStarterPack } from "@open-workspace/core/starter-packs";
import { accountsServer } from "./testing.ts";

type Todo = { title: string; state: string; due?: { date: string } };

test("a sample workspace opens with work to do today, in the hours of the person who opens it", async (context) => {
  const server = await accountsServer(context, {
    WORKSPACE_TESTING: "1",
    WORKSPACE_WORKER: "embedded",
    WORKSPACE_WORKER_INTERVAL: "50",
  });
  const ada = await server.person("ada", "admin");
  const ok = async <T>(id: string, input: object): Promise<T> => {
    const answer = await server.capability(id, input, ada);
    assert.equal(answer.status, 200, `${id}: ${JSON.stringify(answer.body)}`);
    return answer.body as T;
  };
  const refused = await server.capability(
    "organization.starterpack.apply",
    { packId: "simulated-company", withTeam: true, timeZone: "Mars/Olympus" },
    ada,
  );
  assert.equal(refused.body.code, "invalid_input");

  const zone = "Pacific/Auckland";
  await ok("admin.setting.change", { key: "localization.defaultCurrency", value: "CNY", expectedVersion: 0 });
  const { resources } = await ok<AppliedStarterPack>("organization.starterpack.apply", {
    packId: "simulated-company",
    withTeam: true,
    timeZone: zone,
    locale: "en-US",
  });
  const team = resources.team!;

  const waiting = async () =>
    (await ok<{ items: AttentionItemView[] }>("notifications.attention.list", { status: "todo" })).items.filter(
      ({ kind, actions }) => kind === "approvals.request.assigned" && actions.length > 0,
    );
  assert.equal((await waiting()).length, 4, "colleagues' requests wait for the person");
  const requests = () =>
    Promise.all(team.requestIds!.map((id) => ok<ApprovalRequestDetail>("approvals.request.get", { id })));
  const pending = await requests();
  for (const request of pending) assert.equal(request.formValues.currency, "CNY");
  assert.deepEqual(
    pending.map(({ title, status, requesterId }) => [title, status, team.memberIds.includes(requesterId)]),
    [
      "Translate the Globex renewal slides",
      "Lunch for the workshop",
      "Train tickets for the customer visit",
      "Globex · Reserve capacity for 50 seats",
    ].map((title) => [title, "pending", true]),
    "the follow-up arrives last and is read first",
  );
  const quote = pending.at(-1)!;
  assert.equal(quote.formValues.counterparty, "Pine Compute");
  assert.equal(quote.formValues.contractValue, 550);

  const conversation = team.spaceId;
  const { polls } = await ok<{ polls: ChatPollView[] }>("chat.poll.list", { conversation });
  assert.equal(polls.length, 1);
  const poll = polls[0];
  assert.equal(poll.createdBy, team.memberIds[2]);
  assert.equal(poll.state, "open");
  assert.deepEqual(poll.myVotes, []);
  assert.deepEqual(
    poll.options.map(({ count }) => count),
    [2, 2],
  );
  assert.ok(poll.options.every(({ voters }) => voters?.every((voter) => team.memberIds.includes(voter))));
  const vote = await ok<{ poll: ChatPollView }>("chat.poll.vote", { conversation, poll: poll.id, options: [1] });
  assert.equal(vote.poll.options[1].count, 3);
  assert.equal((await ok<ApprovalRequestDetail>("approvals.request.get", { id: quote.id })).status, "pending");

  assert.equal(team.eventIds.length, 18);
  const meetings = await Promise.all(
    team.eventIds.map((event) =>
      ok<{
        title: string;
        description?: string;
        time: { start: string; end: string; timeZone?: string };
        recurrence?: string;
        color?: string;
      }>("calendar.event.get", { event }),
    ),
  );
  assert.ok(new Set(meetings.map(({ color }) => color)).size >= 5, "the kinds of work differ in color");
  const timed = meetings.filter(({ time }) => time.start.length > 10);
  assert.equal(timed.length, 17, "one of them, the visit, takes whole days");
  for (const { title, time } of timed) {
    assert.equal(time.timeZone, zone);
    const at = Number(time.start.slice(11, 13));
    assert.ok(at >= 9 && at < 19, time.start);
    assert.doesNotMatch(title, / · Demo|Globex renewal/, "the main case name is not added to unrelated meetings");
  }
  const once = timed.filter(({ recurrence }) => !recurrence).sort((a, b) => a.time.start.localeCompare(b.time.start));
  for (const [i, { title, time }] of once.entries())
    if (i) assert.ok(once[i - 1].time.end <= time.start, `${title} begins after the one before it has ended`);

  const projects = await Promise.all(
    [team.projectId, ...team.projectIds!].map((projectId) => ok<ProjectRecord>("projects.project.get", { projectId })),
  );
  assert.deepEqual(
    projects.map(({ plan }) => `${plan!.milestones.filter(({ done }) => done).length} of ${plan!.milestones.length}`),
    ["1 of 3", "2 of 3", "1 of 3", "2 of 3", "1 of 4", "2 of 4"],
    "the projects stand at different points",
  );
  assert.equal(new Set(projects.map(({ ownerId }) => ownerId)).size, 6, "each has somebody else leading it");
  const rooms = await ok<{ id: string; name: string; unread?: number }[]>("chat.conversation.list", {});
  const room = rooms.find(({ id }) => id === team.roomId)!;
  assert.equal(room.name, "Globex · Seat reservation");
  const followUp = projects[1];
  assert.equal(followUp.title, room.name);
  assert.ok(
    followUp.bindings.some(({ resource }) => resource.type === "approvals.request" && resource.id === quote.id),
  );
  assert.ok(followUp.summary?.includes(poll.question));
  assert.ok(followUp.bindings.some(({ resource }) => resource.type === "chat.conversation" && resource.id === room.id));
  const meeting = meetings.find(({ title }) => title === room.name);
  assert.match(meeting?.description ?? "", /50 optional seats/);
  const schedule = await ok<{ items: { notes?: string }[] }>("todos.item.list", { list: followUp.scheduleId });
  assert.ok(schedule.items.some(({ notes }) => notes?.includes(poll.question)));
  assert.ok(room.unread, "it has something new to read");

  const groupId = team.inbox!.id;
  const topics = await ok<GroupTopic[]>("organization.group.topic.list", { groupId });
  assert.deepEqual(topics.map((item) => item.status).toSorted(), ["in_progress", "in_progress", "open", "resolved"]);
  assert.ok(
    topics.every((item) => item.postCount === 2 && (!item.assigneeId || team.memberIds.includes(item.assigneeId))),
  );
  const { posts } = await ok<{ posts: GroupPost[] }>("organization.group.topic.get", {
    groupId,
    topicId: topics.find(({ subject }) => subject === room.name)!.id,
  });
  assert.equal(posts[0].body, poll.question);
  assert.equal(posts[1].body, quote.formValues.summary);
  assert.ok(posts.every((post) => !post.distribute && team.memberIds.includes(post.authorId)));
  assert.equal(projects[0].progress?.pending[0].author, team.memberIds[3]);
  for (const [index, project] of projects.slice(0, 4).entries()) {
    const [thread] = project.threads!;
    assert.equal(thread.conversation, [team.spaceId, team.roomId, ...team.caseSpaceIds!][index]);
    const message = await ok<{ text: string }>("chat.message.get", {
      conversation: thread.conversation,
      message: thread.root,
    });
    assert.ok(project.summary?.includes(message.text));
    assert.ok(
      project.bindings.some(({ resource }) => resource.type === "organization.group" && resource.id === groupId),
    );
    if (index === 0) continue;
    const update = project.progress!.updates[0];
    assert.equal(update.author, project.ownerId);
    assert.equal(update.health, index === 3 ? "onTrack" : "atRisk");
    assert.equal(update.text, message.text);
    const tasks = await ok<{ items: { id: string; title: string }[] }>("todos.item.list", { list: project.scheduleId });
    assert.equal(tasks.items.find(({ id }) => id === thread.taskId)?.title, update.next);
    assert.ok(meetings.some(({ title }) => title === project.title));
  }

  const desk = () => ok<Desk>("workbench.desk.get", {});
  assert.deepEqual(
    [(await desk()).backdrop, (await desk()).widgets],
    ["alps", (await desk()).templates.find(({ id }) => id === "everyday")!.widgets],
    "the sample's desk is the usual one on a picture",
  );
  const { scheduleId } = await ok<{ scheduleId: string }>("projects.project.get", { projectId: team.projectId });
  const { items } = await ok<{ items: Todo[] }>("todos.item.list", { list: scheduleId });
  const today = new Intl.DateTimeFormat("en-CA", { timeZone: zone }).format();
  assert.equal(items.length, 3);
  assert.equal(items.filter(({ state }) => state === "done").length, 1, "the project has begun");
  assert.ok(
    items.some(({ due }) => due?.date === today),
    "something is due on the person's own today",
  );

  await ok("organization.starterpack.remove", { packId: "simulated-company" });
  assert.equal((await server.capability("organization.group.topic.list", { groupId }, ada)).body.code, "not_found");
  assert.deepEqual(
    (await requests()).map(({ status }) => status),
    Array(4).fill("withdrawn"),
  );
  assert.deepEqual(
    await ok<unknown[]>("chat.conversation.list", {}),
    [],
    "the messages their requests sent are gone with them",
  );
  assert.deepEqual((await ok<{ goals: ProjectRecord[] }>("projects.project.list", { state: "active" })).goals, []);
  assert.deepEqual(
    [(await desk()).backdrop, (await desk()).isDefault],
    ["calm", true],
    "the desk is the ordinary one again",
  );
  // The list of what waits follows the event.
  const until = Date.now() + 10_000;
  while ((await waiting()).length && Date.now() < until) await setTimeout(50);
  assert.deepEqual(await waiting(), [], "nothing is left to decide for people who are gone");
});

test("a desk arranged after the sample was installed stays when the sample goes", async (context) => {
  const server = await accountsServer(context, {
    WORKSPACE_TESTING: "1",
    WORKSPACE_WORKER: "embedded",
    WORKSPACE_WORKER_INTERVAL: "50",
  });
  const ada = await server.person("ada", "admin");
  const ok = async <T>(id: string, input: object): Promise<T> => {
    const answer = await server.capability(id, input, ada);
    assert.equal(answer.status, 200, `${id}: ${JSON.stringify(answer.body)}`);
    return answer.body as T;
  };
  const first = await ok<AppliedStarterPack>("organization.starterpack.apply", {
    packId: "simulated-company",
    withTeam: true,
    locale: "en-US",
  });
  const inbox = first.resources.team!.inbox!;
  const ref = { groupId: inbox.id, topicId: inbox.topics[0].id };
  const body = "Keep this reply when removing the sample.";
  // A reply and a reassignment can arrive on the same clock tick as the original posts.
  const clock = context.mock.method(Date, "now", () => inbox.topics[0].updatedAt);
  const { post } = await ok<{ post: GroupPost }>("organization.group.post.create", { ...ref, body, distribute: false });
  const updated = await ok<GroupTopic>("organization.group.topic.manage", { ...ref, assigneeId: "ada" });
  clock.mock.restore();
  assert.ok(post.createdAt > inbox.topics[0].updatedAt);
  assert.ok(updated.updatedAt > post.createdAt);
  const { version, widgets } = await ok<Desk>("workbench.desk.get", {});
  const mine = await ok<Desk>("workbench.desk.update", { widgets: widgets.slice(1), expectedVersion: version });
  await ok("organization.starterpack.remove", { packId: "simulated-company" });
  assert.deepEqual(await ok<Desk>("workbench.desk.get", {}), mine);

  const { posts } = await ok<{ posts: GroupPost[] }>("organization.group.topic.get", ref);
  assert.ok(posts[0].createdAt < posts[1].createdAt);
  assert.equal(posts.at(-1)?.body, body);

  // Whoever has a desk of their own already keeps it through all of it.
  const { resources } = await ok<AppliedStarterPack>("organization.starterpack.apply", {
    packId: "simulated-company",
    withTeam: true,
    locale: "en-US",
  });
  assert.deepEqual(await ok<Desk>("workbench.desk.get", {}), mine);

  // Neither a colleague removed by hand nor an app turned off since keeps the sample here.
  const projects = () => ok<{ goals: ProjectRecord[] }>("projects.project.list", { state: "active" });
  const leader = (await projects()).goals.find(({ id }) => id === resources.team!.projectIds![0])!.ownerId;
  await ok("organization.member.remove", { userId: leader });
  await ok("admin.setting.change", { key: "workspace.servicesOff", value: ["approvals"], expectedVersion: 0 });
  await ok("organization.starterpack.remove", { packId: "simulated-company" });
  assert.deepEqual((await projects()).goals, []);
});

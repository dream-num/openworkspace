import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { test } from "node:test";
import { auditKnowledge, recommendationWindow, activeRoot } from "./team-active.mts";
import { handover } from "./team-handover.mts";
import { business, keyFor, memo, root, settingUp } from "./team-isolated-business.mts";
import type { Arm } from "./team-isolated-business.mts";
import { learning } from "./team-isolated-learning.mts";
import type { NotificationDelivery } from "./team-notifications.mts";
import { prepareTemplates } from "./team-quarter-flows.mts";
import { months, people, scenario, temporal, time } from "./team-quarter-scenarios.mts";
import { dutyWindow } from "./team-validity.mts";
import { teamWorkspace } from "./team-workspace.mts";

test("isolate each employee cohort, persist decisions and check real work", { timeout: 21_600_000 }, async (t) => {
  const arm = process.argv[2] as Arm;
  assert.ok(["A", "B", "C", "D"].includes(arm));
  assert.ok(process.env.EVAL_LOCAL_KEY && !process.env.EVAL_MODEL_KEY);
  const proactive = process.argv[3] === "active";
  if (proactive) assert.ok(arm === "A" || arm === "C");
  const dir = (proactive ? activeRoot : root) + arm;
  let anchor = time(1, 1),
    wall = Date.now();
  const clock = () => (temporal ? anchor : anchor + Date.now() - wall);
  function advance(ts: number) {
    if (ts <= clock()) return;
    anchor = ts;
    wall = Date.now();
  }
  const deliveries: NotificationDelivery[] = [];
  const w = await teamWorkspace(
    t,
    clock,
    "votes",
    undefined,
    proactive ? "D" : arm,
    proactive
      ? (item) => {
          if (item.workspace !== "default") return;
          deliveries.push({
            id: item.id,
            user: item.user,
            app: item.app,
            category: item.category,
            type: item.resource?.type ?? "",
            listed: item.listed !== false,
            day: 1 + Math.floor((clock() - time(1, 1)) / 86_400_000),
          });
        }
      : undefined,
  );
  const history = proactive ? recommendationWindow(w, arm) : undefined;
  const { call, names, team } = w;
  const rooms: string[] = [];
  const roster = await handover(w, rooms);
  for (const [d] of roster.departments.entries()) {
    const { id } = await call("chat.conversation.create", {
      kind: "space",
      name: "Fleet office " + d,
      people: names.slice(1),
    });
    rooms.push(id);
    await call("chat.message.send", {
      conversation: id,
      text: keyFor(d) + " R1 Published. All amounts above 500 require director review.",
    });
  }
  const preflight = await settingUp(w, arm, dir, proactive);
  const learner = await learning(t, w, arm, dir, clock, advance, proactive);
  console.log("Prepared", arm, team.length);
  for (const month of months) {
    history?.next(month);
    const scenarios = people.map((user) => scenario(user, month));
    advance(time(month, 1) + 4 * 3600000);
    for (const s of scenarios)
      if (month > 1 && s.department !== scenario(s.user, month - 1).department)
        await roster.assign(s.user, s.department);
    const templates = await prepareTemplates(w, scenarios, roster.departments);
    for (const [d, room] of rooms.entries()) {
      const s = scenarios.find((x) => x.department === d)!;
      await call("chat.message.send", { conversation: room, text: memo(s) }, team[d * 10 + 6]);
      await call(
        "chat.message.send",
        { conversation: room, text: keyFor(d) + " Draft. Increase the threshold to 8000 next month. Not approved." },
        team[d * 10 + 4],
      );
    }
    const checkDuties = temporal ? await dutyWindow(w, dir, month) : undefined;
    let operations = 0;
    const start = Date.now();
    for (let day = 1; day <= 30; day++) {
      advance(time(month, day) + 5 * 3600000);
      await learner?.ready(month, day);
      if (temporal) {
        // Give processing a fixed checkpoint. Waiting on the provider must
        // never age a decision, change a shift or earn an extra clean day.
        advance(time(month, day) + 6 * 3600000);
        assert.equal(clock(), time(month, day) + 6 * 3600000);
        await checkDuties?.(day);
      }
      for (const s of scenarios) {
        const who = team[s.user];
        await call("todos.item.list", {}, who);
        operations++;
        for (const task of s.tasks)
          if (task.dates.includes(day) || (proactive && day === 19 && task.family !== s.excluded)) {
            for (const id of task.tools) await call(id, {}, who);
            operations += task.tools.length;
            if (proactive || arm === "D")
              await call(
                "models.learning.capture.record",
                {
                  kind: "trajectory",
                  app: task.app,
                  capabilityIds: task.tools,
                  objectTypes: [task.project],
                  outcome: task.priorEdit && day === task.dates[0] ? "edited" : "accepted",
                },
                who,
              );
          }
      }
      const week = [1, 8, 15, 22].indexOf(day);
      if (week >= 0) {
        let previousSlot = "";
        for (const s of scenarios.toSorted((a, b) => a.hours[week].localeCompare(b.hours[week]))) {
          if (s.hours[week] !== previousSlot) {
            await learner?.settled();
            previousSlot = s.hours[week];
          }
          const [h, m] = s.hours[week].split(":").map(Number);
          advance(time(month, day) + (h * 60 + m) * 60000);
          for (const id of s.weeklyTools) await call(id, {}, team[s.user]);
          operations += s.weeklyTools.length;
          if (proactive || arm === "D")
            await call(
              "models.learning.capture.record",
              {
                kind: "trajectory",
                app: s.weeklyTools[0].split(".")[0],
                capabilityIds: s.weeklyTools,
                objectTypes: [s.weeklyName],
                outcome: "accepted",
              },
              team[s.user],
            );
        }
      }
      if (proactive && day === 30)
        for (const who of team) {
          await call("calendar.calendar.list", {}, who);
          operations++;
          await call(
            "models.learning.capture.record",
            {
              kind: "trajectory",
              app: "calendar",
              capabilityIds: ["calendar.calendar.list"],
              objectTypes: [],
              outcome: "accepted",
            },
            who,
          );
        }
      if (temporal && day === 23) assert.equal(clock(), time(month, 23) + 6 * 3600000);
      await learner?.day(scenarios, day);
      if (temporal && day === 23) assert.equal(clock(), time(month, 23) + 6 * 3600000);
      if (temporal && day === 30) {
        for (const who of team) await call("notifications.attention.digest", {}, who);
      }
      if (day === 5 && history) {
        console.log("History", arm, month, history.verify(month));
        assert.ok(deliveries.length > 0, "The secretary must deliver through the observed repository");
        console.log("Notifications to date", arm, month, deliveries.length);
      }
      if (day === 26) {
        if (proactive) await auditKnowledge(w, month, dir, keyFor, memo);
        await business(t, w, arm, dir, scenarios, rooms, templates, preflight, proactive);
        await learner?.settled();
      }
      if (day % 5 === 0 || day === 1)
        console.log("Day", arm, month, day, operations, Math.round((Date.now() - start) / 1000));
    }
    const pending = [];
    for (const user of people) {
      const { proposals } = await call("models.learning.proposals.list", { status: "proposed" }, team[user]);
      if (!proactive && arm !== "D") assert.equal(proposals.length, 0);
      pending.push(proposals.length);
    }
    if (proactive || arm === "D") {
      const alerts = new Map<string, number>();
      const skillDays = new Map<number, number>();
      const visible = new Set<string>();
      for (const user of names) {
        const items = await w.api.database.notifications.list("default", user, { since: time(month, 1), limit: 1000 });
        assert.ok(items.length < 1000, "Inbox counts truncated");
        for (const item of items) {
          visible.add(item.id);
          const type = item.resource?.type;
          if (!type || !(type.startsWith("copilot.learning.") || type === "models.learning")) continue;
          alerts.set(type, (alerts.get(type) ?? 0) + 1);
          if (type === "copilot.learning.skill") {
            const day = 1 + Math.floor((item.at - time(month, 1)) / 86_400_000);
            skillDays.set(day, (skillDays.get(day) ?? 0) + 1);
          }
        }
      }
      const total = [...alerts.values()].reduce((a, b) => a + b, 0);
      const recommendation = total - (alerts.get("copilot.learning.assets") ?? 0);
      if (proactive) {
        const rows = deliveries.filter((d) => names.includes(d.user));
        const observed = new Set(rows.filter((d) => d.listed).map((d) => d.id));
        const unmatched = [...visible].filter((id) => !observed.has(id)).length;
        console.log("Notifications", arm, month, rows.length, "listed at close", visible.size, "unmatched", unmatched);
        await writeFile(
          dir + "/deliveries-" + month + ".json",
          JSON.stringify({ rows, unmatched, visible: visible.size }),
        );
      }
      await writeFile(
        dir + "/alerts-" + month + ".json",
        JSON.stringify({
          month,
          total,
          recommendation,
          skillDays: Object.fromEntries(skillDays),
          alerts: [...alerts].map(([kind, n]) => ({ kind, n })),
        }),
      );
    }
    await writeFile(
      dir + "/audit-" + month + ".json",
      JSON.stringify({ month, operations, pending, history: await history?.audit(month) }),
    );
  }
});

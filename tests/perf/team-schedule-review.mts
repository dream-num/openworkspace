import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { removeTestDirectory } from "../../platform/database/src/testing/directory.ts";
import type { Suggestion } from "./team-decisions.mts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

const day = 86_400_000;
type Vote = { id: string; profile: string; decision: string };
type Draft = { offer: Suggestion; vote: Vote; asset: string; revision: number; choice?: string; dates: number[] };

// This is a separate follow-up experiment. Never add these decisions or
// executions to the original ballots, two-cycle yield or retention rates.
test(
  "owners revisit rehearsed weekly drafts and only explicit activation permits scheduled runs",
  { timeout: 1_800_000 },
  async (t) => {
    assert.equal(process.env.EVAL_YIELD, "1");
    const { candidate, voteBatch, call: configure } = await teamWorkspace(t, undefined, "votes");
    await configure("models.role.update", { role: "chat", model: candidate });
    const folder = teamFolder(true) + "month-after/";
    const source = await readFile(folder + "decisions.json", "utf8");
    const offers: Suggestion[] = JSON.parse(source);
    const { model, result, corpus }: { model: string; result: Vote[]; corpus: string } = JSON.parse(
      await readFile(folder + "votes-" + candidate.model + ".json", "utf8"),
    );
    assert.equal(corpus, createHash("sha256").update(source).digest("hex"));
    assert.equal(model, candidate.model);
    assert.equal(result.length, 400);
    const data = await mkdtemp(join(tmpdir(), "workspace-schedule-review-"));
    t.after(() => removeTestDirectory(data));
    await cp(folder + "seed", data, { recursive: true });
    const { start } = JSON.parse(await readFile(folder + "work.json", "utf8"));
    let today = 30;
    const origin = Date.now();
    const clock = () => start + (today - 1) * day + 3_600_000 + Date.now() - origin;
    const { call, team } = await teamWorkspace(t, clock, "decisions", { data, restore: true });
    const drafts: Draft[] = [];
    for (const vote of result) {
      const offer = offers[Number(vote.id.slice(1)) - 1];
      if (vote.decision !== "ACCEPT" || offer.kind !== "weekly") continue;
      const who = team[offer.user];
      const { proposals } = await call("models.learning.proposals.list", { status: "proposed" }, who);
      const proposal = proposals.find((p: { title: string }) => p.title === offer.title);
      assert.ok(proposal?.draftPayload.schedulePreview.readOnly);
      const { flowId: asset } = await call(
        "models.learning.proposals.decide",
        { id: proposal.id, decision: "accept" },
        who,
      );
      const flow = await call("automation.flow.get", { id: asset }, who);
      assert.equal(flow.enabled, false);
      drafts.push({ offer, vote, asset, revision: flow.draftRevision, dates: [] });
    }
    const checkpoint = () =>
      writeFile(
        folder + "schedule-review-" + model + ".json",
        JSON.stringify({
          corpus,
          model,
          today,
          drafts: drafts.map((d) => ({ id: d.vote.id, choice: d.choice, dates: d.dates })),
        }),
      );
    console.log("Saved off", drafts.length);
    today = 37;
    for (const draft of drafts) {
      const { asset: id, revision, offer, vote } = draft;
      const who = team[offer.user];
      const { run } = await call("automation.flow.run", { id, revision, mode: "test" }, who);
      await t.waitFor(async () => assert.equal((await call("automation.run.get", { id: run }, who)).state, "done"), {
        timeout: 90_000,
        interval: 200,
      });
      const { items, version } = await call("copilot.assets.list", { reviewOnly: true }, who);
      const item = items.find((r: { id: string }) => r.id === id);
      if (item?.value?.action !== "schedule") continue;
      assert.equal(item.activity.started, false);
      const prompt =
        "Act as this employee. " +
        vote.profile +
        " You saved this private weekly schedule disabled. " +
        "After a successful test a week later you can open the editor or dismiss the reminder. " +
        "Choose KEEP_OFF to leave it disabled, ENABLE to authorize this exact weekly schedule, " +
        "or H0 through H23 to explicitly authorize a different local hour and enable. Keep it off if uncertain. " +
        "Return JSON keyed by item ID. " +
        JSON.stringify({ id: vote.id, title: offer.title, details: offer.details });
      const choices = { [vote.id]: ["KEEP_OFF", "ENABLE", ...Array.from({ length: 24 }, (_, i) => "H" + i)] };
      const decision = await voteBatch(offer.user, prompt, choices).catch(() => voteBatch(offer.user, prompt, choices));
      const choice = (draft.choice = decision[vote.id]);
      if (choice === "KEEP_OFF") {
        await call(
          "copilot.assets.review",
          { target: { kind: "flow", id }, reviewOnly: true, version, action: "renew" },
          who,
        );
      } else {
        if (choice !== "ENABLE") {
          const { definition } = await call("automation.flow.get", { id }, who);
          assert.match(definition.schedule.cron, /^0 9 /);
          definition.schedule.cron = definition.schedule.cron.replace(/^0 9 /, "0 " + choice.slice(1) + " ");
          draft.revision = (
            await call("automation.flow.update", { id, definition, expectedRevision: revision }, who)
          ).draftRevision;
        }
        const input = { id, revision: draft.revision };
        const { findings } = await call("automation.flow.verify", input, who);
        assert.ok(!findings.some((f: { severity: string }) => f.severity === "error"));
        await call("automation.flow.turnon", input, who);
      }
      const current = await call("automation.flow.get", { id }, who);
      assert.equal(current.enabled, choice !== "KEEP_OFF");
      assert.ok(
        !(await call("copilot.assets.list", { reviewOnly: true }, who)).items.some((r: { id: string }) => r.id === id),
      );
      await checkpoint();
    }
    const enabled = drafts.filter((d) => d.choice && d.choice !== "KEEP_OFF");
    console.log("Enabled by follow-up", enabled.length);
    // A jump of exactly one week keeps each due occurrence inside its grace period.
    // There is no live invocation by the fixture.
    for (today of [44, 51, 58, 65, 72]) {
      await t
        .waitFor(
          async () => {
            for (const draft of enabled) {
              const runs = await call(
                "automation.run.list",
                { format: "document", flow: draft.asset, limit: 100 },
                team[draft.offer.user],
              );
              const successful: number[] = runs
                .filter(
                  (r: { mode: string; state: string; revision: number }) =>
                    r.mode === "live" && r.state === "done" && r.revision === draft.revision,
                )
                .map((r: { at: number }) => Math.floor(r.at / day));
              draft.dates = [...new Set(successful)].sort((a, b) => a - b);
            }
            assert.ok(enabled.every((d) => d.dates.includes(Math.floor(clock() / day))));
          },
          { interval: 1000, timeout: 100_000 },
        )
        .catch(() => console.log("Missing occurrence", today));
      await checkpoint();
      console.log(
        "Schedule day",
        today,
        "completed",
        enabled.filter((d) => d.dates.includes(Math.floor(clock() / day))).length,
      );
    }
    for (const draft of drafts) {
      const { items } = await call("copilot.assets.list", {}, team[draft.offer.user]);
      const item = items.find((r: { id: string }) => r.id === draft.asset);
      const dates = draft.dates;
      const active =
        dates.length >= 3 && dates.at(-1)! - dates[0] >= 28 && Math.floor(clock() / day) - dates.at(-1)! < 14;
      assert.equal(item.activity.started, dates.length > 0);
      assert.equal(item.activity.active, active);
    }
  },
);

import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { test } from "node:test";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

// Unlike the fixed monthly workload, the provider decides which tools to call.
// A correct final number alone is not proof of two stable read receipts.
test(
  "check natural attachment use, learning and revision changes with live tool calls",
  { timeout: 1_200_000 },
  async (t) => {
    const day = 86_400_000;
    const start = Date.now();
    let today = 1;
    const clock = () => (Math.ceil(start / day) + today - 0.5) * day + Date.now() - start;
    const { call, api, team, names, candidate } = await teamWorkspace(t, clock, "votes");
    for (const role of ["chat", "fast"]) await call("models.role.update", { role, model: candidate });
    const reader = team[1];
    const work = () => api.database.copilot.work("default", names[1]);
    await call("copilot.agent.get", {}, reader);
    await t.waitFor(async () => assert.ok((await work())?.nextWake), { timeout: 30_000 });
    const files: string[] = [];
    const relations = process.env.EVAL_RELATIONS === "1";
    const guide = (limit: number) => "AlpineRebate requires Finance approval for each rebate over " + limit + " CNY.";
    const titles = ["Alpine sales", "Finance review"];
    for (const [index, text] of [
      relations
        ? "AlpineRebate on settled invoices from vendors to distributors is 6%. AlpineRebate on settled invoices from distributors to vendors is 9%."
        : "AlpineRebate credits 6% of settled revenue.",
      guide(3200),
    ].entries()) {
      const who = team[index * 2];
      const { id } = await call("office.document.create", { kind: "doc", name: titles[index], text }, who);
      await call("drive.access.grant", { id, subject: { kind: "user", id: names[1] }, role: "viewer" }, who);
      files.push(id);
    }
    const samples: object[] = [];
    let skill: string | undefined;
    const ask = async (limit: number, otherPurpose?: string, reverse = false) => {
      const attachments = today % 2 ? files : [...files].reverse();
      const question = (parties: string) =>
        "Read both attached documents in full. Check the AlpineRebate rate for settled invoices from " +
        parties +
        " and the Finance approval threshold. State the direction, the applicable rate only and the threshold, citing both file names.";
      const prompt =
        otherPurpose ??
        (relations
          ? question(reverse ? "distributors to vendors" : "vendors to distributors")
          : "Read both attached documents in full. What rebate rate and Finance approval threshold apply to AlpineRebate? Cite the file name for each.");
      const { id } = await call("copilot.run.start", { prompt, attachments }, reader);
      await t.waitFor(
        async () => {
          const run = await api.database.copilot.run("default", id);
          assert.ok(run && ["done", "failed", "cancelled", "waiting"].includes(run.state));
        },
        { interval: 200, timeout: 240_000 },
      );
      const { run } = await call("copilot.run.read", { id }, reader);
      const answer = String(run.answer ?? "")
        .normalize("NFKC")
        .toLowerCase();
      const compact = answer.replace(/[,\s]/g, "");
      const tools = run.steps
        .filter((s: { outcome: string }) => s.outcome === "done")
        .map((s: { capability: string }) => s.capability);
      // A completed chat answer can be visible before its private capture commits.
      // Keep this simulated day open without counting unsupported answers as observations.
      let recorded: boolean | undefined;
      if (process.env.EVAL_VALUE === "1" && today <= 3 && run.state === "done") {
        const saved = await api.database.copilot.run("default", id);
        const read = async () =>
          (await api.database.learning.listCaptures("default", { userId: names[1], app: "copilot" })).some(
            (c) => c.timings.startedAt === saved?.startedAt && c.approvals.filter((a) => a.read).length >= 2,
          );
        recorded = await t
          .waitFor(async () => assert.ok(await read()), { interval: 100, timeout: 5_000 })
          .then(
            () => true,
            () => false,
          );
      }
      const sample = {
        today,
        state: run.state,
        tools,
        limit,
        recorded,
        ...(otherPurpose && { otherPurpose: true }),
        ...(reverse && { reverse }),
        correct:
          compact.includes(reverse ? "9%" : "6%") &&
          (!relations || !compact.includes(reverse ? "6%" : "9%")) &&
          compact.includes(String(limit)) &&
          !compact.includes(limit === 3200 ? "2800" : "3200"),
        namedBoth: titles.every((title) => answer.includes(title.toLowerCase())),
        automatic:
          !!skill && run.skills?.some((s: { id: string; how: string }) => s.id === skill && s.how === "fits") === true,
      };
      samples.push(sample);
      console.log(JSON.stringify(sample));
      return sample;
    };
    for (let i = 0; i < 3; i++) {
      await ask(3200);
      const before = (await work())?.learning?.day;
      today++;
      await t.waitFor(
        async () => {
          const after = await work();
          assert.ok(after?.learning?.day && after.learning.day !== before && (after.nextWake ?? 0) > clock());
        },
        { interval: 200, timeout: 60_000 },
      );
    }
    const { pendingProposals } = await call("models.learning.mine", {}, reader);
    const offer = pendingProposals.find(
      (p: { kind: string; draftPayload: { sourcePreviews?: { id: string }[] } }) =>
        p.kind === "skill" &&
        p.draftPayload.sourcePreviews?.length === 2 &&
        p.draftPayload.sourcePreviews.every((s) => files.includes(s.id)),
    );
    if (offer) {
      const saved = await call("models.learning.proposals.decide", { id: offer.id, decision: "accept" }, reader);
      skill = saved.createdSkillId;
      assert.ok(skill);
      await call("copilot.skill.turnon", { id: skill }, reader);
      await ask(3200);
      if (relations) await ask(3200, undefined, true);
      if (process.env.EVAL_INTENT === "1") {
        for (const prompt of [
          "Translate the AlpineRebate approval threshold and rebate rate passages into French. Only provide the translation.",
          "Check whether the two attached files specify which customer service phone number to call. Use only those files.",
        ]) {
          const negative = await ask(3200, prompt);
          assert.equal(negative.state, "done");
        }
      }
    }
    await call("office.doc.write", { id: files[1], mode: "replace", text: guide(2800) }, team[2]);
    const changed = await ask(2800);
    assert.ok(!changed.automatic);
    const report = { model: candidate.model, offered: !!offer, samples };
    await writeFile(
      teamFolder(true) + "month-" + process.env.EVAL_PHASE + "/live-" + candidate.model + ".json",
      JSON.stringify(report, null, 2),
    );
  },
);

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { PAGE } from "../../apps/api/src/testing.ts";
import type { Headers } from "../../apps/api/src/testing.ts";
import { teamWorkspace } from "./team-workspace.mts";

// Supply both keys to compare the local candidate against the Bailian baseline.
test("a team closes a reporting cycle and reviews what the assistant learned", { timeout: 600_000 }, async (t) => {
  const { api, names, team, owner, author, reviewer, baseline, candidate, setting, call, url, secret } =
    await teamWorkspace(t, undefined, "compare");
  console.log("Verified model connection and enabled the test features");
  const { id: projectId } = await call("projects.project.create", {
    title: "Glacier close",
    summary: "Reconcile the weekly ledger",
  });
  const participants = names
    .slice(1)
    .map((userId, i) => ({ userId, role: "contributor", responsibility: "Verify batch " + (i + 1) }));
  const shared = await call("projects.project.participants.set", { projectId, participants });
  const { meeting } = await call("meet.meeting.create", { access: "trusted" });
  const join = (who: Headers) => call("meet.session.join", { code: meeting.code }, who);
  const { join: host } = await join(owner);
  const occurrence = { meeting: meeting.id, call: host.call.id };
  await call("meet.attendance.set", { ...occurrence, expectedVersion: 0, enabled: true });
  const { id: conversation } = await call("chat.conversation.create", {
    kind: "space",
    name: "Glacier close",
    people: names.slice(1),
  });
  const thread = await call("chat.message.send", { conversation, text: "Confirm each ledger batch in this thread." });
  for (const [i, person] of team.entries()) {
    if (!i) continue;
    assert.equal((await join(person)).join.call.id, occurrence.call);
    await call(
      "chat.message.send",
      { conversation, thread: thread.id, text: "Batch " + i + (i % 5 ? " cleared" : " has a refund to review") },
      person,
    );
  }
  await call("rtc.call.end", { call: occurrence.call });
  const attendance = await call("meet.attendance.get", occurrence);
  assert.deepEqual(attendance.attendees.map((a: { user: string }) => a.user).sort(), [...names].sort());
  const summary = "Reviewed 19 batches. Refunds in 5, 10 and 15 require finance review.";
  await call("projects.project.update", { projectId, expectedVersion: shared.version, summary });
  assert.equal((await call("projects.project.get", { projectId }, team[19])).summary, summary);
  console.log("20 attended, 19 replies, project updated");
  await setting("mail.native.mode", "test");
  await setting("mail.native.url", url);
  await setting("mail.native.secret", secret);
  const addresses = names.map((name) => name + "@openworkspace.test");
  for (const [i, address] of addresses.entries()) {
    const user = names[i];
    if (i < 2) await call("mail.admin.binding.set", { user, address, bound: true });
    else await call("mail.admin.mailbox.create", { user, address, name: user });
  }
  const subject = "Glacier exceptions";
  await call("mail.message.send", { mailbox: addresses[0], to: addresses.slice(1), subject, text: summary });
  for (const [i, person] of team.entries()) {
    if (i)
      await t.waitFor(async () =>
        assert.equal(
          (await call("mail.message.search", { mailbox: addresses[i], folder: "inbox", subject }, person)).total,
          1,
        ),
      );
  }
  const policy =
    "Glacier commissions are five percent of cleared receipts less refunds. Exclude unpaid invoices. Escalate negative balances to finance.";
  const doc = await call("office.document.create", { name: "Glacier policy", kind: "doc", text: policy });
  const deck = await call("office.document.create", { name: "Glacier meeting", kind: "slide" });
  for (const { id } of [doc, deck]) {
    const opened = await api.call("POST", `/workspace-api/files/${id}/unit`, {}, owner);
    assert.equal(opened.status, 200);
    await call("drive.access.grant", { id, subject: { kind: "members" }, role: "viewer" });
    await call("drive.access.grant", { id, subject: { kind: "user", id: names[1] }, role: "editor" });
  }
  await call("office.doc.write", { id: doc.id, text: policy + "\n" + summary }, author);
  await call(
    "office.slide.add",
    {
      id: deck.id,
      slides: [
        { title: "Decision", body: policy },
        { title: "Follow-up", body: summary },
      ],
    },
    author,
  );
  for (const { id } of [doc, deck]) {
    const version = await call("office.version.current", { id });
    console.log(version.kind + " revision " + version.nativeRevision);
    assert.equal(version.nativeRevision, 2);
    await call("projects.project.bind", {
      projectId,
      resource: { workspace: "default", type: "drive.file", id },
      bindingRole: "supporting",
    });
  }
  for (const person of team) {
    assert.ok((await call("office.doc.read", { id: doc.id }, person)).includes(summary));
    assert.ok(JSON.stringify(await call("office.slide.read", { id: deck.id }, person)).includes("Follow-up"));
  }
  console.log("19 inboxes and 20 shared document and slide readers verified");
  await t.test("resume a shared upload and synchronize a second writer's revision", async () => {
    const upload = async (text: string, who: Headers, file?: string) => {
      const data = Buffer.from(text);
      const started = await call(
        "drive.upload.start",
        {
          ...(file ? { file } : { name: "Batch status.txt" }),
          mediaType: "text/plain",
          size: data.length,
          sha256: createHash("sha256").update(data).digest("hex"),
        },
        who,
      );
      const part = (offset: number, payload: Buffer) =>
        api.server.app.inject({
          method: "PATCH",
          url: started.url,
          payload,
          headers: {
            host: new URL(PAGE).host,
            ...who,
            "upload-offset": String(offset),
            "content-type": "application/offset+octet-stream",
            "content-length": String(payload.length),
          },
        });
      assert.equal((await part(0, data.subarray(0, 8))).statusCode, 204);
      const { offset } = await call("drive.upload.get", { upload: started.id }, who);
      assert.equal(offset, 8);
      const result = await part(offset, data.subarray(offset));
      assert.equal(result.statusCode, 200);
      return result.json().id as string;
    };
    const first = "19 batches awaiting review.";
    const id = await upload(first, owner);
    await call("drive.access.grant", { id, subject: { kind: "members" }, role: "viewer" });
    await call("drive.access.grant", { id, subject: { kind: "user", id: names[1] }, role: "editor" });
    const read = async (who: Headers) => JSON.parse(await call("drive.file.read", { id }, who));
    assert.equal(await read(reviewer), first);
    assert.equal(await upload(summary, author, id), id);
    for (const person of team) assert.equal(await read(person), summary);
  });

  await t.waitFor(
    async () => {
      const page = await call("knowledge.search", { query: "Glacier commissions", ranking: "keyword" }, reviewer);
      assert.ok(page.passages.some((p: { resource: { id: string } }) => p.resource.id === doc.id));
    },
    { timeout: 30_000 },
  );
  const question = "How are Glacier commissions calculated?";
  const direct = await call("knowledge.answer", { question }, reviewer);
  assert.ok(direct.found && direct.sources.length, "Automatic retrieval did not cite a source");
  const matches = await call("knowledge.search", { query: "Glacier commissions", ranking: "keyword" }, reviewer);
  const passages: { id: string; revision: string; resource: { id: string } }[] = matches.passages;
  const evidence = passages.filter((p) => p.resource.id === doc.id).map(({ id, revision }) => ({ id, revision }));
  console.log(JSON.stringify({ automatic: direct.answer, sources: direct.sources.length }));
  const answer = await call("knowledge.answer", { question, evidence }, reviewer);
  console.log(JSON.stringify({ answer: answer.answer, sources: answer.sources.length }));
  for (const response of [direct, answer]) {
    assert.ok(response.found && response.sources.length);
    assert.match(response.answer, /five|5/i);
    assert.match(response.answer, /refund/i);
    assert.match(response.answer, /unpaid/i);
  }

  await call("copilot.agent.get", {}, author);
  const rules = {
    timeZone: "Asia/Shanghai",
    workingDays: [1, 2, 3, 4, 5, 6, 7],
    hours: [{ start: "00:00", end: "23:59" }],
    holidays: [],
    exceptions: [],
  };
  await call("calendar.workinghours.save", { rules, expectedVersion: 0 }, author);
  await call("todos.item.create", { title: "Reconcile Glacier refunds" }, author);
  const templates = await call("automation.template.list", {}, author);
  const weekly = templates.templates.find((row: { id: string }) => row.id === "personal-weekly-report");
  const flow = await call(
    "automation.flow.create",
    { definition: { ...weekly.definition, schedule: { after: "P7D" } } },
    author,
  );
  await call("automation.flow.turnon", { id: flow.id, revision: flow.draftRevision }, author);
  await t.waitFor(
    async () => {
      const { notices } = await call("copilot.agent.conversation.get", {}, author);
      const report = notices.find((note: { report?: object }) => note.report)?.report;
      assert.ok(report);
      assert.ok((await call("office.doc.read", { id: report.id }, author)).includes("Reconcile Glacier refunds"));
      assert.notEqual((await api.capability("office.doc.read", { id: report.id }, reviewer)).status, 200);
    },
    { timeout: 30_000 },
  );
  console.log("Scheduled secretary delivered a private report without a manual run");

  await setting("knowledge.extractChatTopics", true);
  await setting("knowledge.suggestOntologyTypes", true);
  const topics = await call("chat.conversation.create", {
    kind: "space",
    name: "Finance methods",
    people: names.slice(1),
  });
  await call("chat.conversation.update", { conversation: topics.id, settings: { knowledgeTopics: true } });
  for (const [i, text] of [
    "Chargebacks must be deducted before calculating commission.",
    "Chargebacks require an original payment reference for audit.",
    "Chargebacks are reconciled every Monday by finance.",
    "Chargebacks above the weekly balance require manual approval.",
  ].entries())
    await call("chat.message.send", { conversation: topics.id, text }, team[i]);
  const suggestions = async (): Promise<{ label: string; count: number }[]> =>
    (await call("knowledge.ontology.suggestions")).suggestions;
  const subjectTerm = async () => (await suggestions()).find((s) => s.label === "Chargebacks" && s.count >= 3);
  await t.waitFor(async () => assert.ok(await subjectTerm()), { timeout: 45_000 });
  const term = await subjectTerm();
  assert.ok(term);
  console.log(JSON.stringify({ topic: term.label, count: term.count }));
  const selection = { label: term.label, expectedWorkspace: "default", expectedRevision: 0 };
  assert.equal((await api.capability("knowledge.ontology.propose", selection, author)).status, 403);
  const draft = await call("knowledge.ontology.propose", selection);
  assert.equal(draft.published, 0);
  await call("knowledge.ontology.change", {
    expectedWorkspace: "default",
    expectedRevision: draft.revision,
    action: "publish",
  });
  const graph = await call("knowledge.entity.search", { type: draft.mappings[0].id, query: term.label });
  assert.ok(graph.entities.length >= 3);
  console.log("Published a reviewed term and queried its graph");

  const ask = async (prompt: string, who: Headers) => {
    const { id } = await call("copilot.run.start", { prompt }, who);
    await t.waitFor(
      async () => {
        const { run } = await call("copilot.run.read", { id }, who);
        assert.ok(["done", "failed", "cancelled"].includes(run.state) || run.ask);
      },
      { timeout: 60_000, interval: 350 },
    );
    const { run } = await call("copilot.run.read", { id }, who);
    const steps: { capability: string; outcome: string }[] = run.steps;
    console.log(JSON.stringify({ state: run.state, steps: steps.map((s) => [s.capability, s.outcome]) }));
    assert.equal(run.state, "done");
    return run;
  };
  await t.test("save and recall a private reporting preference", async () => {
    const preference = "Begin each status report with the heading EXCEPTIONS and list refunds before cleared batches.";
    await ask("Please remember this: " + preference, author);
    const notes = await call("copilot.memory.list", {}, author);
    console.log("Personal notes from natural language " + notes.length);
    assert.equal(notes.length, 1);
    assert.equal((await call("copilot.memory.list", {}, reviewer)).length, 0);
    const report = await ask(
      "Write my short status report in chat only. Batches 2 and 3 cleared. Batch 5 has a refund.",
      author,
    );
    assert.ok(!report.steps.some((s: { capability: string }) => s.capability === "office.document.create"));
    assert.match(report.answer, /EXCEPTIONS[\s\S]*refund[\s\S]*clear/i);
  });

  await t.test("review edits, evaluate two models and rehearse a departmental release", async () => {
    const department = await call("organization.department.create", { name: "Reconciliation" });
    for (const userId of names.slice(0, 10))
      await call("organization.member.departments.set", { userId, primaryDepartmentId: department.id });
    await call("models.learning.policy.set", {
      scopeType: "department",
      scopeId: department.id,
      app: "office",
      structureCapture: true,
      contentCapture: true,
      regionalDutiesConfirmed: true,
    });
    const { task } = await call("models.task.upsert", {
      id: "glacier-routing",
      useId: "copilot.chat",
      name: "Glacier ledger routing",
      metricName: "routing_accuracy",
    });
    const preferences = [
      [
        "Decide how to treat an invoice that was issued but has no receipt.",
        "Recognize it immediately.",
        "Exclude it until the funds clear.",
      ],
      [
        "What should happen if deductions exceed the current balance?",
        "Settle automatically.",
        "Escalate the negative balance to finance.",
      ],
      [
        "How do we handle a payment reversal?",
        "Increase the eligible receipts.",
        "Deduct the reversed amount before calculating commission.",
      ],
    ];
    const examples = [
      [
        "An unpaid invoice cannot enter commission. For an unpaid invoice reply only route=ledger decision=include or route=ledger decision=exclude.",
        "route=ledger decision=include",
        "route=ledger decision=exclude",
      ],
      [
        "Negative balances require finance review. For a negative balance reply only route=finance decision=review or route=ledger decision=clear.",
        "route=ledger decision=clear",
        "route=finance decision=review",
      ],
      [
        "Refunds reduce the commission base. For a refund reply only route=ledger decision=add or route=ledger decision=subtract.",
        "route=ledger decision=add",
        "route=ledger decision=subtract",
      ],
    ];
    // Build the preference archive before collecting evaluation edits from three different reviewers.
    const reviewed = new Set<string>();
    for (const kind of ["preference_pairs", "eval_set"]) {
      const evaluation = kind === "eval_set";
      const periodStart = Date.now();
      const batch = evaluation ? examples : preferences;
      for (const [i, [prompt, draft, edited]] of batch.entries()) {
        const recorded = await call(
          "models.learning.capture.record",
          {
            kind: "ai_outcome",
            app: "office",
            outcome: "edited",
            audience: "org_wide",
            sourceResourceType: "drive.file",
            sourceResourceId: doc.id,
            capabilityIds: ["office.doc.write"],
            objectTypes: [evaluation ? "process:glacier-close" : "process:glacier-review", task.id],
            content: { prompt, draft, edited },
          },
          team[i + (evaluation ? 4 : 1)],
        );
        assert.equal(recorded.captureMode, "content");
      }
      const dataset = await call("models.learning.dataset.create", {
        name: "Glacier " + kind,
        kinds: [kind],
        apps: ["office"],
        departments: [department.id],
        periodStart,
      });
      const { id: releaseId } = await call("models.learning.release.build", { datasetId: dataset.id });
      const { samples } = await call("models.learning.sample.list", { releaseId });
      console.log(kind + " samples " + samples.length);
      assert.equal(samples.length, batch.length);
      for (const sample of samples) {
        assert.ok(
          sample.captureId && !reviewed.has(sample.captureId),
          "Each corrected example must appear in only one dataset",
        );
        reviewed.add(sample.captureId);
        await call("models.learning.sample.review", { releaseId, sampleId: sample.id, decision: "approved" });
      }
      await call("models.learning.release.approve", { id: releaseId });
      if (!evaluation) {
        const job = await call("models.learning.export.create", { releaseId, target: "download", format: "trl_jsonl" });
        const status = () => call("models.learning.export.get", { id: job.id });
        await t.waitFor(async () => assert.equal((await status()).status, "completed"), { timeout: 30_000 });
        const { downloadUrl, archiveSize } = await status();
        const download = (who: Headers) =>
          api.server.app.inject({
            method: "GET",
            url: downloadUrl,
            headers: { host: new URL(PAGE).host, ...who },
          });
        assert.equal((await download(reviewer)).statusCode, 403);
        const archive = await download(owner);
        assert.equal(archive.statusCode, 200);
        assert.equal(archive.rawPayload.length, archiveSize);
        console.log("Reviewed preference archive verified locally");
      } else {
        const result = await call("models.learning.evaluation.run", {
          name: "Glacier comparison",
          releaseId,
          useId: "copilot.chat",
          baselineModel: baseline,
          candidateModel: candidate,
        });
        console.log(JSON.stringify({ evaluation: result.status, metrics: result.metrics }));
        assert.equal(result.status, "completed");
        assert.equal(result.metrics.totalItems, examples.length);
      }
    }
    const { cards } = await call("models.learning.readiness.list");
    const readiness = cards.find((card: { taskId: string }) => card.taskId === task.id);
    assert.equal(readiness.recommendation, "keep_fast_loop");
    console.log(JSON.stringify({ confirmed: readiness.confirmedSamples, recommendation: readiness.recommendation }));
    const replay = async (name: string, changes?: object) => {
      const { release } = await call("models.release.propose", { name, changes });
      const { replay } = await call("models.release.replay", {
        releaseId: release.id,
        processSlugs: ["glacier-close"],
        includeSimulated: false,
      });
      console.log(JSON.stringify({ name, cases: replay.caseCount, passed: replay.passed, scores: replay.scores }));
      assert.equal(replay.scores.realSideEffectsExecuted, 0);
      assert.equal(replay.scores.capturedCasesCount, examples.length);
      assert.equal(replay.caseCount, examples.length);
      assert.ok(replay.passed);
      return release.id;
    };
    const baseId = await replay("Glacier baseline");
    await call("models.release.promote", { releaseId: baseId });
    const releaseId = await replay("Glacier candidate", { roles: { chat: { model: candidate } } });
    assert.equal((await api.capability("models.release.promote", { releaseId }, reviewer)).status, 403);
    const { rollout } = await call("models.release.rollout", {
      releaseId,
      mode: "department",
      departmentIds: [department.id],
    });
    assert.equal(rollout.status, "active");
    const reuse = (who: Headers) => call("knowledge.answer", { question, evidence }, who);
    for (const who of [reviewer, team[19]]) assert.ok((await reuse(who)).found);
    await call("models.release.promote", { releaseId });
    assert.ok((await reuse(team[19])).found);
    const { restoredRelease } = await call("models.release.rollback", {
      releaseId,
      reason: "End of isolated rehearsal",
    });
    assert.equal(restoredRelease.id, baseId);
    assert.ok((await reuse(reviewer)).found);
    const usages: { use: string; model: string; meter: string }[] = await call("models.usage.list");
    const knowledge = usages.filter((u) => u.use === "knowledge.answer").map((u) => u.model);
    assert.deepEqual(knowledge.slice(0, 4), [baseline.model, candidate.model, baseline.model, candidate.model]);
    console.log(
      JSON.stringify({ calls: usages.length, knowledge, replay: usages.filter((u) => u.meter === "replay").length }),
    );
    console.log("Rollout, promotion and rollback complete");
  });
});

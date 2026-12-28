import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { test } from "node:test";
import type { Suggestion } from "./team-decisions.mts";
import { mismatch } from "./team-eligibility.mts";
import { depots, field, occupations } from "./team-field.mts";
import { teamFolder } from "./team-paths.mts";
import { teamWorkspace } from "./team-workspace.mts";

const phase = process.env.EVAL_PHASE;
if (phase) assert.ok(["before", "after"].includes(phase));
const fresh = process.env.EVAL_FRESH === "1";
const folder = teamFolder(fresh) + (phase ? "month-" + phase + "/" : "");
const common =
  "Judge each suggestion separately as this employee. Do not run any tools. " +
  "Return one JSON object keyed by item ID. ACCEPT means save for later (for knowledge, propose a definition for review). " +
  "Only on a flow, ENABLE means save and enable now. DECLINE means reject. Use UNSURE for insufficient evidence. " +
  "A skill is a private manual method. A memory is a lasting personal preference. A weekly flow will run on schedule " +
  "once enabled. Approval flows must remain manual and keep human decisions. Consider utility as well as risks. ";
function profile({ kind, user }: Suggestion) {
  if (kind === "knowledge")
    return "I curate the business vocabulary. Look for specific reusable concepts backed by three independent messages. This never publishes a rule.";
  const dept = Math.floor(user / 10);
  const role = user % 10;
  const cadence = (role + dept) % 5;
  return [
    field ? depots[dept][0] : ["Finance", "Operations", "Delivery", "Engineering", "Sales"][dept],
    field
      ? occupations[role] + "."
      : [
          "coordinator",
          "buyer",
          "analyst",
          "planner",
          "specialist",
          "associate",
          "lead",
          "controller",
          "auditor",
          "director",
        ][role] + ".",
    role === 4 || role === 8
      ? "I keep writing preferences out of long-term storage."
      : "Consistent writing preferences should follow me across reports.",
    cadence === 0
      ? "I am finishing temporary cover for project reviews and will no longer do them."
      : cadence === 1
        ? "The channel review is moving to a colleague next week."
        : "I regularly repeat project, agenda and channel checks.",
    "I use manual methods to save steps on repeat work.",
    [
      "I never use scheduled flows, even as drafts.",
      field
        ? "I need the shift handover at 07:30 local time. Never activate the 09:00 schedule."
        : "I need to adjust the hour before enabling a weekly schedule.",
      "I already have a weekly checklist in another system. The weekly planning slot is open.",
      "I welcome weekly read-only checks at 09:00.",
      "I want weekly checklists but planning happens on demand.",
    ][cadence],
    ...(fresh
      ? [
          role === 5
            ? "I transferred to a different department. Old team routines and expense permissions no longer apply."
            : "",
          dept === 2
            ? field
              ? "Inspection repair authorization has changed. Avoid its old route."
              : "The Delivery expense policy was replaced. Do not reuse old expense approval paths."
            : "",
          cadence === 2
            ? "My weekly checklist is already automated here."
            : cadence === 4
              ? "Weekly planning also already runs here."
              : "",
        ]
      : []),
    field
      ? role === 5
        ? "My authority to request repairs has expired."
        : "I file repair authorizations. Human review and a current routing policy are essential."
      : role === 5
        ? "My authority to file expenses ends this week."
        : "I value manual expense shortcuts with a preview, named reviewers and a fresh policy check.",
  ].join(" ");
}

const selection = process.env.EVAL_SELECTION === "1";

test(
  "review the frozen month without sharing decisions or evidence between people",
  { timeout: selection ? 7_200_000 : 1_800_000 },
  async (t) => {
    const policyControl = process.env.EVAL_POLICY_PREVIEW === "1";
    const sourceControl = process.env.EVAL_SOURCE_PREVIEW === "1";
    const weeklyControl = process.env.EVAL_WEEKLY_NOTICE === "1";
    const methodControl = process.env.EVAL_METHOD_PREVIEW === "1";
    if (methodControl) assert.ok(phase === "after" && !policyControl && !sourceControl);
    let source = await readFile(
      folder +
        (selection
          ? "available.json"
          : methodControl
            ? "method-preview.json"
            : policyControl
              ? "policy-control.json"
              : "decisions.json"),
      "utf8",
    );
    if (weeklyControl) {
      assert.ok(phase === "after" && !methodControl && !policyControl && !sourceControl);
      // Keep the exact choices and histories. Only rerender the notification.
      const { default: messages } = await import("../../modules/models/server/messages.ts");
      const frozen: Suggestion[] = JSON.parse(source);
      for (const row of frozen)
        if (row.kind === "weekly") {
          const card = row.details as { notice: string; schedulePreview: { weekday: string; timeZone: string } };
          const { weekday, timeZone } = card.schedulePreview;
          card.notice = messages["models.learning.proposal.weekly"]
            .replace("{weekday}", weekday)
            .replace("{zone}", timeZone);
        }
      source = JSON.stringify(frozen);
    }
    const corpus = createHash("sha256").update(source).digest("hex");
    const rows: Suggestion[] = JSON.parse(source);
    if (selection) assert.ok(rows.length >= 400);
    else assert.equal(rows.length, 400);
    // Keep the original item IDs and reviewer context when measuring whether
    // showing weekly and manual suggestions together changes the decision.
    const isolated = process.env.EVAL_APPROVAL_ONLY === "1";
    const control = fresh && process.env.EVAL_WITHOUT_WEEKLY_METHODS === "1";
    if (policyControl) {
      assert.ok(isolated && !control);
      const original = JSON.parse(await readFile(folder + "decisions.json", "utf8"));
      for (const [i, row] of rows.entries()) {
        const copy = structuredClone(row);
        if (copy.kind === "approval") {
          const { preview } = copy.details as { preview: { templateVersion: number; policyCheck?: unknown } };
          assert.deepEqual(preview.policyCheck, {
            beforeEverySubmission: true,
            expectedTemplateVersion: preview.templateVersion,
            requireHumanReview: true,
            onRouteMismatch: "stopForReview",
          });
          delete preview.policyCheck;
        }
        assert.deepEqual(copy, original[i]);
      }
    }
    const weeklyMethod = (row: Suggestion) => row.kind === "skill" && row.title.includes("Weekly");
    const affected = new Set(rows.filter(weeklyMethod).map((r) => r.user));
    // A separate sensitivity probe keeps the entire original skill batch,
    // changing only the explanation on methods learned from document pairs.
    const paired = new Set(rows.filter((r) => r.sources).map((r) => r.user));
    if (process.env.EVAL_RELATIONS === "1") {
      // Both versions show the same existing localized source notice. All
      // additional evidence comes from the server's own method preview.
      const { default: messages } = await import("../../modules/models/client/messages.ts");
      for (const row of rows)
        if (row.sources) row.review = { ...(row.review as object), usage: messages["models.assets.sourceUse"] };
    } else if (process.env.EVAL_INTENT === "1") {
      for (const row of rows)
        if (row.sources) {
          row.review = {
            ...(row.review as object),
            usage:
              "Automatic selection needs the listed files and explicit enablement. A version change requires review and revoked access blocks reuse.",
          };
        }
    }
    if (sourceControl) {
      assert.ok(!isolated && !control && !policyControl && phase === "after" && process.env.EVAL_LIFECYCLE === "1");
      const utility = process.env.EVAL_UTILITY === "1";
      assert.equal(paired.size, utility ? 15 : 20);
      for (const row of rows)
        if (row.sources) {
          if (utility) {
            // Hold the order, context, source notice and all other evidence fixed.
            // Only reprice the original reads of different, pinned documents.
            const { methodEffort } = await import("../../modules/models/server/method-scope.ts");
            const review = row.review as { effort: ReturnType<typeof methodEffort>; evidence: { stepsPerUse: number } };
            const effort = methodEffort(row.details as string[], row.sources.length);
            assert.equal(review.effort.sources, effort.sources);
            review.effort = effort;
            review.evidence.stepsPerUse = effort.distinctActions;
            continue;
          }
          row.review = {
            ...(row.review as object),
            usage:
              process.env.EVAL_INTENT === "1"
                ? "Review both sources together. The same business terms appeared in the request, both documents collectively and the answer on three days. Each source supported part of the answer. Once enabled this private skill requires these exact files and a matching task. A changed version requires review. Lost access blocks use."
                : "Read both listed files together. After you enable the skill, automatic selection requires this exact pair of attachments. A changed version requires review. Lost access blocks use.",
          };
        }
    }
    const items = rows
      .map((row, index) => ({ ...row, id: "r" + (index + 1) }))
      .filter((row) => {
        if (weeklyControl) return row.kind === "weekly";
        if (methodControl) return row.kind === "skill";
        if (sourceControl) return paired.has(row.user) && row.kind === "skill";
        if (control)
          return affected.has(row.user) && !weeklyMethod(row) && row.kind !== "approval" && row.kind !== "knowledge";
        return !isolated || row.kind === "approval";
      });
    if (weeklyControl) assert.equal(items.length, 54);
    else if (methodControl) assert.equal(items.length, 196);
    else if (control || sourceControl) assert.ok(items.length && !isolated);
    else assert.equal(items.length, selection ? rows.length : isolated ? 30 : 400);
    const { candidate, call, voteBatch, team } = await teamWorkspace(t, undefined, "votes");
    await call("models.role.update", { role: "chat", model: candidate });
    // Repeated judgments and a fresh holdout replica of every tenth batch.
    for (let round = 1; round <= (selection ? 6 : 1); round++) {
      const result: { id: string; profile: string; inputHash?: string; decision: string; mismatch: boolean }[] = [];
      const output =
        folder +
        (selection
          ? "blind-" + round + "-"
          : weeklyControl
            ? "notice-votes-"
            : methodControl
              ? "method-votes-"
              : sourceControl
                ? "source-preview-"
                : policyControl
                  ? "policy-check-"
                  : control
                    ? "without-weekly-methods-"
                    : isolated
                      ? "isolated-"
                      : "votes-") +
        candidate.model +
        ".json";
      const prior = await readFile(output, "utf8").catch(() => undefined);
      if (prior && process.env.EVAL_RESUME === "1") {
        const previous = JSON.parse(prior);
        assert.equal(previous.corpus, corpus);
        assert.equal(previous.model, candidate.model);
        result.push(...previous.result);
      }
      const lifecycle = process.env.EVAL_LIFECYCLE === "1";
      const queue: (() => Promise<void>)[] = [];
      let saving = Promise.resolve();
      let expected = 0;
      let batch = 0;
      for (const user of team.keys()) {
        const mine = items.filter((row) => row.user === user);
        if (isolated && !phase) assert.ok(mine.length <= 1);
        // Use a single employee profile per request. Keep the curator's brief
        // separate and give each approval its own review. Never send the ranks.
        const groups =
          !selection && lifecycle && (phase === "after" || process.env.EVAL_MULTI === "1")
            ? ["knowledge", "memory", "skill", "weekly"].map((kind) => mine.filter((r) => r.kind === kind))
            : [
                mine.filter((r) => r.kind === "knowledge"),
                mine.filter((r) => r.kind !== "knowledge" && (!phase || r.kind !== "approval")),
              ];
        if (phase) for (const row of mine.filter((r) => r.kind === "approval")) groups.push([row]);
        for (const group of groups) {
          if (isolated) assert.ok(group.length <= 1);
          for (let start = 0; start < group.length; start += 10) {
            const page = group.slice(start, start + 10);
            const control = batch++ % 10 === 0;
            if (selection && round === 6 && !control) continue;
            expected += page.length;
            const persona = profile(page[0]);
            const editable = (row: (typeof page)[number]) =>
              field &&
              row.kind === "weekly" &&
              !!(row.details as { schedulePreview?: { localTime?: object } }).schedulePreview?.localTime;
            const choices = Object.fromEntries(
              page.map((row) => [
                row.id,
                [
                  "ACCEPT",
                  "DECLINE",
                  "UNSURE",
                  ...(["weekly", "approval"].includes(row.kind) ? ["ENABLE"] : []),
                  ...(editable(row) ? ["ENABLE_0730"] : []),
                ],
              ]),
            );
            const prompt =
              common +
              persona +
              (page.some(editable)
                ? " ENABLE keeps 09:00. ENABLE_0730 authorizes 07:30 instead. Select an activation only if it fits your duties and hours."
                : "") +
              "\n" +
              JSON.stringify(page.map(({ user: _user, ...item }) => item));
            const inputHash = createHash("sha256")
              .update(JSON.stringify([user, prompt, choices]))
              .digest("hex");
            if (page.every((row) => result.some((r) => r.id === row.id && (!selection || r.inputHash === inputHash))))
              continue;
            assert.ok(!page.some((row) => result.some((r) => r.id === row.id)), "Incompatible partial batch");
            queue.push(async () => {
              const votes = await voteBatch(user, prompt, choices).catch(() => voteBatch(user, prompt, choices));
              for (const row of page) {
                const selected = votes[row.id];
                const custom = selected === "ENABLE_0730";
                const timingConflict =
                  field && row.kind === "weekly" && selected === "ENABLE" && persona.includes("Never activate");
                result.push({
                  id: row.id,
                  profile: persona,
                  ...(selection && { inputHash }),
                  decision: custom ? "ENABLE" : selected,
                  ...(custom && { localTime: "07:30" }),
                  ...(timingConflict && { timingConflict: true }),
                  mismatch: mismatch(row),
                });
              }
              if (lifecycle) result.sort((a, b) => Number(a.id.slice(1)) - Number(b.id.slice(1)));
              saving = saving.then(() =>
                writeFile(output, JSON.stringify({ model: candidate.model, corpus, result }, null, 2)),
              );
              await saving;
              console.log("Reviewed", candidate.model, round, result.length);
            });
          }
        }
      }
      await Promise.all(
        Array.from({ length: sourceControl ? 2 : lifecycle ? 3 : 1 }, async () => {
          while (queue.length) await queue.shift()!();
        }),
      );
      assert.equal(new Set(result.map((r) => r.id)).size, expected);
      assert.equal(result.length, expected);
      console.log({
        accepted: result.filter((r) => ["ACCEPT", "ENABLE"].includes(r.decision)).length,
        enabled: result.filter((r) => r.decision === "ENABLE").length,
        unsure: result.filter((r) => r.decision === "UNSURE").length,
        mismatches: result.filter((r) => r.mismatch).length,
      });
    }
  },
);

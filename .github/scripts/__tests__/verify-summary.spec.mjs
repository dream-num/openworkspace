import assert from "node:assert/strict";
import { test } from "node:test";
import { browserFailures, failedChecks, renderSummary, unitFailures } from "../verify-summary.mjs";

const passed = { result: "success" };
const skipped = { result: "skipped" };
const failed = { result: "failure" };
const ready = {
  changes: { ...passed, outputs: { required: "true" } },
  docs: passed,
  check: passed,
  e2e: passed,
  image: passed,
};
const context = { url: "https://example.invalid/actions/runs/10", attempt: 2, sha: "abc123", jobs: [] };

test("a failed leaf replaces only its own downstream gate, even when the jobs API is unavailable", () => {
  const needs = {
    ...ready,
    unit: failed,
    check: failed,
    "e2e-build": failed,
    "e2e-shard": skipped,
    e2e: failed,
    image: failed,
  };
  assert.deepEqual(failedChecks(needs).toSorted(), ["e2e-build", "image", "unit"]);
  const summary = renderSummary({ ...context, needs });
  assert.match(summary, /Failed/);
  assert.match(summary, /unit.*did not pass/);
  assert.match(summary, /runs\/10\/attempts\/2/);
  assert.doesNotMatch(summary, /`check`|`e2e`/);
});

test("planned skips are distinct from cancelled work or a missing required result", () => {
  assert.deepEqual(failedChecks({ ...ready, unit: skipped, "build-image": skipped }), []);
  assert.deepEqual(failedChecks({ ...ready, docs: skipped }), ["docs"]);
  assert.deepEqual(failedChecks({ ...ready, docs: skipped }, true), []);
  assert.deepEqual(failedChecks({ ...ready, check: skipped }), ["check"]);
  assert.deepEqual(failedChecks({ ...ready, unit: { result: "cancelled" }, check: failed }), ["unit"]);
  assert.deepEqual(
    failedChecks({ ...ready, changes: { ...passed, outputs: { required: "false" } }, image: skipped, e2e: skipped }),
    [],
  );
});

test("Node output keeps location and test names but drops terminal formatting and assertion values", () => {
  const log = [
    "2026-01-01T01:02:03.123Z test at modules/chat/__tests__/section.spec.ts:17:9",
    "2026-01-01T01:02:03.124Z \u001b[31m✖ reorders `a` (1.5ms)\u001b[0m",
    "2026-01-01T01:02:03.125Z   AssertionError [ERR_ASSERTION]: sensitive-value",
    "test at unsafe;command.ts:7:8",
    "✖ not a valid file",
  ].join("\n");
  const cases = unitFailures(log);
  assert.equal(cases.length, 1);
  const summary = renderSummary({
    ...context,
    needs: { ...ready, check: failed, unit: failed },
    jobs: [
      { id: 18, name: "unit (2)", conclusion: "failure", cases },
      { id: 19, name: "check", conclusion: "failure" },
    ],
  });
  assert.match(summary, /reorders/);
  assert.match(summary, /AssertionError/);
  assert.match(summary, /node --test \.\/modules\/chat\/__tests__\/section.spec.ts/);
  assert.match(summary, /job\/18/);
  assert.doesNotMatch(summary, /job\/19|sensitive-value|`a`|unsafe/);
});

test("Playwright's final outcome overrides retry annotations and preserves cases sharing a location", () => {
  const first = "[chrome] › tests/mail.spec.ts:22:1 › saves, reopens";
  const retry = "[chrome] › tests/mail.spec.ts:22:1 › sends";
  const cases = browserFailures([
    { title: first.split(",")[0], message: "  1) " + first + "\n Error: expect(locator).toHaveText(expected) failed" },
    { title: retry, message: "  2) " + retry + "\n TimeoutError: details" },
    {
      title: "🎭 Playwright Run Summary",
      message: ["  1 failed", "    " + first, "  1 flaky", "    " + retry, "  2 skipped", "  3 passed"].join("\n"),
    },
  ]);
  const job = { id: 88, name: "e2e-shard (1, local)", conclusion: "failure", report: 31, cases };
  const text = renderSummary({ ...context, needs: { ...ready, e2e: failed, "e2e-shard": failed }, jobs: [job] });
  const [failures, retries] = text.split("### Passed on retry");
  assert.match(failures, /saves, reopens/);
  assert.match(failures, /expect\(locator\).toHaveText/);
  assert.match(failures, /pnpm test:e2e --project=chrome tests\/mail.spec.ts:22/);
  assert.doesNotMatch(failures, /sends/);
  assert.match(retries, /sends/);
  assert.match(retries, /artifacts\/31/);
  const green = renderSummary({
    ...context,
    needs: ready,
    jobs: [{ ...job, conclusion: "success", cases: cases.filter((item) => item.retry) }],
  });
  assert.match(green, /Verify · Passed/);
  assert.match(green, /Passed on retry/);
});

test("infrastructure failures without test records link the exact step and job", () => {
  const jobs = [
    { id: 35, name: "static", conclusion: "failure", steps: [{ name: "Install dependencies", conclusion: "failure" }] },
  ];
  const result = renderSummary({ ...context, needs: { ...ready, check: failed, static: failed }, jobs });
  assert.match(result, /Install dependencies/);
  assert.match(result, /runs\/10\/job\/35/);
});

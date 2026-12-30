import assert from "node:assert/strict";
import { test } from "node:test";
import { besideSeconds, browserSeconds, median, table, timingJobs, unitSeconds } from "../test-times.mjs";

const log = (...entries) => entries.map(([time, text]) => `2026-01-01T00:${time}.0000000Z ${text}`).join("\n") + "\n";

test("a unit shard's log gives the seconds printed for each file", () => {
  assert.deepEqual(
    [
      ...unitSeconds(
        log(
          ["00:01", "✔ a test (12.5ms)"],
          ["00:02", "File duration (ms) apps/api/src/a.test.ts 61500.25"],
          ["00:03", "File duration (ms) modules/mail/server/b.test.ts 300"],
        ),
      ),
    ],
    [
      ["apps/api/src/a.test.ts", 61.50025],
      ["modules/mail/server/b.test.ts", 0.3],
    ],
  );
});

test("a browser file counts its retries and the servers it starts, and only in the shard's own step", () => {
  const seconds = browserSeconds(
    "\uFEFF" +
      log(
        ["00:00", "##[group]Run node .github/scripts/test-shards.mjs browser 1 8 list"],
        ["01:00", "Running 4 tests using 1 worker"],
        ["01:05", "  \u001B[32m✓\u001B[39m    1 [chrome] › tests/a.spec.ts:5:1 › opens (4.0s)"],
        // The test took 3 seconds, the server it needed took the other 27.
        ["01:35", "  ✘    2 [chrome] › tests/nested/b.spec.ts:7:3 › saves › twice (3.0s)"],
        ["01:45", "  ✓    3 [chrome] › tests/nested/b.spec.ts:7:3 › saves › twice (retry #1) (3.0s)"],
        ["01:46", "  -    4 [chrome] › tests/a.spec.ts:9:1 › waits for a service"],
        ["02:00", "##[group]Run pnpm test:e2e tests/covers.spec.ts"],
        ["02:10", "Running 1 test using 1 worker"],
        ["02:50", "  ✓    1 [chrome] › tests/a.spec.ts:9:1 › waits for a service (40.0s)"],
      ),
  );
  assert.deepEqual(
    [...seconds],
    [
      ["tests/a.spec.ts", 6],
      ["tests/nested/b.spec.ts", 40],
    ],
  );
});

const step = (name, from, to, conclusion = "success") => ({
  name,
  conclusion,
  started_at: `2026-01-01T00:${from}Z`,
  completed_at: `2026-01-01T00:${to}Z`,
});

test("the time beside a shard is that of the steps after it", () => {
  assert.equal(
    besideSeconds([
      step("Run pnpm install", "00:00", "00:30"),
      step("Unit and API tests, shard 1 of 8", "00:30", "10:30"),
      step("The drill", "10:30", "11:10"),
      step("Another suite", "11:10", "11:10", "skipped"),
      step("Post Run actions/checkout@v4", "11:10", "11:20"),
      step("Complete job", "11:20", "11:21"),
    ]),
    40,
  );
  assert.equal(
    besideSeconds([
      step("Run pnpm install", "00:00", "00:30"),
      step("Browser tests, shard 1 of 10", "00:30", "10:30"),
      step("Cover service", "10:30", "12:00"),
    ]),
    90,
  );
  assert.throws(() => besideSeconds([step("Run pnpm install", "00:00", "00:30")]), /No successful test shard/);
});

test("extra database profiles cannot skew the local timings and incomplete runs cannot replace them", () => {
  const jobs = [
    "unit (2)",
    "e2e-shard (1, local)",
    "e2e-shard (1, postgres)",
    "unit (1)",
    "e2e-shard (1, s3)",
    "e2e-shard (2, local)",
  ].map((name) => ({ name, conclusion: "success" }));
  const list = { jobs, total_count: jobs.length };
  assert.deepEqual(
    timingJobs(list)
      .map((job) => job.name)
      .toSorted(),
    ["e2e-shard (1, local)", "e2e-shard (2, local)", "unit (1)", "unit (2)"],
  );
  assert.throws(() => timingJobs({ ...list, total_count: jobs.length + 1 }), /Incomplete job list/);
  jobs[5].conclusion = "cancelled";
  assert.throws(() => timingJobs(list), /Incomplete shard/);
  jobs[5] = { name: "e2e-shard (3, local)", conclusion: "success" };
  assert.throws(() => timingJobs(list), /full set of browser shards/);
});

test("the table holds the median of what differs from the guess for an unknown file", () => {
  assert.equal(median([9, 1, 5]), 5);
  assert.equal(median([4, 2]), 3);
  const measured = new Map([
    ["tests/long.spec.ts", [100, 300, 120]],
    ["tests/guessed.spec.ts", [20.2]],
    ["modules/mail/server/short.test.ts", [0.1]],
    ["tests/removed.spec.ts", [500]],
  ]);
  const files = [
    "tests/new.spec.ts",
    "tests/long.spec.ts",
    "tests/guessed.spec.ts",
    "modules/mail/server/short.test.ts",
  ];
  assert.deepEqual(table(measured, files), { "tests/long.spec.ts": 120 });
});

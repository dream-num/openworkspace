import { execFile } from "node:child_process";
import { writeFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { promisify } from "node:util";
import { assumed, discover } from "./test-shards.mjs";

// Measures the test files again, so that the shards of ci.yml stay even while tests are added:
//
//   node .github/scripts/test-times.mjs <run id> <run id> ...
//
// Give it green runs of the Verify workflow, several of them, since one machine can be half as fast as another. It reads
// the logs of their unit and browser shards through the GitHub CLI and writes the medians to test-times.json.

const suites = { unit: "unit", "e2e-shard": "browser" };

/** The lines of a job's log: when each was written, and its text without colors. */
function lines(log) {
  return log.split("\n").flatMap((line) => {
    // oxlint-disable-next-line no-control-regex -- CI logs include ANSI color escape sequences.
    const match = /^\uFEFF?(\d{4}-\d\d-\d\dT[\d:.]+Z) (.*)$/.exec(line.replaceAll(/\u001B\[[\d;]*m/g, "").trimEnd());
    return match ? [{ at: Date.parse(match[1]), text: match[2] }] : [];
  });
}

/** Seconds of each file in a unit shard's log, as `test-shards.mjs` prints them. */
export function unitSeconds(log) {
  const seconds = new Map();
  for (const { text } of lines(log)) {
    const match = /^File duration \(ms\) (\S+) ([\d.]+)$/.exec(text);
    if (match) seconds.set(match[1], Number(match[2]) / 1000);
  }
  return seconds;
}

/**
 * Seconds of each file in a browser shard's log. One worker runs one test after the other, so a test took the time
 * since the result before it. That includes what the time printed beside a test leaves out, such as starting a server
 * of the file's own. The steps for covers and calls run some of the files again and do not count.
 */
export function browserSeconds(log) {
  const seconds = new Map();
  let before;
  for (const { at, text } of lines(log)) {
    if (before && text.startsWith("##[group]Run ")) break;
    if (/^Running \d+ tests? using 1 worker/.test(text)) before = at;
    const file = /^\s+\S+\s+\d+ \[[^\]]+\] › (tests\/\S+?):\d+:\d+ › /.exec(text)?.[1];
    if (!before || !file) continue;
    seconds.set(file, (seconds.get(file) ?? 0) + (at - before) / 1000);
    before = at;
  }
  return seconds;
}

/** Seconds a job spends on its other steps once its shard is through, from the steps the GitHub API lists. */
export function besideSeconds(steps) {
  const shard = steps.findIndex(
    (step) => step.conclusion === "success" && /test-shards\.mjs|^(Unit and API|Browser) tests, shard /.test(step.name),
  );
  if (shard < 0) throw new Error("No successful test shard step found");
  return steps
    .slice(shard + 1)
    .filter((step) => !/^(Post |Complete job)/.test(step.name) && step.conclusion === "success")
    .reduce((sum, step) => sum + (Date.parse(step.completed_at) - Date.parse(step.started_at)) / 1000, 0);
}

export function median(values) {
  const sorted = values.toSorted((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

/** The files of the checkout whose time differs from the one assumed for a file nobody measured. */
export function table(measured, files) {
  return Object.fromEntries(
    files.toSorted().flatMap((file) => {
      if (!measured.has(file)) return [];
      const seconds = Math.max(1, Math.round(median(measured.get(file))));
      return seconds === assumed(file) ? [] : [[file, seconds]];
    }),
  );
}

// Only the local profile runs covers and calls. A partial run would bias the weights towards the fastest shards.
export function timingJobs({ jobs, total_count }) {
  if (jobs.length !== total_count) throw new Error("Incomplete job list");
  const selected = jobs.flatMap((job) => {
    const match = /^(unit|e2e-shard) \((\d+)(?:, local)?\)$/.exec(job.name);
    if (!match) return [];
    if (job.conclusion !== "success") throw new Error(`Incomplete shard: ${job.name}`);
    return [{ ...job, suite: suites[match[1]], shard: Number(match[2]) }];
  });
  for (const suite of Object.values(suites)) {
    const numbers = selected
      .filter((job) => job.suite === suite)
      .map((job) => job.shard)
      .toSorted((a, b) => a - b);
    if (numbers.length < 2 || numbers.some((number, i) => number !== i + 1)) {
      throw new Error(`Expected a full set of ${suite} shards`);
    }
  }
  return selected;
}

// Retry interrupted downloads without printing signed log URLs.
async function gh(...args) {
  let exitCode;
  for (let attempt = 1; ; attempt++) {
    try {
      return (await promisify(execFile)("gh", args, { maxBuffer: 256 * 1024 * 1024 })).stdout;
    } catch (error) {
      exitCode = error.code;
      if (attempt >= 3 || !/EOF|connection reset|timed? out|timeout/i.test(error.stderr ?? "")) break;
      await delay(attempt * 1000);
    }
  }
  throw new Error(`Could not read ${args.at(-1)} with gh (exit ${exitCode}).`);
}

async function measure(runs) {
  const repository =
    process.env.GITHUB_REPOSITORY ||
    (await gh("repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner")).trim();
  const listed = await Promise.all(
    runs.map((run) => gh("api", `repos/${repository}/actions/runs/${run}/jobs?per_page=100`)),
  );
  const jobs = listed.flatMap((text) => timingJobs(JSON.parse(text)));
  const files = new Map();
  const beside = { unit: [[], []], browser: [[], []] };
  const add = (seconds, name) => {
    for (const [file, value] of seconds) files.set(file, [...(files.get(file) ?? []), value]);
    if (!seconds.size) throw new Error(`No test times in the log of ${name}`);
  };
  // A few logs at a time: GitHub limits how many requests one person makes at once.
  await Promise.all(
    Array.from({ length: 6 }, async () => {
      for (let job = jobs.pop(); job; job = jobs.pop()) {
        // Parse colored logs in memory. Only file paths and durations go into the table.
        const log = await gh("api", "--allow-escape-sequences", `repos/${repository}/actions/jobs/${job.id}/logs`);
        add(job.suite === "unit" ? unitSeconds(log) : browserSeconds(log), `${job.name}, job ${job.id}`);
        beside[job.suite][job.shard - 1]?.push(besideSeconds(job.steps));
      }
    }),
  );
  return { files, beside };
}

if (import.meta.main) {
  const runs = process.argv.slice(2);
  if (!runs.length || runs.some((run) => !/^\d+$/.test(run))) throw new Error("Give the ids of green Verify runs");
  const measured = await measure(runs);
  const files = [...discover("unit"), ...discover("browser")];
  const beside = Object.fromEntries(
    Object.entries(measured.beside).map(([suite, shards]) => [
      suite,
      shards.map((values) => Math.round(median(values))),
    ]),
  );
  const times = { beside, files: table(measured.files, files) };
  writeFileSync(new URL("test-times.json", import.meta.url), JSON.stringify(times, null, 2) + "\n");
  console.log(
    `Measured ${files.filter((file) => measured.files.has(file)).length} of ${files.length} files. Beside them:`,
    beside,
  );
}

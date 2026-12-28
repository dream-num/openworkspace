import { execFile } from "node:child_process";
import { appendFileSync, existsSync } from "node:fs";
import { promisify, stripVTControlCharacters } from "node:util";

const rollups = {
  check: ["changes", "static", "unit", "native-mail"],
  e2e: ["e2e-build", "e2e-shard"],
  image: ["build-image"],
};

// The workflow's dependency results decide the outcome. API calls only add diagnostic details.
export function failedChecks(needs, separatePolicy) {
  const required = ["changes", "check"];
  if (!separatePolicy) required.push("docs");
  if (needs.changes.outputs.required === "true") required.push("e2e", "image");
  const failed = Object.keys(needs).filter((name) => ["cancelled", "failure"].includes(needs[name].result));
  for (const name of required) {
    if (needs[name]?.result !== "success" && !failed.includes(name)) failed.push(name);
  }
  return failed.filter((name) => !rollups[name]?.some((parent) => failed.includes(parent)));
}

// Only publish the case, location and error type. Never copy assertion values, stacks or service URLs.
export function unitFailures(log) {
  const lines = stripVTControlCharacters(log).replaceAll(/^\d{4}-\d\d-\d\dT[\d:.]+Z /gm, "");
  const results = [];
  for (const match of lines.matchAll(/^test at ([\w./-]+):(\d+):\d+\r?\n✖ (.+)\r?\n\s*(\w*Error\b)?/gm)) {
    const [, file, line, title, kind] = match;
    results.push({
      title: title.replace(/ \([\d.]+ms\)$/, ""),
      file,
      line,
      reason: kind,
      command: "node --test ./" + file,
    });
  }
  return results;
}

// Playwright emits failure annotations for individual retries too. Only its final summary knows the outcome.
export function browserFailures(annotations) {
  const results = [];
  for (const { title, message } of annotations) {
    if (!title?.includes("Playwright Run Summary")) continue;
    let outcome;
    for (const text of message.split("\n")) {
      const section = /^\s*\d+ (\w+)/.exec(text);
      if (section) outcome = section[1];
      if (outcome !== "failed" && outcome !== "flaky") continue;
      const match = /^\s*\[([\w-]+)\] › (tests\/[\w./-]+):(\d+):\d+ › (.+)/.exec(text);
      if (!match) continue;
      const [, project, file, line, name] = match;
      // GitHub truncates annotation titles at commas. The first message line keeps the full title.
      const error = annotations.find((item) => item.message?.split("\n", 1)[0].includes(text.trim()));
      const reason = /\b(strict mode violation|expect\([\w.]+\)\.\w+|TimeoutError|[A-Za-z]+Error|Test timeout)\b/.exec(
        error?.message,
      )?.[1];
      results.push({
        title: name.trim(),
        file,
        line,
        reason,
        retry: outcome === "flaky",
        command: "pnpm test:e2e --project=" + project + " " + file + ":" + line,
      });
    }
  }
  return results;
}

const code = (value) =>
  "`" +
  stripVTControlCharacters(value)
    .trim()
    .replaceAll(/[`\r\n]/g, " ")
    .slice(0, 240) +
  "`";
const group = (job) => job.name.replace(/^additional /, "").split(" ")[0];

export function renderSummary({ needs, separatePolicy, jobs, url, attempt, sha }) {
  const failures = failedChecks(needs, separatePolicy);
  const lines = [
    "## CI / Verify · " + (failures.length ? "Failed" : "Passed"),
    "",
    "Checkout " + code(sha) + " · [Attempt " + attempt + "](" + url + "/attempts/" + attempt + ")",
    "",
  ];
  if (separatePolicy)
    lines.push("This result covers code. Check PR policy separately for documentation and migration approval.", "");
  if (!jobs.length) lines.push("Job details are unavailable. The result comes from workflow dependencies.", "");
  const retries = [];
  if (failures.length) lines.push("Investigate " + failures.map(code).join(", ") + ".", "");
  const linked = new Set();
  for (const job of jobs) {
    const failed =
      failures.includes(group(job)) &&
      ["failure", "timed_out", "cancelled", "action_required"].includes(job.conclusion);
    const link = "[" + code(job.name) + "](" + url + "/job/" + job.id + ")";
    const report = job.report ? " · [Playwright report and traces](" + url + "/artifacts/" + job.report + ")" : "";
    if (failed) {
      linked.add(group(job));
      const step = job.steps?.find((s) => s.conclusion === "failure");
      lines.push("### " + link + report, "", code(step?.name ?? job.conclusion), "");
    }
    const cases = job.cases ?? [];
    for (const item of cases.toSorted((a, b) => Number(!!a.retry) - Number(!!b.retry)).slice(0, 10)) {
      const detail =
        "- " +
        code(item.title) +
        (item.reason ? " · " + code(item.reason) : "") +
        " · " +
        code(item.file + ":" + item.line) +
        "\n  - " +
        code(item.command);
      if (item.retry) retries.push(detail + " · " + link + report);
      else if (failed) lines.push(detail);
    }
    if (cases.length > 10) lines.push("Showing 10 of " + cases.length + " cases from " + link + ".");
    if (failed) lines.push("");
  }
  for (const name of failures) {
    if (!linked.has(name))
      lines.push("- " + code(name) + " did not pass. [Inspect jobs](" + url + "/attempts/" + attempt + ")");
  }
  if (retries.length) lines.push("", "### Passed on retry", "", ...retries);
  if (failures.length || retries.length) {
    lines.push(
      "",
      "Use the same checkout and services as the linked job. Build the client before running browser tests. See the shard summary for exact Playwright filters.",
    );
  }
  return lines.join("\n") + "\n";
}

async function diagnostics(repository, run, attempt) {
  async function request(resource, raw = false) {
    try {
      // Capture colored runner logs in memory. Only the stripped, structured fields reach the summary.
      const options = raw ? ["--allow-escape-sequences"] : ["--paginate", "--slurp"];
      const { stdout } = await promisify(execFile)("gh", ["api", ...options, "repos/" + repository + "/" + resource], {
        maxBuffer: 16 * 1024 * 1024,
        timeout: 12000,
      });
      return raw ? stdout : JSON.parse(stdout);
    } catch {
      console.warn("Verification details unavailable for " + resource);
      return raw ? "" : [];
    }
  }
  const path = "actions/runs/" + run;
  const jobs = (await request(path + "/attempts/" + attempt + "/jobs?per_page=100")).flatMap((page) => page.jobs);
  const artifacts = (await request(path + "/artifacts?per_page=100")).flatMap((page) => page.artifacts);
  // Bound downloads even on a widespread failure. Most runs need only the two list requests.
  const pending = [...jobs];
  const load = async () => {
    for (let job = pending.pop(); job; job = pending.pop()) {
      if (group(job) === "unit" && job.conclusion === "failure") {
        job.cases = unitFailures(await request("actions/jobs/" + job.id + "/logs", true));
      }
      const shard = /^e2e-shard \((\d+), (\w+)\)$/.exec(job.name);
      if (shard) {
        const name = "playwright-report-" + shard[2] + "-" + shard[1];
        job.report = artifacts.find((a) => !a.expired && a.name === name && a.created_at >= job.started_at)?.id;
        if (job.report || job.conclusion === "failure") {
          job.cases = browserFailures((await request("check-runs/" + job.id + "/annotations?per_page=100")).flat());
        }
      }
    }
  };
  await Promise.all(Array.from({ length: 4 }, load));
  return jobs;
}

if (import.meta.main) {
  const {
    GITHUB_REPOSITORY: repository,
    GITHUB_RUN_ID: run,
    GITHUB_RUN_ATTEMPT: attempt,
    GITHUB_SHA: sha,
  } = process.env;
  const needs = JSON.parse(process.env.RESULTS);
  const separatePolicy =
    process.env.GITHUB_EVENT_NAME === "pull_request" && existsSync(".github/workflows/pr-policy.yml");
  const url = process.env.GITHUB_SERVER_URL + "/" + repository + "/actions/runs/" + run;
  const jobs = await diagnostics(repository, run, attempt);
  const summary = renderSummary({ needs, separatePolicy, jobs, url, attempt, sha });
  appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary);
  if (failedChecks(needs, separatePolicy).length) process.exitCode = 1;
}

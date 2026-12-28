import { readFileSync } from "node:fs";
import { checkPublication } from "../../scripts/docs-review.ts";

const { pull_request: pr } = JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH, "utf8"));
if (
  !/^(?:feat|fix|docs|test|refactor|perf|build|ci|chore|revert)(?:\([^)]+\))?!?: \S/.test(pr.title) ||
  [...pr.title].length > 72
) {
  console.error("Use a Conventional Commit title of at most 72 characters.");
  process.exitCode = 1;
}
for (const [field, text] of [
  ["title", pr.title],
  ["body", pr.body ?? ""],
]) {
  // Report publication diagnostics without printing untrusted PR text.
  checkPublication(
    text,
    () => true,
    (line, message, warning) => {
      console.error(`PR ${field}, line ${line}: ${message}`);
      if (!warning) process.exitCode = 1;
    },
  );
}

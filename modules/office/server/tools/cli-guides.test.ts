import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { pageBudget } from "@open-workspace/server-core/agent-access";
import { textCost } from "@open-workspace/server-core/models";
import { readCliGuide } from "./cli-guides.ts";

const manifest = JSON.parse(readFileSync(new URL("../../cli-guides/manifest.json", import.meta.url), "utf8")) as {
  revision: string;
  hashes: Record<string, string>;
};

test("pinned CLI skills and linked references round-trip exactly through bounded pages", async () => {
  for (const [file, hash] of Object.entries(manifest.hashes)) {
    const [name, ...path] = file.split("/");
    const unit = name as Parameters<typeof readCliGuide>[0]["unit"];
    const resource = path.join("/");
    const source = await readFile(new URL("../../cli-guides/" + file, import.meta.url), "utf8");
    assert.equal(createHash("sha256").update(source).digest("hex"), hash, file);
    const first = await readCliGuide({ unit, resource, start: true });
    assert.ok(first.items?.length && textCost(JSON.stringify(first)) <= pageBudget, file);
    let offset: number | undefined = 0;
    let result = "";
    while (offset !== undefined) {
      const page = await readCliGuide({ unit, resource, offset, limit: 1 });
      assert.ok(textCost(JSON.stringify(page)) <= pageBudget);
      assert.ok(page.items?.length);
      result += page.items.join("");
      offset = "next" in page ? page.next : undefined;
    }
    assert.equal(result, source);
  }
});

test("the shared Markdown guide includes native column syntax without obsolete local commands", async () => {
  const paged = await readCliGuide({ unit: "doc", start: true });
  const modern = await readCliGuide({ unit: "doc", start: true, resource: "references/markdown.md" });
  assert.doesNotMatch(paged.items?.join("") ?? "", /Generate Modern Docs from Markdown/);
  assert.match(modern.items?.join("") ?? "", /::::columns/);
  assert.match(modern.items?.join("") ?? "", /CommonMark/);
  assert.doesNotMatch(modern.items?.join("") ?? "", /Typst|worktree|compile-markdown/i);
});

test("the Base startup guide describes the OWS adapter while the original CLI contract stays searchable", async () => {
  const start = (await readCliGuide({ unit: "base", start: true })).items?.join(" ") ?? "";
  assert.match(start, /option name/);
  assert.match(start, /office.base.reshape/);
  assert.doesNotMatch(start, /FBaseTable|univer inspect|execute\x60/);
  const original = await readCliGuide({ unit: "base", query: "option IDs" });
  assert.match(original.items?.join("") ?? "", /option IDs/);
});

test("the board guide routes to the selected workflow, restricts paths and supports literal search", async () => {
  const input = { unit: "board", resource: "references/flow-state.md" } as const;
  const start = (await readCliGuide({ ...input, start: true })).items?.join("\n") ?? "";
  assert.match(start, /feedbackConnectorIds/);
  assert.match(start, /BoardSpec/);
  const matches = await readCliGuide({ ...input, query: "createSwimlane()" });
  assert.match(matches.items?.join("") ?? "", /createSwimlane\(\)/);
  assert.deepEqual((await readCliGuide({ ...input, query: ".*(?!" })).items, []);
  await assert.rejects(readCliGuide({ ...input, resource: "../slide/SKILL.md" }), /Unknown CLI reference/);
  await assert.rejects(readCliGuide({ ...input, resource: "constructor" }), /Unknown CLI reference/);
});

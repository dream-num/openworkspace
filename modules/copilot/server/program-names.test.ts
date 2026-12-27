import assert from "node:assert/strict";
import { test } from "node:test";
import { programIn } from "./program-names.ts";

const studio = { agent: "codex", deviceName: "Studio Mac" } as const;
const laptop = { agent: "codex", deviceName: "Laptop" } as const;
const anti = { agent: "antigravity", deviceName: "Studio Mac" } as const;
const all = [studio, laptop, anti];

test("a program is found by the name people give it, in Chinese and English, and by its computer (decision 0149)", () => {
  for (const [words, found] of [
    ["\u8ba9codex\u628a\u5b83\u5efa\u6210 issue", studio], ["Codex, please push it", studio], ["\u7528 Anti \u5efa\u4e00\u4e2a issue", anti], ["ask Antigravity to look", anti],
    ["let Codex on the laptop do it", laptop], ["run it on Laptop", laptop], ["\u5728\u6211\u7684\u7535\u8111\u4e0a\u8dd1\u4e00\u4e0b", studio], ["do it on my computer", studio],
    ["Antigravity finds it, then Codex mends it", anti],
    // Words that only hold a name are not about the program.
    ["what is an antibody", undefined], ["the codexes of the library", undefined], ["who is anticipated", undefined], ["draft a reply", undefined], ["", undefined],
  ] as const) assert.equal(programIn(words, all), found, words);
  assert.equal(programIn("ask Codex", [anti]), undefined);
  assert.equal(programIn("ask Codex", []), undefined);
});

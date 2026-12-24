import assert from "node:assert/strict";
import { test } from "node:test";
import { interfaceLanguages } from "@open-workspace/core/localization";
import { officeStarters } from "./templates.ts";
import { loadSlideTexts } from "./slide-texts.ts";
import { loadPdfTexts } from "./pdf-texts.ts";

type Catalog = Record<string, Record<string, string | string[]>>;

for (const [kind, load] of [["slide", loadSlideTexts], ["pdf", loadPdfTexts]] as const) {
  test(`every ${kind} starter has localized fields, matching lines and intact contact details`, async () => {
    const ids = officeStarters.filter(item => item.kind === kind).map(item => item.id).sort();
    const english: Catalog = await load("en-US");
    assert.equal(ids.length, 20);
    for (const { tag } of interfaceLanguages) {
      const texts: Catalog = await load(tag);
      assert.deepEqual(Object.keys(texts).sort(), ids, tag);
      for (const id of ids) {
        const label = `${tag}/${kind}/${id}`;
        assert.deepEqual(Object.keys(texts[id]).sort(), Object.keys(english[id]).sort(), label);
        if (tag !== "en-US") assert.notDeepEqual(texts[id], english[id], label);
        for (const [field, original] of Object.entries(english[id])) {
          const value = texts[id][field];
          const key = `${label}.${field}`;
          assert.equal(Array.isArray(value), Array.isArray(original), key);
          assert.equal([value].flat().length, [original].flat().length, key);
          for (const line of [value].flat()) assert.ok(line.trim() && !/[{}\r\n]/.test(line), key);
          for (const address of String(original).match(/[\w.-]+@[\w.-]*\w/g) ?? []) assert.ok(String(value).includes(address), key);
          if (kind === "slide" && tag !== "en-US" && /notes$/i.test(field)) assert.notEqual(value, original, key);
        }
      }
    }
  });
}

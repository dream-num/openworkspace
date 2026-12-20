import assert from "node:assert/strict";
import { test } from "node:test";
import { searchPageParts, selectedPart } from "./page-parts.ts";

test("searches a long draft by direct text, tag or attribute and keeps original offsets", () => {
  const target = '<h1 id="final" class="hero">Last title</h1>';
  const html = "<main>" + "<p>First</p>".repeat(2000) + target + "<script>Last title</script></main>";
  const first = searchPageParts(html, "p", 0, 2);
  assert.equal(first.next, 2);
  assert.equal(searchPageParts(html, "p", first.next, 1).parts[0].start, html.indexOf("<p>") + 24);
  for (const query of ["last title", "FINAL", "hero", "h1"]) {
    const { parts, next } = searchPageParts(html, query);
    assert.equal(next, undefined);
    assert.equal(parts.length, 1);
    const part = selectedPart(html, parts[0].start);
    assert.equal(html.slice(part.start, part.end), target);
  }
  assert.deepEqual(searchPageParts(html, "script"), { parts: [] });
});

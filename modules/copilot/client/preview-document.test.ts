import assert from "node:assert/strict";
import { test } from "node:test";
import { previewDocument } from "./preview-document.ts";

test("responsive grid minimums fit within padded previews without changing literal examples", () => {
  const page = previewDocument(
    "<style>main{grid-template-columns:repeat(auto-fit,minmax(280px,1fr))}</style>" +
      '<main style="grid-template-columns:minmax(18rem, 2fr)">minmax(280px,1fr)</main>',
  );
  assert.ok(page);
  assert.ok(page.html.includes("repeat(auto-fit,minmax(min(100%, 280px), 1fr))"));
  assert.ok(page.html.includes("minmax(min(100%, 18rem), 2fr)"));
  assert.ok(page.html.includes(">minmax(280px,1fr)</main>"));
});

test("a preview and its Site draft contain only passive markup and bounded local controls", () => {
  const page = previewDocument(
    [
      '<!DOCTYPE html><title>Plan</title><style>h1 { color: teal }</style><h1 onclick="bad()">Plan</h1>',
      '<meta http-equiv="refresh" content="0;url=https://example.invalid"><base href="/">',
      '<iframe srcdoc="bad"></iframe><script>bad()</script><input type="password"><input type="file">',
      '<form action="/"><input name="data"></form><svg><script>bad()</script></svg><img src="/tracker">',
      '<details open><summary>More</summary><input type="checkbox" checked>Local</details>',
      '<output data-univer-cell-text="file:sheet:A1">10</output>',
    ].join(""),
  );
  assert.equal(page?.title, "Plan");
  assert.equal(page.filtered, true);
  assert.match(page.html, /default-src 'none'/);
  assert.match(page.html, /<details open/);
  assert.match(page.html, /<input type="checkbox"/);
  assert.doesNotMatch(
    page.html,
    /bad|password|iframe|tracker|script|action=|example\.invalid|data-univer|<base|<form|<svg/,
  );
  assert.equal(previewDocument("<script>discard()</script>"), undefined);
  assert.equal(previewDocument("<div>".repeat(50) + "Deep"), undefined);
});

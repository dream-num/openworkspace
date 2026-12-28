import assert from "node:assert/strict";
import { test } from "node:test";
import { documentVersionRoute, versionInRoute } from "./navigation.ts";

test("a file that was submitted opens in the version that was recorded", () => {
  assert.equal(documentVersionRoute("a b", 3), "/file/a%20b?viewSnapshot=1&docVersion=3");
  assert.equal(documentVersionRoute("a b"), "/file/a%20b");
  assert.equal(versionInRoute("#" + documentVersionRoute("a b", 3)), 3);
  assert.equal(versionInRoute("#/file/a"), undefined);
  // The number alone names a version of a passage, and no older file that is to be shown.
  assert.equal(versionInRoute("#/file/a?docVersion=3"), undefined);
  for (const other of ["0", "-1", "1.5", "x", ""])
    assert.equal(versionInRoute("#/file/a?viewSnapshot=1&docVersion=" + other), undefined);
});

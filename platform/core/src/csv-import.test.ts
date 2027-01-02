import assert from "node:assert/strict";
import { test } from "node:test";
import { parseCsvTable } from "./csv-import.ts";

test("parseCsvTable reads quoted fields followed by a comma, a line break or the end of the file", () => {
  assert.deepEqual(parseCsvTable('email,name\n"alice@example.com","Alice, A."\n'), {
    headers: ["email", "name"],
    rows: [["alice@example.com", "Alice, A."]],
  });
  assert.deepEqual(parseCsvTable('email\n"alice@example.com"'), {
    headers: ["email"],
    rows: [["alice@example.com"]],
  });
});

test("parseCsvTable refuses characters written after a closing quote", () => {
  assert.deepEqual(parseCsvTable('email,name\n"alice@example.com"junk,Alice\n'), {
    error: "Unexpected quote inside unquoted CSV field.",
  });
  assert.deepEqual(parseCsvTable('email\n""junk\n'), {
    error: "Unexpected quote inside unquoted CSV field.",
  });
});

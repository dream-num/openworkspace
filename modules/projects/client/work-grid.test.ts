import assert from "node:assert/strict";
import { test } from "node:test";
import { formatCell, parseCell, parseGrid, validInput } from "./work-grid.ts";

test("copying and pasting preserves embedded tabs, line breaks, empty cells and quotes", () => {
  const matrix = [
    ["One\tTwo", "North\nSouth", ""],
    ['A "quoted" title', "", "4.5"],
  ];
  const text = matrix.map((row) => row.map(formatCell).join("\t")).join("\r\n");
  assert.deepEqual(parseGrid(text + "\r\n"), matrix);
  assert.deepEqual(parseGrid(""), [[""]]);
  assert.equal(parseGrid("a\t".repeat(500)), undefined);
  assert.equal(parseGrid("a\n".repeat(500))?.length, 500);
});

test("invalid input cannot silently clear stored values or become a different date", () => {
  const base = { id: "date", name: "Launch", options: [] };
  assert.equal(validInput({ ...base, kind: "date" }, ["2027-02-29"]), false);
  assert.equal(validInput({ ...base, kind: "range" }, ["2028-02-29", "2028-02-29"]), true);
  assert.equal(validInput({ ...base, kind: "range" }, ["2028-03-01", "2028-02-29"]), false);
  assert.equal(validInput({ ...base, kind: "percent" }, ["101"]), false);
  assert.equal(validInput({ ...base, kind: "currency" }, ["-0.01"]), true);
  assert.equal(validInput({ ...base, kind: "url" }, ["file:///example"]), false);
  assert.equal(validInput({ ...base, kind: "text", required: true }, []), false);
  assert.equal(parseCell(" ", { ...base, kind: "text" }), undefined);
  const options = [
    { id: "a", name: "One", color: "blue" },
    { id: "b", name: "Two", color: "red" },
  ] as const;
  const field = { ...base, kind: "multiple" as const, options: [...options] };
  assert.deepEqual(parseCell("Two, One", field, field.options), ["b", "a"]);
  assert.equal(parseCell("Two, Two", field, field.options), undefined);
  assert.equal(parseCell("Two, Three", field, field.options), undefined);
});

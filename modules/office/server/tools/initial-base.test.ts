import assert from "node:assert/strict";
import { test } from "node:test";
import { readConfig } from "@open-workspace/server-core/config";
import { BaseError, openBase, readTable } from "./bases.ts";
import { kinds } from "./define.ts";
import { withUniver } from "./headless.ts";
import { initialContent } from "./initial-content.ts";

const license = readConfig({ WORKSPACE_DATA: "/tmp/workspace-unused" }).browserLicense;
const file = { id: "stock", name: "Supplies", kind: "base" as const };
const fields = [
  { name: "Code" },
  { name: "Item" },
  { name: "Stock", type: "number" },
  { name: "Status", type: "singleSelect", options: ["In", "Out"] },
];

test("a smart table starts with typed records that survive reopening (T1)", async () => {
  const records = [
    { values: { Code: "0007", Item: "Gasket", Stock: 0, Status: "Out" } },
    { values: { Code: "0015", Item: "Gasket", Stock: 12, Status: "In" } },
  ];
  const { snapshot, preview } = await initialContent(license, file, { base: { fields, records } });
  assert.match(preview, /0007\tGasket\t0\tOut/);
  await withUniver(license, { id: file.id, type: kinds.base }, async (api) => {
    const table = readTable(openBase(api, file.id, file.name, snapshot), undefined);
    assert.deepEqual(
      table.fields.map((field) => field.type),
      ["text", "text", "number", "singleSelect"],
    );
    assert.deepEqual(
      table.records.map((row) => row.values),
      records.map((row) => row.values),
    );
    assert.equal(table.total, 2);
  });
});

test("a generated smart table uses the file title when allowed and keeps the native default otherwise", async () => {
  for (const [name, brief, expected] of [
    ["备件盘点", true, "备件盘点"],
    ["Stock", false, "Table 1"],
    ["Stock: May", true, "Table 1"],
  ] as const) {
    const records = [{ values: { Code: "0007", Stock: 0 } }];
    const { snapshot } = await initialContent(license, { ...file, name }, { base: { fields, records }, brief });
    await withUniver(license, { id: file.id, type: kinds.base }, async (api) => {
      const table = readTable(openBase(api, file.id, name, snapshot), undefined);
      assert.equal(table.table, expected);
      assert.deepEqual(table.records[0].values, records[0].values);
    });
  }
});

test("bad fields and invalid options fail before a new file can be published (T1)", async () => {
  for (const base of [
    { fields: [{ name: "Cost", type: "number" }] },
    { fields: [{ name: "Key" }, { name: "key" }] },
    { fields, records: [{ values: { Code: "001" } }, { values: { Code: "002", Status: "unknown" } }] },
  ])
    await assert.rejects(initialContent(license, file, { base }), BaseError);
});

import assert from "node:assert/strict";
import { test } from "node:test";
import { readConfig } from "@open-workspace/server-core/config";
import { UniverInstanceType } from "@univerjs/core";
import { openBase, syncReportingRecords } from "./bases.ts";
import { withUniver } from "./headless.ts";

const license = readConfig({ WORKSPACE_DATA: "/tmp/workspace-unused" }).browserLicense;

test("a report has one locked row for each key, also for one that is given twice (BP55 B.4)", async () => {
  const fields = [
    { name: "Approval ID", type: "text" as const },
    { name: "Title", type: "text" as const },
    { name: "Status", type: "text" as const },
  ];
  const row = (key: string, values: Record<string, unknown>) => ({
    externalKey: key,
    values: { "Approval ID": key, ...values },
  });
  await withUniver(
    license,
    { id: "report", type: UniverInstanceType.UNIVER_BASE, keepNativePermissions: true },
    async (api) => {
      const base = openBase(api, "report", "Report", undefined);
      const sync = (records: ReturnType<typeof row>[]) =>
        syncReportingRecords(api, base, { tableName: "Purchases", fields, records, lockReadOnly: true });
      const rows = (tableId: string) => {
        const table = base.getTableById(tableId)!;
        const names = new Map(table.getFields().map((field) => [field.getId(), field.getName()]));
        return table
          .getRecords()
          .map((record) =>
            Object.fromEntries(Object.entries(record.getValues() ?? {}).map(([id, value]) => [names.get(id), value])),
          )
          .filter((values) => values["Approval ID"])
          .map((values) => [values["Approval ID"], values.Title, values.Status]);
      };
      const first = await sync([
        row("a", { Title: "Laptop", Status: "pending" }),
        row("b", { Title: "Desk", Status: "pending" }),
        row("a", { Status: "approved" }),
      ]);
      assert.deepEqual(rows(first.tableId), [
        ["a", "Laptop", "approved"],
        ["b", "Desk", "pending"],
      ]);
      assert.deepEqual(Object.keys(first.recordIdByExternalKey), ["a", "b"]);
      assert.deepEqual(
        [first.readOnlyLocked, first.lockedRecordIds],
        [true, Object.values(first.recordIdByExternalKey)],
      );
      // The next report changes these rows and adds none.
      const second = await sync([
        row("a", { Title: "Laptop", Status: "approved" }),
        row("b", { Title: "Desk", Status: "declined" }),
      ]);
      assert.deepEqual(rows(second.tableId), [
        ["a", "Laptop", "approved"],
        ["b", "Desk", "declined"],
      ]);
      assert.deepEqual(second.recordIdByExternalKey, first.recordIdByExternalKey);
    },
  );
});

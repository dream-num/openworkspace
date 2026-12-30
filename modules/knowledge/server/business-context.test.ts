import assert from "node:assert/strict";
import { test } from "node:test";
import { reviewOrder } from "./business-context.ts";

test("recent changes stay visible while every older deadline gets a turn", () => {
  for (const size of [0, 1, 7, 8, 9, 12, 49, 501, 2000]) {
    const tasks = Array.from({ length: size }, (_, i) => ({
      id: String(i),
      updatedAt: String(Math.floor(i / 2)).padStart(5, "0"),
    }));
    const seen = new Set<string>();
    const first = reviewOrder(tasks, 0).slice(0, 4);
    for (let day = 0; day < Math.max(1, Math.ceil((size - 4) / 4)); day++) {
      const result = reviewOrder(tasks, day * 86_400_000).slice(0, 8);
      assert.deepEqual(result.slice(0, 4), first);
      assert.equal(new Set(result.map((row) => row.id)).size, Math.min(8, size));
      for (const row of result) seen.add(row.id);
    }
    assert.equal(seen.size, size);
  }
});

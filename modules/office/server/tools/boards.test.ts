import assert from "node:assert/strict";
import { test } from "node:test";
import { readConfig } from "@open-workspace/server-core/config";
import { addToBoard, openBoard, readBoard } from "./boards.ts";
import type { NewItem } from "./boards.ts";
import { kinds } from "./define.ts";
import { withUniver } from "./headless.ts";

const license = readConfig({ WORKSPACE_DATA: "/tmp/workspace-unused" }).browserLicense;

test("a graph plan keeps layer captions aligned outside the connected nodes", async () => {
  const unit = { id: "layers", type: kinds.board };
  await withUniver(license, unit, (api) => {
    const board = openBoard(api, unit.id, "Service", undefined);
    const { elements } = addToBoard(board, [
      { type: "text", text: "Access" },
      { type: "text", text: "Service" },
      { type: "text", text: "Store" },
      { type: "shape", text: "Browser", key: "web" },
      { type: "shape", text: "API", key: "app" },
      { type: "shape", text: "Database", key: "db" },
      { type: "connector", from: "web", to: "app" },
      { type: "connector", from: "app", to: "db" },
    ]);
    const titles = elements.filter((item) => item.type === "text");
    assert.equal(titles.length, 3);
    const first = Math.min(...elements.filter((item) => item.type === "shape").map((item) => item.top));
    for (const [i, title] of titles.entries()) {
      assert.ok(title.top + title.height <= first);
      if (i) assert.ok(title.left >= titles[i - 1].left + titles[i - 1].width);
    }
  });
});

test("a long branched board folds by rank without overlaps and retains bound retry labels", async () => {
  const unit = { id: "delivery", type: kinds.board };
  const snapshot = await withUniver(license, unit, (api) => {
    const board = openBoard(api, unit.id, "Release", undefined);
    const nodes: NewItem[] = Array.from({ length: 12 }, (_, i) => ({
      type: "shape",
      key: String(i),
      text: "Step " + i,
    }));
    const edges: NewItem[] = nodes.slice(1).map((_, i) => ({ type: "connector", from: String(i), to: String(i + 1) }));
    nodes[0].color = "#cdeef0";
    addToBoard(board, [
      { type: "text", text: "Release flow" },
      ...nodes,
      ...edges,
      { type: "connector", from: "6", to: "4", text: "Retry" },
    ]);
    return board.save();
  });
  await withUniver(license, unit, (api) => {
    const board = openBoard(api, unit.id, "Release", snapshot);
    const { elements } = readBoard(board);
    const nodes = elements.filter((item) => item.type === "shape");
    assert.equal(nodes.length, 12);
    assert.equal(nodes[0].color?.toLowerCase(), "#cdeef0");
    assert.ok(elements[0].top + elements[0].height <= nodes[0].top);
    assert.ok(nodes.some((node) => node.top > nodes[0].top + nodes[0].height));
    for (const [i, a] of nodes.entries()) {
      for (const b of nodes.slice(i + 1)) {
        assert.ok(
          a.left + a.width <= b.left ||
            b.left + b.width <= a.left ||
            a.top + a.height <= b.top ||
            b.top + b.height <= a.top,
        );
      }
    }
    const retry = elements.find((item) => item.text === "Retry");
    assert.equal(retry?.from, nodes[6].id);
    assert.equal(retry?.to, nodes[4].id);
    const manual = addToBoard(board, [{ type: "shape", left: 10, top: 24 }]);
    assert.equal(manual.elements.at(-1)?.left, 10);
  });
});

test("native diagram tables, cardinalities and shared mind map paths survive a reopen", async () => {
  const unit = { id: "catalog", type: kinds.board };
  const snapshot = await withUniver(license, unit, (api) => {
    const board = openBoard(api, unit.id, "Catalog", undefined);
    addToBoard(board, [
      { type: "entity", key: "team", text: "Team", rows: [["PK", "id", "int"]] },
      {
        type: "entity",
        key: "member",
        text: "Member",
        rows: [
          ["PK", "id", "int"],
          ["FK", "team", "int"],
          ["", "name", "text"],
          ["", "role", "text"],
        ],
      },
      {
        type: "connector",
        from: "team",
        to: "member",
        relation: "nonIdentifying",
        fromCardinality: "one",
        toCardinality: "zeroOrMany",
        text: "has",
      },
    ]);
    addToBoard(board, [
      { type: "class", text: "Team", rows: [["- id: int"], ["+ add()"]] },
      {
        type: "mindmap",
        text: "Plan",
        rows: [
          ["Site", "Review"],
          ["Site", "Publish"],
        ],
      },
    ]);
    return board.save();
  });
  await withUniver(license, unit, (api) => {
    const board = openBoard(api, unit.id, "Catalog", snapshot);
    const tables = board.getTables();
    assert.deepEqual(
      tables.map((table) => table.getValues().length),
      [2, 5, 3],
    );
    assert.deepEqual(tables[1].getValues()[4], ["", "role", "text"]);
    assert.deepEqual(tables[2].getValues()[2], ["+ add()"]);
    const edge = readBoard(board).elements.find((item) => item.text === "has");
    assert.equal(edge?.from, tables[0].getId());
    assert.equal(edge?.to, tables[1].getId());
    assert.deepEqual(
      board
        .getMindMaps()[0]
        .getNodes()
        .map((node) => node.getText())
        .sort(),
      ["Plan", "Publish", "Review", "Site"],
    );
  });
});

test("the saved bounds include a return above a straight row without detaching its ends", async () => {
  const unit = { id: "return", type: kinds.board };
  await withUniver(license, unit, (api) => {
    const board = openBoard(api, unit.id, "Delivery", undefined);
    const {
      elements: [pack, send, , retry],
    } = addToBoard(board, [
      { type: "shape", key: "pack", text: "Pack" },
      { type: "shape", key: "send", text: "Send" },
      { type: "connector", from: "pack", to: "send" },
      { type: "connector", from: "send", to: "pack", text: "Failed", feedback: true },
    ]);
    assert.equal(retry.from, send.id);
    assert.equal(retry.to, pack.id);
    assert.ok(retry.top < pack.top && retry.height > 1);
    assert.equal(board.getConnectorConnection(retry.id)?.waypoints.length, 2);
  });
});

test("a retry uses the native graph planner and keeps its bound endpoints", async () => {
  const unit = { id: "review", type: kinds.board };
  await withUniver(license, unit, (api) => {
    const board = openBoard(api, unit.id, "Review", undefined);
    const result = addToBoard(board, [
      { type: "shape", key: "author", text: "Author" },
      { type: "shape", key: "review", shape: "flowChartDecision", text: "Approved?" },
      { type: "connector", from: "author", to: "review" },
      { type: "connector", from: "review", to: "author", text: "Revise", feedback: true },
    ]);
    assert.ok("layout" in result);
    assert.deepEqual(result.layout, { method: "graph", diagnostics: [], feedback: 1 });
    const [start, decision, , retry] = readBoard(board).elements;
    assert.ok(start.left < decision.left);
    assert.equal(retry.from, decision.id);
    assert.equal(retry.to, start.id);
    assert.equal(retry.text, "Revise");
  });
});

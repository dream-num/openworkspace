import assert from "node:assert/strict";
import { test } from "node:test";
import { isRead, unanswered, unheard } from "./desktop-api.ts";

const events = ["files.file.created", "todos.item.updated", "drive.label.definition.changed"];

test("a view of the desktop client that waits for what never comes is named", () => {
  assert.deepEqual(unheard(`cx.follow(&["files.", "todos.item."], Self::read)`, events), []);
  assert.deepEqual(
    unheard(
      `cx.follow(
      &[
          "directory.",
          "files.",
      ],
      Self::read)`,
      events,
    ),
    ["directory."],
  );
  assert.deepEqual(
    unheard(`let kinds: &[&str] = match tool { Tool::A => &["files."], Tool::B => &["meet.present."] };`, events),
    ["meet.present."],
  );
  assert.deepEqual(
    unheard(
      `News::Event(event) if event.kind == "todos.item.done" => 1, _ if event.kind.starts_with("todos.") => 2`,
      events,
    ),
    ["todos.item.done"],
  );
  assert.deepEqual(unheard(`const FOLLOWS: &'static [&'static str] = &["todos.", "models.voice."];`, events), [
    "models.voice.",
  ]);
  assert.deepEqual(unheard(`let others = &["groups.role."]; cx.follow(kinds, Self::read)`, events), []);
});

test("a capability the desktop client calls by its name alone is one of this server", () => {
  const capabilities = new Set(["office.doc.read", "drive.file.restore"]);
  assert.deepEqual(
    unanswered(
      `const ID: &'static str = "office.doc.read"; api.call_value(
      "drive.file.restore", &ask)`,
      capabilities,
    ),
    [],
  );
  assert.deepEqual(
    unanswered(`const ID: &'static str = "office.doc.words"; api.call_value("drive.file.revive", &ask)`, capabilities),
    ["office.doc.words", "drive.file.revive"],
  );
  assert.deepEqual(unanswered(`const ID: &'static str = <api::HubList as Capability>::ID;`, capabilities), []);
});

test("what only reads is told from what changes something", () => {
  const described = {
    paths: {
      "/workspace-api/capabilities/todos.item.list": { post: {} },
      "/workspace-api/capabilities/todos.item.create": {
        post: { parameters: [{ name: "Idempotency-Key", in: "header" }] },
      },
    },
  };
  assert.equal(isRead(described, "todos.item.list"), true);
  assert.equal(isRead(described, "todos.item.create"), false);
  assert.equal(isRead(described, "todos.item.none"), false);
});

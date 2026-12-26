import assert from "node:assert/strict";
import { test } from "node:test";
import { unheard } from "./desktop-api.ts";

const events = ["files.file.created", "todos.item.updated", "drive.label.definition.changed"];

test("a view of the desktop client that waits for what never comes is named", () => {
  assert.deepEqual(unheard(`cx.follow(&["files.", "todos.item."], Self::read)`, events), []);
  assert.deepEqual(unheard(`cx.follow(
      &[
          "directory.",
          "files.",
      ],
      Self::read)`, events), ["directory."]);
  assert.deepEqual(unheard(`let kinds: &[&str] = match tool { Tool::A => &["files."], Tool::B => &["meet.present."] };`, events), ["meet.present."]);
  assert.deepEqual(unheard(`News::Event(event) if event.kind == "todos.item.done" => 1, _ if event.kind.starts_with("todos.") => 2`, events), ["todos.item.done"]);
  assert.deepEqual(unheard(`const FOLLOWS: &'static [&'static str] = &["todos.", "models.voice."];`, events), ["models.voice."]);
  assert.deepEqual(unheard(`let others = &["groups.role."]; cx.follow(kinds, Self::read)`, events), []);
});

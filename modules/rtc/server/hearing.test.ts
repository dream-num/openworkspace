import assert from "node:assert/strict";
import { test } from "node:test";
import { heardHostName } from "@open-workspace/core/wake-name";
import { createHearing } from "./hearing.ts";
import type { RtcRepository } from "./repository.ts";

test("hearing hints include the wake phrase only for agents still in the room (MA2)", async () => {
  let present = true;
  const hearing = createHearing({
    repository: {
      async participants() {
        return [
          { name: "Mochi \u00b7 Ada", kind: "agent", admission: "admitted", leftAt: present ? undefined : 1 },
          { name: "Pico", kind: "agent", admission: "waiting" },
          { name: "Ada", kind: "person", admission: "admitted" },
        ];
      },
    } as unknown as RtcRepository,
    configuration: {} as never,
    exits: {} as never,
    captions: {} as never,
    part: () => undefined,
    onChange: () => () => {},
    log: (_error, message) => assert.fail(message),
  });
  assert.deepEqual(await hearing.names("workspace", "room"), ["Mochi", "Hey Mochi", heardHostName, "Ada"]);
  present = false;
  assert.deepEqual(await hearing.names("workspace", "room"), ["Ada"]);
});

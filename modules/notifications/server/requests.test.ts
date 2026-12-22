import assert from "node:assert/strict";
import { test } from "node:test";
import { requestPage } from "@open-workspace/core/request";
import type { RequestNews } from "@open-workspace/server-core/requests";
import { requestNotification } from "./requests.ts";

const news: RequestNews = {
  what: "asked", recipients: ["owner"],
  request: {
    id: "draft", key: "secretary:draft", workspace: "workspace", kind: "confirmation", state: "waiting",
    asker: { id: "owner", kind: "person", name: "Ada" }, app: { client: "agent:secretary", name: "Kiwi", grant: "" },
    capability: "chat.message.send", payload: { reviewInPlace: "/#/chat/c/team/m/draft" }, input: { text: "Unpublished proposal" },
    route: [["person:owner"]], stage: 0, lifeMs: 60_000, createdAt: 0, expiresAt: 60_000,
  },
};

test("a draft stays in Chat through its whole lifetime (AGP-031)", () => {
  for (const what of ["asked", "escalated", "approved", "declined", "cancelled", "lapsed"] as const) {
    assert.equal(requestNotification({ ...news, what }), undefined);
  }
});

test("a permission request from the same agent still reaches attention and the bell", () => {
  const notice = requestNotification({ ...news, request: { ...news.request, payload: undefined, action: "create", capability: "drive.folder.create", input: { name: "Launch" } } });
  assert.equal(notice?.link, requestPage("draft"));
  assert.equal(notice?.attention?.decision, true);
  assert.deepEqual(notice?.attention?.actions?.map(action => action.id), ["approve", "decline"]);
});

import assert from "node:assert/strict";
import { test } from "node:test";
import type { CallView } from "@open-workspace/core/call";
import type { MeetMediaOverview } from "@open-workspace/core/call-management";
import type { ExecutionContext } from "@open-workspace/core/context";
import type { Calls } from "@open-workspace/server-core/calls";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { MeetRepository, MeetingRecord } from "./repository.ts";
import { createMeetMediaApi } from "./media-api.ts";
import { MEETING_ORIGIN } from "./service.ts";

const context = {
  workspace: "default", role: "member", actor: { id: "ada", name: "Ada", kind: "person" },
  scopes: ["read"], channel: "http", requestId: "request-1",
} as ExecutionContext;

const meeting = (id: string, title: string) => ({
  id, workspace: "default", code: `code-${id}`, title,
}) as MeetingRecord;

function mediaApi(meetings: MeetingRecord[], call: CallView) {
  const repository = {
    meeting: async (workspace: string, id: string) => workspace === "default" ? meetings.find((entry) => entry.id === id) : undefined,
    meetingByCode: async (code: string) => meetings.find((entry) => entry.code === code),
  } as unknown as MeetRepository;
  const calls = {
    get: async () => call,
    participant: async () => ({ admission: "admitted" }),
    participants: async () => [],
    running: async () => undefined,
    history: async () => [],
  } as unknown as Calls;
  const api = createMeetMediaApi({
    repository, calls, capabilities: () => undefined, mediaApiAllowed: async () => true,
  });
  return api.capabilities.find((capability) => capability.definition.id === "meet.media.get")! as Capability<{ call?: string; meeting?: string }, MeetMediaOverview>;
}

const callFor = (meetingId: string) => ({
  id: "call-own", workspace: "default", origin: { type: MEETING_ORIGIN, id: meetingId },
  mode: "meeting", state: "active",
}) as CallView;

test("media API refuses a meeting that does not belong to the authorised call", async () => {
  const own = meeting("meeting-own", "Own meeting");
  const other = meeting("meeting-other", "Other meeting");
  const media = mediaApi([own, other], callFor(own.id));

  await assert.rejects(
    Promise.resolve(media.run({ call: callFor(own.id).id, meeting: other.id }, context)),
    (error: unknown) => {
      assert.equal((error as { code?: string }).code, "not_found");
      assert.match((error as Error).message, /does not belong/);
      return true;
    },
  );
});

test("media API still returns the meeting when the call origin matches", async () => {
  const own = meeting("meeting-own", "Own meeting");
  const media = mediaApi([own], callFor(own.id));

  const overview = await media.run({ call: "call-own", meeting: own.id }, context);
  assert.equal(overview.meeting?.id, own.id);
  assert.equal(overview.meeting?.title, own.title);
});

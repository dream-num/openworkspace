import { personInPerson } from "@open-workspace/core/agent-delegation";
import { callAfterMeetingCapabilities } from "@open-workspace/core/call-after-meeting";
import type { MeetingAccess } from "@open-workspace/core/call-after-meeting";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { Calls } from "@open-workspace/server-core/calls";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { MeetAfterMeetingOptions } from "./after-meeting.ts";
import { MEETING_ORIGIN } from "./service.ts";
import { texts } from "./texts.ts";

export function participated(member: Awaited<ReturnType<Calls["participant"]>>) {
  return (
    member &&
    member.joinedAt !== undefined &&
    ["admitted", "left"].includes(member.admission) &&
    member.role !== "guest" &&
    !member.agent
  );
}

const resourceType = "minutes.summary";
const unavailable = () => new WorkspaceError("not_found", "These meeting minutes are unavailable.");

export function minutesAccess(
  options: MeetAfterMeetingOptions,
  full: (ctx: ExecutionContext, summary: string) => Promise<boolean>,
) {
  const requests = options.requests?.();
  async function scope(context: ExecutionContext, summary: string): Promise<MeetingAccess | undefined> {
    if (await full(context, summary)) return "replay";
    if (await options.permissions?.()?.canReadBrief?.(context, summary)) return "minutes";
  }

  async function eligible(context: ExecutionContext, summary: string) {
    if (
      !personInPerson(context) ||
      !context.role ||
      context.role === "guest" ||
      !(await options.isOn(context.workspace))
    )
      throw unavailable();
    const source = options.minutesSource();
    const row = await source?.locate?.(context.workspace, summary);
    if (!row || row.owner === context.actor.id || !participated(await options.calls.participant(context, row.call)))
      throw unavailable();
    const call = await options.calls.get(context, row.call);
    if (call?.origin.type !== MEETING_ORIGIN || call.state !== "ended") throw unavailable();
    const meeting = await options.repository.meeting(context.workspace, call.origin.id);
    if (!meeting || meeting.calendarSchedule?.cancelled || meeting.host !== row.owner) throw unavailable();
    const current = await source?.forCalls?.(context.workspace, meeting.host, [row.call]);
    const entry = current?.find((entry) => entry.summary === summary);
    if (!entry) throw unavailable();
    return { meeting, revision: row.revision, transcriptOnly: entry.transcriptOnly };
  }

  function pending(context: ExecutionContext, summaries: Map<string, number>, stale = false) {
    return requests?.list(context, {
      role: "asker",
      states: ["waiting"],
      matching: (row) =>
        row.kind === "access" &&
        row.resource?.type === resourceType &&
        summaries.has(row.resource.id) &&
        ((row.payload as { revision: number }).revision !== summaries.get(row.resource.id)) === stale,
    });
  }

  requests?.registerAccess({
    type: resourceType,
    async route(context, { id }, action) {
      if (action !== "minutes" && action !== "replay") return;
      const { meeting, revision, transcriptOnly } = await eligible(context, id);
      const access = await scope(context, id);
      if (access === "replay" || access === action) return;
      const localization = await options.localization?.resolve({ workspace: context.workspace, user: meeting.host });
      const t = await texts({ localization });
      return {
        route: [[{ kind: "person", id: meeting.host }]],
        escalateToAdministrators: false,
        name: t(
          action === "minutes"
            ? "meet.minutesPost.title"
            : transcriptOnly
              ? "meet.minutesAccess.transcript"
              : "meet.minutesAccess.replay",
          {
            title: meeting.title || meeting.code,
          },
        ),
        payload: { revision, meeting: meeting.id },
      };
    },
    async withDecision(request, decider, decision, change) {
      if (decision === "decline") return change();
      const summary = request.resource?.id;
      const action = request.action;
      const permissions = options.permissions?.();
      if (
        !summary ||
        !permissions?.shareEvidence ||
        request.asker.kind !== "person" ||
        (action !== "minutes" && action !== "replay")
      )
        throw unavailable();
      const { id, name } = request.asker;
      const role = (await options.memberships?.roles?.(request.workspace, [id]))?.get(id);
      const { meeting, revision } = await eligible(
        {
          workspace: request.workspace,
          requestId: decider.requestId,
          channel: "automation",
          actor: { id, name, kind: "person" },
          role,
          scopes: ["read"],
        },
        summary,
      );
      const expected = request.payload as { revision: number; meeting: string };
      if (
        !personInPerson(decider) ||
        decider.actor.id !== meeting.host ||
        meeting.id !== expected.meeting ||
        revision !== expected.revision
      )
        throw unavailable();
      // Hold the meeting grant transaction through the conditional end of this person's request.
      let result: Awaited<ReturnType<typeof change>>;
      await permissions.shareEvidence(
        decider,
        summary,
        { user: id, shared: true, expectedRevision: revision, scope: action },
        async () => {
          const current = await options.repository.meeting(request.workspace, meeting.id);
          if (current?.host !== decider.actor.id || current.calendarSchedule?.cancelled) throw unavailable();
          result = await change();
          return result;
        },
      );
      return result!;
    },
    async approve() {
      // withDecision applies the grants only if the request was still waiting.
    },
  });
  const ask: Capability<{ summary: string; scope: MeetingAccess; message?: string }, { request: string }> = {
    definition: callAfterMeetingCapabilities.minutesRequest,
    async run(input, context) {
      if (!requests || !options.permissions?.()?.shareEvidence) throw unavailable();
      const { revision } = await eligible(context, input.summary);
      const current = new Map([[input.summary, revision]]);
      for (const stale of (await pending(context, current, true)) ?? []) await requests.cancel(context, stale.id);
      const [existing] = (await pending(context, current)) ?? [];
      if (existing) {
        if (existing.action !== input.scope) throw new WorkspaceError("conflict", "A different request is pending.");
        return { request: existing.id };
      }
      const message = input.message?.trim();
      const request = await requests.askAccess(
        context,
        { type: resourceType, id: input.summary },
        input.scope,
        message ? { message } : {},
      );
      if (!request) throw unavailable();
      return { request: request.id };
    },
  };
  return { scope, pending, ask };
}

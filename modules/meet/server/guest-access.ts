import { createHmac, randomUUID, timingSafeEqual } from "node:crypto";
import { join } from "node:path";
import type { AvatarStyle } from "@open-workspace/core/accounts";
import { API } from "@open-workspace/core/api";
import { callOver } from "@open-workspace/core/call";
import type { CallRecordingStatus } from "@open-workspace/core/call-artifacts";
import type { GuestLink, GuestLinkMode, GuestLinkPolicy } from "@open-workspace/core/call-management";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { memberPicture, memberPortraitIds, memberPortraitUrl } from "@open-workspace/core/member-portraits";
import { workspaceLink } from "@open-workspace/server-core/address";
import { meetingGuestPrefix } from "@open-workspace/server-core/calls";
import type { Calls } from "@open-workspace/server-core/calls";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import { sealer, secretKey } from "@open-workspace/server-core/config/secrets";
import type { LocalizationService } from "@open-workspace/server-core/localization";
import type { Memberships } from "@open-workspace/server-core/memberships";
import type { ServerContext } from "@open-workspace/server-core/module";
import type { OutboundMail } from "@open-workspace/server-core/outbound-mail";
import { BoundedRateLimiter, clientIpAddress, parseTrustedProxies } from "@open-workspace/server-core/transport";
import type { TrustedDomains } from "@open-workspace/server-core/trusted-domains";
import type { ExternalInviteRecord, MeetingRecord, MeetRepository } from "./repository.ts";
import { texts } from "./texts.ts";

interface GuestOptions {
  localization?: LocalizationService;
  now(): number;
  repository: MeetRepository;
  calls: Calls;
  memberships?: Memberships;
  trustedDomains(): TrustedDomains | undefined;
  mail(): OutboundMail | undefined;
  registry(): CapabilityRegistry | undefined;
  avatarStyle(workspace: string): Promise<AvatarStyle | undefined>;
  linkPolicy(workspace: string): Promise<GuestLinkPolicy>;
  enabled(workspace: string): Promise<boolean>;
}

interface Seat {
  workspace: string;
  invite: string;
  call: string;
  endpoint?: string;
  name: string;
  expires: number;
}
interface Entry {
  code: string;
  invite: string;
  name: string;
  password?: string;
}

// An instant invitation lasts one maximum RTC call. Scheduled meetings also cover that interval after their end.
const day = 86_400_000;
export const passExpiry = (invitedAt: number, end?: number) => Math.max(invitedAt, end ?? 0) + day;
const unavailable = () => new WorkspaceError("forbidden", "This guest invitation is unavailable.");
// Uploaded avatars require a workspace session. Only bundled portraits are safe to send to visitors.
const publicPortraits = new Set(memberPortraitIds.map(memberPortraitUrl));
const refused = { error: "unavailable" };

/** A visitor can use one invitation and one RTC seat. No account, session cookie or workspace token is issued. */
export function guestAccess(server: ServerContext, options: GuestOptions) {
  const { repository, calls, memberships, now } = options;
  const key = (purpose: string) =>
    createHmac("sha256", secretKey(server.config.secretKey, join(server.config.data, "secret.key")))
      .update("meet.visitor." + purpose)
      .digest();
  const sessions = sealer(() => key("seat"));
  let passwordKey: Buffer | undefined;
  // A new invitation id rotates the passcode. The database, API results and invitation events never hold the password.
  const password = (invite: ExternalInviteRecord) =>
    createHmac("sha256", (passwordKey ??= key("passcode")))
      .update(JSON.stringify([invite.workspace, invite.meeting, invite.id, invite.email]))
      .digest("hex")
      .slice(0, 10);
  const read = <T>(work: () => Promise<T>) =>
    memberships?.withTransactionReads ? memberships.withTransactionReads(work) : work();

  function pass(meeting: MeetingRecord, invite: ExternalInviteRecord) {
    const link = workspaceLink(server.config, `/#/meet-guest/${meeting.code}/${invite.id}`);
    return { link, password: password(invite), id: invite.id };
  }

  async function allowed(meeting: MeetingRecord) {
    return (
      meeting.guests &&
      (await options.enabled(meeting.workspace)) &&
      (await server.isOn(meeting.workspace, { fresh: true }))
    );
  }

  // A shared invitation can seat several people. Its public token never appears in a participant id.
  const sharedToken = (id: string) => createHmac("sha256", key("shared-link")).update(id).digest("hex");
  const sharedPassword = (id: string) =>
    createHmac("sha256", key("shared-password")).update(id).digest("hex").slice(0, 10);

  async function policy(meeting: MeetingRecord): Promise<GuestLinkPolicy> {
    const settings = await options.linkPolicy(meeting.workspace);
    const link = meeting.guestLink;
    return {
      ...settings,
      available: meeting.guests && settings.available,
      ...(link && now() < link.expiresAt && { mode: link.mode }),
    };
  }

  function invitation(meeting: MeetingRecord): GuestLink {
    const link = meeting.guestLink!;
    return {
      mode: link.mode,
      expiresAt: link.expiresAt,
      link: workspaceLink(server.config, `/#/meet-guest/${meeting.code}/${sharedToken(link.id)}/${link.mode}`),
      ...(link.mode === "password" && { password: sharedPassword(link.id) }),
    };
  }

  async function valid(meeting: MeetingRecord, id: string): Promise<GuestLinkMode | undefined> {
    if (id.startsWith("link:")) {
      const link = meeting.guestLink;
      if (!link || !id.startsWith(`link:${link.id}:`) || !(await server.isOn(meeting.workspace, { fresh: true })))
        return;
      const current = await policy(meeting);
      if (!current.available || !current.mode || (current.mode === "open" && !current.openAllowed)) return;
      return current.mode;
    }
    if (!(await allowed(meeting))) return;
    const invite = await repository.externalInviteById(meeting.workspace, meeting.id, id);
    if (!invite?.passExpiresAt || now() >= invite.passExpiresAt) return;
    await options.trustedDomains()?.checkAddress(meeting.workspace, invite.email, "invite");
    return "password";
  }

  function matches(entered: string | undefined, expected: string) {
    const actual = Buffer.from(entered?.trim().toLowerCase() ?? "");
    return actual.length === expected.length && timingSafeEqual(actual, Buffer.from(expected));
  }

  async function visitorId(meeting: MeetingRecord, invite: string, entered?: string) {
    if (invite.length === 64) {
      const link = meeting.guestLink;
      if (!link || !matches(invite, sharedToken(link.id))) throw unavailable();
      if (link.mode === "password" && !matches(entered, sharedPassword(link.id))) throw unavailable();
      return `link:${link.id}:${randomUUID()}`;
    }
    const record = await repository.externalInviteById(meeting.workspace, meeting.id, invite);
    if (!record || !matches(entered, password(record))) throw unavailable();
    return invite;
  }

  async function inviteGuest(
    context: ExecutionContext,
    id: string,
    address: string,
    event?: { end?: number; previous?: string },
  ) {
    return read(async () => {
      const workspace = context.workspace;
      if (!(await options.enabled(workspace))) return;
      const meeting = await repository.meeting(workspace, id);
      if (
        !meeting ||
        !(await allowed(meeting)) ||
        (meeting.host !== context.actor.id && !meeting.cohosts.includes(context.actor.id))
      )
        throw unavailable();
      const email = address.trim().toLowerCase();
      await options.trustedDomains()?.checkAddress(workspace, email, "invite");
      const existing = await repository.externalInviteByEmail(workspace, id, email);
      // Retiming a Calendar event must not restore an invitation the host revoked in Meet.
      if (event?.previous && existing?.id !== event.previous) return;
      const invitedAt = now();
      const invite = {
        workspace,
        meeting: id,
        email,
        id: existing?.id ?? randomUUID(),
        name: existing?.name,
        invitedBy: context.actor.id,
        invitedAt,
        passExpiresAt: passExpiry(invitedAt, event?.end ?? meeting.end ?? meeting.start),
      };
      await repository.putExternalInvite(invite);
      return pass(meeting, invite);
    });
  }

  async function withdrawGuest(workspace: string, meeting: string, email: string, id: string) {
    await read(async () => {
      const invite = await repository.externalInviteByEmail(workspace, meeting, email);
      if (invite?.id === id) await repository.revokeExternalInvite(workspace, meeting, email, now());
    });
  }

  async function prepareEmail(meeting: MeetingRecord) {
    if (!(await allowed(meeting))) throw unavailable();
    const send = await options.mail()?.prepare?.(meeting.workspace);
    if (!send) throw new WorkspaceError("not_configured", "Configure outgoing mail to invite visitors.");
    const t = await texts({
      localization: await options.localization?.resolve({ workspace: meeting.workspace }).catch(() => undefined),
    });
    return async (invite: ExternalInviteRecord) => {
      const guest = pass(meeting, invite);
      await send({
        to: invite.email,
        subject: t("meet.guestMail.title"),
        text: [
          meeting.title,
          guest.link,
          t("meet.guestMail.passcode", { password: guest.password }),
          t("meet.guestMail.instructions"),
        ]
          .filter(Boolean)
          .join("\n"),
      });
    };
  }

  // Show the same recording notice as the signed-in client, without exposing artifact or account details.
  let recordingInstalled: boolean | undefined;
  async function recordingState(context: ExecutionContext, call: string) {
    const registry = options.registry();
    if (!registry) return;
    recordingInstalled ??= registry.definitions().some((definition) => definition.id === "recording.call.get");
    if (!recordingInstalled) return;
    const status = (await registry.execute("recording.call.get", { call }, context)) as CallRecordingStatus;
    if (!status.recording) return;
    const { state, mode, notes } = status.recording;
    return { state, mode, notes };
  }

  const identity = (seat: Pick<Seat, "workspace" | "invite" | "name">, requestId: string): ExecutionContext => ({
    workspace: seat.workspace,
    actor: { id: meetingGuestPrefix + seat.invite, name: seat.name, kind: "person" },
    channel: "page",
    scopes: ["read", "write"],
    role: "guest",
    requestId,
  });
  const path = `${API}/meet-guests`;
  const proxies = parseTrustedProxies(server.config.trustedProxies ?? []);
  const limiter = new BoundedRateLimiter({ windowMs: 60_000, maxBuckets: 10_000 });
  server.app.post<{ Body: Entry }>(
    `${path}/join`,
    {
      bodyLimit: 2048,
      schema: {
        body: {
          type: "object",
          additionalProperties: false,
          required: ["code", "invite", "name"],
          properties: {
            code: { type: "string", pattern: "^[a-z]{3}-[a-z]{4}-[a-z]{3}$" },
            invite: { type: "string", pattern: "^(?:[a-f0-9-]{36}|[a-f0-9]{64})$" },
            name: { type: "string", minLength: 1, maxLength: 80 },
            password: { type: "string", minLength: 1, maxLength: 64 },
          },
        },
      },
    },
    async (request, reply) => {
      reply.header("Cache-Control", "no-store");
      const { code, invite, name, password: entered } = request.body;
      const ip = clientIpAddress(request.raw, proxies);
      const limit = limiter.checkMany([
        { key: "ip:" + ip, limit: 30 },
        { key: "invite:" + invite + (invite.length === 64 ? ":" + ip : ""), limit: 10 },
      ]);
      if (!limit.allowed) return reply.code(429).send(refused);
      if (!name.trim() || /[\p{Cc}\p{Cf}]/u.test(name)) return reply.code(400).send(refused);
      try {
        const meeting = await repository.meetingByCode(code);
        if (!meeting) throw unavailable();
        const id = await visitorId(meeting, invite, entered);
        if (!(await valid(meeting, id))) throw unavailable();
        const visitor = { workspace: meeting.workspace, invite: id, name: name.trim() };
        const context = identity(visitor, request.id);
        const origin = { type: "meet.meeting", id: meeting.id };
        const call =
          (await calls.running(meeting.workspace, origin)) ??
          (await calls.start(context, { origin, mode: "meeting", title: meeting.title }));
        const answer = await calls.join(context, call.id, { clientKind: "page" });
        const seat: Seat = { ...visitor, call: call.id, endpoint: answer.endpoint, expires: now() + day };
        return { join: answer, token: sessions.seal(JSON.stringify(seat)) };
      } catch {
        return reply.code(403).send(refused);
      }
    },
  );

  for (const action of ["status", "resume", "leave"] as const) {
    server.app.post<{ Body: { token: string } }>(
      `${path}/${action}`,
      {
        bodyLimit: 2048,
        schema: {
          body: {
            type: "object",
            additionalProperties: false,
            required: ["token"],
            properties: { token: { type: "string", maxLength: 1536 } },
          },
        },
      },
      async (request, reply) => {
        reply.header("Cache-Control", "no-store");
        try {
          const seat: Seat = JSON.parse(sessions.open(request.body.token));
          const context = identity(seat, request.id);
          if (seat.expires <= now() || !calls.snapshot || !calls.leave) throw unavailable();
          if (action === "leave") {
            await calls.leave(context, seat.call, seat.endpoint);
            return { left: true };
          }
          const snapshot = await calls.snapshot(context, seat.call);
          const self = snapshot.participants.find((p) => p.id === snapshot.you.participant);
          if (
            callOver(snapshot.call.state) ||
            self?.role !== "guest" ||
            !["admitted", "waiting"].includes(self.admission)
          )
            throw unavailable();
          if (action === "resume") {
            if (self.admission !== "admitted") throw unavailable();
            const answer = await calls.join(context, seat.call, { clientKind: "page", endpoint: seat.endpoint });
            return { join: answer, token: sessions.seal(JSON.stringify({ ...seat, endpoint: answer.endpoint })) };
          }
          const style = self.admission === "admitted" ? await options.avatarStyle(seat.workspace) : undefined;
          const participants = snapshot.participants
            .filter((p) => p.admission === "admitted" || p.id === self.id)
            .map(({ id, user, kind, role, admission }) => {
              const picture =
                self.admission === "admitted" && kind !== "agent" && !user.id.startsWith(meetingGuestPrefix)
                  ? memberPicture(user.id, user.picture, style)
                  : undefined;
              const visible = { name: user.name, ...(picture && publicPortraits.has(picture) ? { picture } : {}) };
              return { id, user: visible, role, admission };
            });
          const listening = snapshot.call.listening?.map(({ participant, notes }) => ({ participant, notes }));
          const recording =
            self.admission === "admitted" ? await recordingState(context, seat.call).catch(() => undefined) : undefined;
          return {
            call: { listening, recording },
            you: { participant: self.id, actions: snapshot.you.actions },
            participants,
          };
        } catch {
          return reply.code(403).send(refused);
        }
      },
    );
  }
  return { policy, invitation, valid, inviteGuest, withdrawGuest, prepareEmail, enabled: options.enabled };
}

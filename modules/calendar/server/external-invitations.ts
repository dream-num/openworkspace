import { appointmentMeetingType } from "@open-workspace/calendar-contracts/booking";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { writeItip } from "@open-workspace/intl/icalendar";
import { epochMilliseconds } from "@open-workspace/intl/time";
import type { ITimeService } from "@open-workspace/intl/time";
import type { AppointmentMeetings } from "@open-workspace/server-core/calls";
import type { LocalizationService } from "@open-workspace/server-core/localization";
import type { Memberships } from "@open-workspace/server-core/memberships";
import type { OutboundMail } from "@open-workspace/server-core/outbound-mail";
import type { TrustedDomains } from "@open-workspace/server-core/trusted-domains";
import type { EventRecord } from "./repository.ts";
import { texts } from "./texts.ts";

interface Options {
  localization?: LocalizationService;
  memberships?: Memberships;
  time: ITimeService;
  mail(): OutboundMail | undefined;
  meetings(): AppointmentMeetings | undefined;
  trustedDomains(): TrustedDomains | undefined;
  sender(workspace: string): Promise<string | undefined>;
}

export function externalAddresses(addresses: string[]) {
  return [...new Set(addresses.map((email) => email.toLowerCase()))].sort();
}

function eventEnd(event: EventRecord, clock: ITimeService) {
  const { time, recurrence } = event.series;
  if (recurrence && event.lastAt !== null) return event.lastAt;
  if (time.kind === "instant") return epochMilliseconds(time.end);
  if (time.kind === "zoned") {
    const end = clock.toInstant(time.end, time.timeZone, time.dst).instant;
    if (end) return epochMilliseconds(end);
  }
  return event.lastAt ?? undefined;
}

const meetingOf = (event?: EventRecord) => event?.attachments.find((item) => item.type === appointmentMeetingType)?.id;

export async function withdrawGuests(
  meet: AppointmentMeetings | undefined,
  workspace: string,
  guests: EventRecord["guestInvites"],
) {
  for (const guest of guests ?? []) {
    await meet?.withdrawGuest?.(workspace, guest.meeting, guest.email, guest.id);
  }
}

/** Resolve the mail route before taking Calendar's write lock. Queue separate sealed messages inside it. */
export function externalInvitations(options: Options) {
  async function prepare(context: ExecutionContext, before?: EventRecord, after?: EventRecord) {
    if (!before?.externalAttendees?.length && !after?.externalAttendees?.length && !before?.guestInvites?.length)
      return;
    const previous = before?.externalAttendees ?? [],
      next = after?.externalAttendees ?? [];
    const meeting = meetingOf(after);
    const withdrawn =
      before?.guestInvites?.filter(
        (guest) => guest.meeting !== meeting || (previous.includes(guest.email) && !next.includes(guest.email)),
      ) ?? [];
    const cancelled = previous.filter((email) => !next.includes(email));
    const changed = meetingOf(before) !== meeting || JSON.stringify(before?.series) !== JSON.stringify(after?.series);
    const invited = next.filter((email) => changed || !previous.includes(email));
    const recipients = [...cancelled, ...invited];
    const event = after ?? before!;
    const workspace = context.workspace;
    const meet = options.meetings();
    const revoke = async () => {
      await withdrawGuests(meet, workspace, withdrawn);
      if (after?.guestInvites) after.guestInvites = after.guestInvites.filter((entry) => !withdrawn.includes(entry));
    };
    if (!recipients.length) return revoke;
    if (context.role === "guest")
      throw new WorkspaceError("forbidden", "Only members may send external calendar invitations.");
    await options.trustedDomains()?.checkAddresses(workspace, recipients, "invite");
    const send = await options.mail()?.prepare?.(workspace);
    if (!send) throw new WorkspaceError("not_configured", "Configure outgoing mail to invite external guests.");
    const t = await texts({ localization: await options.localization?.resolve({ workspace }).catch(() => undefined) });
    const person = (await options.memberships?.people(workspace, [event.createdBy]))?.[0];
    const address = person?.email || (await options.sender(workspace));
    if (!address) throw new WorkspaceError("not_configured", "Calendar invitations need an organizer email address.");
    return async () => {
      await revoke();
      for (const email of recipients) {
        const cancel = cancelled.includes(email);
        const method = cancel ? "CANCEL" : "REQUEST";
        const source = cancel ? before! : after!;
        const { series, title, location } = source;
        const previous = before?.guestInvites?.find((entry) => entry.meeting === meeting && entry.email === email)?.id;
        const guest =
          !cancel && meeting
            ? await meet?.inviteGuest?.(context, meeting, email, { end: eventEnd(source, options.time), previous })
            : undefined;
        if (guest && meeting && after) {
          after.guestInvites = [
            ...(after.guestInvites ?? []).filter((entry) => entry.email !== email),
            { meeting, email, id: guest.id },
          ];
        }
        const description = [
          source.description,
          ...(guest ? [guest.link, t("calendar.bookMail.passcode", { password: guest.password })] : []),
        ]
          .filter(Boolean)
          .join("\n");
        const zone = series.time.kind === "zoned" ? series.time.timeZone : "";
        const when = [series.time.start, "–", series.time.end, zone].filter(Boolean).join(" ");
        await send({
          to: email,
          subject: t(cancel ? "calendar.invitationMail.cancelled" : "calendar.invitationMail.subject", {
            title: title.replace(/[\r\n]+/g, " "),
          }),
          text: [title, when, location, description].filter(Boolean).join("\n"),
          calendar: {
            method,
            content: writeItip({
              method,
              productId: "-//Open Workspace//Calendar//EN",
              stamp: options.time.now(),
              series,
              sequence: after?.version ?? event.version + 1,
              summary: title,
              description,
              location,
              organizer: { address, name: person?.name },
              attendees: [{ address: email }],
            }),
          },
        });
      }
    };
  }

  return {
    prepare,
    withdraw: (event: EventRecord) => withdrawGuests(options.meetings(), event.workspace, event.guestInvites),
  };
}

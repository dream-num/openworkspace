import { parseMailPartAnchorQuery } from "@open-workspace/mail-contracts";
import type { Mailbox, MailFolder, MailPartAnchor } from "@open-workspace/mail-contracts";

export type View = MailFolder | "search" | "label";
export interface Place {
  mailbox?: string;
  view: View;
  query: string;
  label?: string;
  message?: string;
  anchor?: MailPartAnchor;
  anchorRevision?: string;
  anchorPassageId?: string;
}
const views: View[] = ["inbox", "sent", "drafts", "all", "spam", "trash", "search", "label"];
export const LAST_MAILBOX = "ow-mail.lastMailbox";
export function splitRouteQuery(route: string): [string, string] {
  const q = route.indexOf("?");
  return q < 0 ? [route, ""] : [route.slice(0, q), route.slice(q + 1)];
}

function safeDecode(value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

export function placeOf(route: string): Place {
  const [rawPath, rawQuery] = splitRouteQuery(route);
  const [, , mailbox, view, ...rest] = rawPath.split("/");
  if (mailbox === "message" && view) {
    const messageId = safeDecode(view);
    const parsed = parseMailPartAnchorQuery(rawQuery, { messageId });
    const explicitMailbox =
      parsed.anchor?.mailboxId || new URLSearchParams(rawQuery).get("mailbox")?.trim() || undefined;
    return {
      mailbox: explicitMailbox,
      view: "all",
      query: "",
      message: messageId,
      ...(parsed.anchor ? { anchor: parsed.anchor } : {}),
      ...(parsed.revision ? { anchorRevision: parsed.revision } : {}),
      ...(parsed.passageId ? { anchorPassageId: parsed.passageId } : {}),
    };
  }
  const known = views.includes(view as View) ? (view as View) : "inbox";
  const decodedMailbox = mailbox ? safeDecode(mailbox) : undefined;
  const attachAnchor = (base: Place): Place => {
    if (!base.message || !rawQuery) return base;
    const parsed = parseMailPartAnchorQuery(rawQuery, { mailboxId: base.mailbox, messageId: base.message });
    return {
      ...base,
      ...(parsed.anchor ? { anchor: parsed.anchor } : {}),
      ...(parsed.revision ? { anchorRevision: parsed.revision } : {}),
      ...(parsed.passageId ? { anchorPassageId: parsed.passageId } : {}),
    };
  };
  if (known === "search")
    return attachAnchor({
      mailbox: decodedMailbox,
      view: known,
      query: safeDecode(rest[0] ?? ""),
      ...(rest[1] ? { message: safeDecode(rest[1]) } : {}),
    });
  if (known === "label")
    return attachAnchor({
      mailbox: decodedMailbox,
      view: known,
      query: "",
      label: safeDecode(rest[0] ?? ""),
      ...(rest[1] ? { message: safeDecode(rest[1]) } : {}),
    });
  return attachAnchor({
    mailbox: decodedMailbox,
    view: known,
    query: "",
    ...(rest[0] ? { message: safeDecode(rest[0]) } : {}),
  });
}
export function routeOf(place: Place): string {
  const base = `#/mail/${encodeURIComponent(place.mailbox ?? "")}/${place.view}`;
  const withQuery =
    place.view === "search"
      ? `${base}/${encodeURIComponent(place.query)}`
      : place.view === "label"
        ? `${base}/${encodeURIComponent(place.label ?? "")}`
        : base;
  return place.message ? `${withQuery}/${encodeURIComponent(place.message)}` : withQuery;
}
export function selectMailbox(place: Place, mailboxes: Mailbox[] | undefined, me: string) {
  const remembered =
    typeof localStorage === "undefined" ? undefined : (localStorage.getItem(`${LAST_MAILBOX}.${me}`) ?? undefined);
  const primary =
    mailboxes?.find((item) => item.primary && item.state !== "reconnect" && item.rights.sendAs) ??
    mailboxes?.find((item) => item.kind === "personal" && item.state !== "reconnect" && item.rights.sendAs);
  const address =
    place.mailbox ||
    (mailboxes?.some((item) => item.address === remembered && item.rights.read && item.state !== "reconnect")
      ? remembered
      : (primary?.address ?? mailboxes?.find((item) => item.rights.read)?.address ?? mailboxes?.[0]?.address));
  return { address, primary };
}

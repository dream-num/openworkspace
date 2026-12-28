import { WorkspaceError } from "@open-workspace/core/errors";

// An authorized record can embed a card or preview owned by a different app. Project
// individual response shapes before serialization so new fields are private by default.
export const personalReads: Record<string, string[]> = {
  drive: ["drive.file.list", "drive.file.search", "drive.file.read"],
  calendar: ["calendar.event.list", "calendar.event.get"],
  mail: ["mail.mailbox.list", "mail.message.search"],
  chat: ["chat.message.search", "chat.message.list", "chat.message.get"],
};

function object(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value))
    throw new WorkspaceError("unavailable", "Unexpected source response.");
  return value as Record<string, unknown>;
}

function fields(value: unknown, keys: string[]) {
  const record = object(value);
  return Object.fromEntries(
    keys.filter((key) => ["string", "number", "boolean"].includes(typeof record[key])).map((key) => [key, record[key]]),
  );
}

function rows(value: unknown, project: (item: unknown) => unknown) {
  if (!Array.isArray(value)) throw new WorkspaceError("unavailable", "Unexpected source page.");
  return value.map(project);
}

const file = (item: unknown) => fields(item, ["id", "name", "kind", "parentId", "modifiedAt"]);
const message = (item: unknown) => fields(item, ["id", "conversation", "thread", "position", "sentAt", "text"]);
function event(item: unknown) {
  const time = object(item).time;
  return {
    ...fields(item, ["id", "event", "calendar", "title", "location", "start", "end", "busy", "recurring"]),
    ...(time ? { time: fields(time, ["kind", "start", "end", "timeZone"]) } : {}),
  };
}

export function personalResult(capability: string, result: unknown): unknown {
  switch (capability) {
    case "drive.file.list":
      return rows(result, file);
    case "drive.file.search":
      return { ...fields(result, ["nextCursor"]), files: rows(object(result).files, file) };
    case "drive.file.read":
      if (typeof result === "string") return result;
      break;
    case "chat.message.get":
      return message(result);
    case "chat.message.list":
      return {
        ...fields(result, ["older", "newer", "firstPosition"]),
        messages: rows(object(result).messages, message),
      };
    case "chat.message.search":
      return { ...fields(result, ["cursor"]), results: rows(object(result).results, message) };
    case "calendar.event.get":
      return event(result);
    case "calendar.event.list": {
      const page = object(result);
      return page.series ? { series: rows(page.series, event) } : { occurrences: rows(page.occurrences, event) };
    }
    case "mail.mailbox.list":
      return { mailboxes: rows(object(result).mailboxes, (item) => fields(item, ["address", "name"])) };
    case "mail.message.search":
      return {
        ...fields(result, ["position", "total"]),
        messages: rows(object(result).messages, (item) =>
          fields(item, ["id", "threadId", "subject", "receivedAt", "preview", "unread"]),
        ),
      };
  }
  throw new WorkspaceError("forbidden", "This source is unavailable in a personal conversation.");
}

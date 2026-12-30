import type { ExecutionContext } from "@open-workspace/core/context";
import { directoryChanged } from "@open-workspace/core/directory-admin";
import type { DirectoryList } from "@open-workspace/core/directory-admin";
import type { Events } from "@open-workspace/server-core/events";

export function notifyDirectory(events: Events | undefined, context: ExecutionContext, ...lists: DirectoryList[]) {
  return events?.publish(context, directoryChanged.type, { lists });
}

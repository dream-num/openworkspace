import { workspaceOrigin } from "@open-workspace/client-core/server";
import { MEETING_CODE } from "@open-workspace/core/meeting-code";

/** Only a direct Google Meet URL may use the external meeting treatment. */
export function googleMeeting(url?: string): boolean {
  const code = url?.match(/^https:\/\/meet\.google\.com\/([^/?#]+)\/?(?:[?#]\S*)?$/i)?.[1];
  return !!code && MEETING_CODE.test(code);
}

export function workspaceMeeting(url: string): boolean {
  const origin =
    !url.startsWith("#") && [workspaceOrigin(), location.origin].find((base) => url.startsWith(base + "/#"));
  const hash = origin ? url.slice(origin.length + 1) : url;
  return hash.startsWith("#/meet/") && MEETING_CODE.test(hash.slice(7).split("?")[0]);
}

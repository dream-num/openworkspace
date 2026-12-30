/*
 * What the page and the desktop client say to each other where the client stands between the page and the workspace
 * (decision 0150). The client serves the page from an address of this computer. It gives what it kept where nothing
 * answers, and holds the changes that were not sent, so that a document can be opened and edited without a network.
 * The client's side is `apps/desktop/client/src/gate/`.
 */

/** The name of the `<meta>` that the client adds to the page. Its content is the workspace's own address. */
export const CLIENT_META = "open-workspace-client";
/** What a page is called at the client, in its address. Its own line is opened under the same name. */
export const CLIENT_NAME = "client";
/** The page's own line to the client, a WebSocket. */
export const CLIENT_LINE = "/client/line";

/** What waits to be sent, in the editor's words. The client looks only at whether anything waits in it. */
export type UnsentRecord = object;

/** What a page says. A message carries a number `n` beside this, and is answered under it. */
export type ToClient =
  /** The page's place for a document, and what waits there. No other page has it for as long as this one is there. */
  | { take: string }
  /** Whether something else waits for this document that no page has. */
  | { more: string }
  | {
      /** Changes of a document as the workspace said them. */
      changes?: { unit: string; revision: number; change: object }[];
      /** What waits in a place, or `null` where nothing does any more. */
      unsent?: { slot: string; record: UnsentRecord | null }[];
    };
export interface FromClient {
  n: number;
  /** Whether it is on the computer now. */
  ok: boolean;
  slot?: string;
  record?: UnsentRecord;
  more?: boolean;
}

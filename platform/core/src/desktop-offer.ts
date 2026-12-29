import type { CapabilityDefinition } from "./capability.ts";

/*
 * The page offers the desktop client to each person once. Whether that is settled belongs to the account and not to a
 * browser, so that who answered in one is not asked again in another. The client itself is in desktop.ts.
 */

/** `open`: not settled yet. `answered`: the person took or declined it. `connected`: they connected a client once. */
export const desktopOfferStates = ["open", "answered", "connected"] as const;
export type DesktopOfferState = (typeof desktopOfferStates)[number];
/** Where the state is kept: a setting of the person's own, the same in each of their organizations. */
export const DESKTOP_OFFER = "identity.desktopOffer";

export interface DesktopOffer {
  /** Whether the organization lets its people use the client at all. */
  allowed: boolean;
  state: DesktopOfferState;
}

const ONLY_THE_PAGE = "It is about a card that only the page shows, and only the person who sees it answers it.";
const offer = {
  version: 1,
  module: "identity",
  execution: "inline",
  openWorld: false,
  idempotent: true,
  channels: ["http"],
  leftOut: { mcp: ONLY_THE_PAGE, cli: ONLY_THE_PAGE, automation: ONLY_THE_PAGE },
  input: { type: "object", additionalProperties: false, properties: {} },
  output: {
    type: "object",
    additionalProperties: false,
    required: ["allowed", "state"],
    properties: {
      allowed: { type: "boolean", description: "Whether the organization lets its people use the desktop client." },
      state: {
        type: "string",
        enum: [...desktopOfferStates],
        description: "Whether the person answered the offer, or connected a desktop client on any computer.",
      },
    },
  },
} as const;

export const desktopOfferCapabilities = {
  get: {
    ...offer,
    id: "identity.desktop.offer.get",
    kind: "query",
    effect: "none",
    requires: { scopes: ["read"] },
    acts: [{ act: "read", resource: "identity.account" }],
    description:
      "Reads whether the page still offers the desktop client to the signed-in person: whether their organization allows the client, and whether they answered the offer or connected a client before, in any browser.",
  },
  answer: {
    ...offer,
    id: "identity.desktop.offer.answer",
    kind: "command",
    effect: "write",
    requires: { scopes: ["write"] },
    acts: [{ act: "edit", resource: "identity.account" }],
    description:
      "Keeps that the signed-in person answered the page's offer of the desktop client, whichever answer they gave, so that no browser shows it to them again, and answers with the state.",
  },
} satisfies Record<string, CapabilityDefinition>;

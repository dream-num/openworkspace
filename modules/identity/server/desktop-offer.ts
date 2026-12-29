import type { ConfigDefinition } from "@open-workspace/core/configuration";
import type { ExecutionContext } from "@open-workspace/core/context";
import { DESKTOP_AGENT } from "@open-workspace/core/desktop";
import { DESKTOP_OFFER, desktopOfferCapabilities, desktopOfferStates } from "@open-workspace/core/desktop-offer";
import type { DesktopOffer, DesktopOfferState } from "@open-workspace/core/desktop-offer";
import { isWorkspaceError, WorkspaceError } from "@open-workspace/core/errors";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { ConfigurationService } from "@open-workspace/server-core/config/service";
import type { AccountsRepository } from "./repository.ts";

/*
 * Whether the page still offers the desktop client to a person. It is settled once: by their answer, or by the first
 * client they connect.
 */
export const desktopOfferSetting: ConfigDefinition = {
  key: DESKTOP_OFFER,
  version: 1,
  type: "enum",
  options: [...desktopOfferStates],
  optionLabels: { open: "Not answered", answered: "Answered", connected: "Connected a desktop app" },
  default: "open",
  scopes: ["user"],
  effect: "live",
  label: "Offer of the desktop app",
  description:
    "Whether the page still offers the desktop app to this person. It asks once, and never someone who has connected the app.",
};

export function desktopOffers(options: {
  repository: AccountsRepository;
  configuration?: ConfigurationService;
  /** Whether the organization lets its people use the client. */
  allowed(organization: string): Promise<boolean>;
}) {
  const { repository, configuration } = options;

  async function settle(user: string, state: Exclude<DesktopOfferState, "open">) {
    if (!configuration) return;
    const { value = "open", version } = await configuration.stored(DESKTOP_OFFER, "user", { user });
    if (value === state || value === "connected") return;
    await configuration
      .change(DESKTOP_OFFER, "user", { user }, { value: state, expectedVersion: version, actor: user })
      .catch((error: unknown) => {
        // Two tabs or computers at once: every change settles it, so the other one has.
        if (!isWorkspaceError(error) || error.code !== "conflict") throw error;
      });
  }
  async function read(user: string): Promise<DesktopOfferState> {
    const state = await configuration?.value<DesktopOfferState>(DESKTOP_OFFER, { user });
    if (state && state !== "open") return state;
    // Someone who is signed in on a client has one, also where it was connected before this was kept.
    const sessions = await repository.sessionsOf(user, Date.now());
    return sessions.some((entry) => entry.userAgent?.startsWith(`${DESKTOP_AGENT}/`)) ? "connected" : "open";
  }
  function person(context: ExecutionContext) {
    if (context.delegation || context.actor.kind !== "person" || context.actor.agent)
      throw new WorkspaceError("forbidden", "The desktop app is offered to people, and only they answer.");
    return context.actor.id;
  }
  async function view(context: ExecutionContext): Promise<DesktopOffer> {
    const user = person(context);
    return { allowed: await options.allowed(context.workspace), state: await read(user) };
  }

  return {
    /** A client was connected. That it cannot be kept does not undo the connection. */
    connected: (user: string) => settle(user, "connected").catch(() => undefined),
    capabilities: [
      { definition: desktopOfferCapabilities.get, run: (_input, context) => view(context) },
      {
        definition: desktopOfferCapabilities.answer,
        async run(_input, context) {
          await settle(person(context), "answered");
          return view(context);
        },
      },
    ] satisfies Capability[],
  };
}

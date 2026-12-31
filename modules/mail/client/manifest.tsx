import { currentSession, session, sessionScope, subscribeSession } from "@open-workspace/client-core/account";
import type { AppManifest, AppPageProps } from "@open-workspace/client-core/apps";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { registerPersonAction } from "@open-workspace/client-core/people/actions";
import { Mail } from "@open-workspace/client-core/ui/icons";
import { lazy, useState } from "react";
import type * as Opening from "./opening";
import type WebMail from "./WebMail";

// A sign-out can happen outside Mail. The next account must never inherit snapshots.
let priorOwner = sessionScope(currentSession());
subscribeSession(() => {
  const session = currentSession();
  if (!session) return;
  const owner = sessionScope(session);
  const previous = priorOwner;
  priorOwner = owner;
  if (owner && (!previous || previous === owner)) return;
  void import("./snapshots").then(({ discardMail }) => discardMail(owner)).catch(() => {});
});

registerMessages(
  "mail",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

registerPersonAction({
  id: ["mail", "send"].join("."),
  service: "mail",
  order: 20,
  label: "mail.personAction.sendEmail",
  icon: Mail,
  available: async () => {
    const { mailApi } = await import("./api");
    return (await mailApi.mailboxes()).some((box) => box.rights.sendAs && box.state !== "reconnect");
  },
  applies: (entry) => (entry.kind === "person" || entry.kind === "group") && Boolean(entry.email),
  run: (entry) => {
    if (!entry.email) return;
    window.location.hash = `#/mail?composeTo=${encodeURIComponent(entry.email)}`;
  },
});

const ChatRail = lazy(() => import("./MailSidebar"));

// A direct link already names the app. Overlap its chunk and access checks with shell startup.
const LazyMail = lazy(() => import("./WebMail"));
let ready: typeof WebMail | undefined;
let opening: typeof Opening | undefined;
if (typeof window !== "undefined" && /^#\/mail(?:[/?]|$)/.test(window.location.hash)) {
  const entry = window.location.hash;
  void Promise.all([session(), import("./opening")])
    .then(async ([who, start]) => {
      if (
        entry !== window.location.hash ||
        who !== currentSession() ||
        !sessionScope(who) ||
        who?.servicesOff?.includes("mail")
      )
        return;
      opening = start;
      // Let the small access request get ahead of the UI chunks. A mounted page never
      // waits for this hint: LazyMail can still start its own import immediately.
      await start.prepareMail();
      if (entry !== window.location.hash || who !== currentSession()) return;
      ready = (await import("./WebMail")).default;
    })
    .catch(() => {});
}

function MailPage(props: AppPageProps) {
  // Keep the component type stable even when the import finishes after mount.
  const [Page] = useState(() => ready ?? LazyMail);
  return <Page {...props} />;
}

// A copied Chat link and a new tab open standalone. Only a visit through Mail carries its rail.
function MailCompanionRail() {
  const [fromMail] = useState(() => history.state?.mailRail === true);
  return fromMail ? <ChatRail /> : null;
}

/**
 * Mail: Web Mail (E2), laid out as Gmail (docs/ui/mail.md), on the organization's mail server through Mail's
 * capabilities. Its page loads when it is opened: `#/mail/<mailbox>/<folder>`.
 */
export const mail: AppManifest = {
  id: "mail",
  composeShared: async (draft) => (await import("./sharedMail")).composeShared(draft),
  name: "Mail",
  color: "#d93025",
  icon: Mail,
  description: "Email for your organization: conversations, labels and search.",
  startPage: true,
  widgets: { "mail.inbox": { View: lazy(() => import("./InboxWidget")) } },
  offered: async ({ refresh }) => {
    const { mailApi, canAddMailbox } = await import("./api");
    const entry = !refresh ? opening?.forEntry() : undefined;
    // A connected or shared mailbox remains useful even when adding new accounts is disabled.
    if ((await (entry?.boxes ?? mailApi.mailboxes())).length) return true;
    return canAddMailbox(await (entry?.status ?? mailApi.status()));
  },
  Page: MailPage,
  independentOfFiles: true,
  companionRail: MailCompanionRail,
};

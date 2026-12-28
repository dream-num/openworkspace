import { useSession } from "@open-workspace/client-core/account";
import { appById } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { usePersonActions } from "@open-workspace/client-core/people/PersonCard";
import { CalendarDays, Mail, MessagesSquare, Video } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import type { Contact } from "@open-workspace/contacts-contracts";
import type { AddressBookCard } from "@open-workspace/core/address-book";
import { useEffect, useMemo, useState } from "react";

export function ContactActions({ person, onError }: { person: Contact; onError(error: unknown): void }) {
  const t = useT(),
    session = useSession();
  const [member, setMember] = useState<AddressBookCard>();
  const [busy, setBusy] = useState(false);
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        setMember(undefined);
        if (person.emails.length)
          void callCapability<{ entries: AddressBookCard[] }>("contacts.addressbook.resolve", {
            emails: person.emails,
          }).then(
            ({ entries }) => {
              if (live)
                setMember(
                  entries.find(
                    (entry) =>
                      entry.kind === "person" &&
                      entry.source === "directory" &&
                      (!entry.memberState || entry.memberState === "active"),
                  ),
                );
            },
            () => undefined,
          );
        return () => {
          live = false;
        };
      }),
    [person],
  );
  const card = useMemo(
    () => ({ id: member?.id ?? person.id, kind: "person" as const, name: person.name.full, email: person.emails[0] }),
    [member, person],
  );
  const offered = usePersonActions(card, session);
  const canCall = !!member && !!appById("meet") && !session?.servicesOff?.includes("meet");
  return (
    <div className="ct-shortcuts">
      {(
        [
          ["mail", Mail, "contacts.email"],
          ["calendar", CalendarDays, "contacts.schedule"],
          ["chat", MessagesSquare, "contacts.chat"],
          ["meet", Video, "contacts.video"],
        ] as const
      ).map(([service, Icon, label]) => {
        const action = offered.find((item) => item.service === service);
        if (!action && (service === "mail" || service === "chat")) return null;
        const enabled = service === "meet" ? canCall : !!action && (service !== "chat" || !!member);
        return (
          <button
            key={service}
            disabled={busy || !enabled}
            title={enabled ? t(label) : t("contacts.unavailable")}
            onClick={async () => {
              setBusy(true);
              try {
                if (service === "meet" && member) {
                  const result = await callCapability<{ call: { id: string } }>("meet.call.start", {
                    users: [member.id],
                  });
                  location.hash = "#/meet/call/" + encodeURIComponent(result.call.id);
                } else await action?.run(card);
              } catch (cause) {
                onError(cause);
              } finally {
                setBusy(false);
              }
            }}
          >
            <span>
              <Icon size={20} />
            </span>
            {t(label)}
          </button>
        );
      })}
    </div>
  );
}

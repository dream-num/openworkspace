import type { ChatPerson } from "@open-workspace/chat-contracts";
import { useT } from "@open-workspace/client-core/i18n";
import type { DirectoryCard } from "@open-workspace/core/people";

/** Builds a DirectoryCard fallback for a Chat person so PersonCard opens cleanly even before or without directory indexing (OFF2). */
export function personCardOf(person: ChatPerson): DirectoryCard {
  return {
    kind: "person",
    id: person.id,
    name: person.name,
    ...(person.email ? { email: person.email } : {}),
    ...(person.picture ? { picture: person.picture } : {}),
    ...(person.external ? { guest: true as const } : {}),
    ...(person.state ? { memberState: person.state } : {}),
  };
}

export function External() {
  const t = useT();
  return (
    <span className="ch-chip external" title={t("chat.externalMeans")}>
      {t("chat.external")}
    </span>
  );
}

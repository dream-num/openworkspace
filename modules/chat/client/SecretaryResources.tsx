import { useEffect, useState, type ReactNode } from "react";
import { useSession } from "@open-workspace/client-core/account";
import { useT } from "@open-workspace/client-core/i18n";
import { ResourceCard } from "@open-workspace/client-core/ResourceCard";
import { extractWorkspaceLinks } from "@open-workspace/client-core/resource-links";
import type { WorkspaceRequest } from "@open-workspace/core/request";
import type { ResolvedCard } from "@open-workspace/core/resource-links";
import { chatApi } from "./api";
import "./secretary-resources.css";

// Only resolve the owner's view. Never persist titles, covers or access information on the request.
export default function SecretaryResources({ request, children }: { request: WorkspaceRequest; children: ReactNode }) {
  const t = useT();
  const user = useSession()?.principal?.user?.id;
  const [cards, setCards] = useState<ResolvedCard[] | null>([]);
  const input = request.input;
  const conversation = input?.conversation;
  const text = input?.text;
  const canRead = !!user && input?.owner === user;
  useEffect(() => {
    if (!canRead || typeof conversation !== "string" || typeof text !== "string") return;
    const links = extractWorkspaceLinks(text);
    if (!links.length) return;
    let active = true;
    void chatApi.resolveLinks(links.map(link => link.url), conversation).then(
      result => { if (active) setCards(result.cards); },
      () => { if (active) setCards(null); },
    );
    return () => { active = false; };
  }, [canRead, conversation, text]);
  if (!canRead || cards?.length === 0 || typeof text !== "string") return children;
  if (!cards) return <>{children}<span role="status">{t("workspace.resourceCard.error")}</span></>;
  // Leave every unrecognized URL, repeated link and line of prose in view.
  const lines = text.trim().split(/\s+/);
  const linksOnly = lines.length === cards.length && cards.every((card, index) => card.state === "ok" && card.url === lines[index]);
  return <>
    {!linksOnly && children}
    <div className="ch-secretary-resources">
      {cards.map((card, index) => <ResourceCard key={index} card={card} compact openInNewTab
        accessControl={card.state === "ok" && !!card.cannotOpen && <span className="ch-secretary-access">
          {t("chat.cardAccess.cannotOpen", { count: card.cannotOpen })}
        </span>}/>)}
    </div>
    {linksOnly && <details className="ch-secretary-links">
      <summary>{t("chat.secretary.links")}</summary>
      {children}
    </details>}
  </>;
}

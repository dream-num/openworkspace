import { matchesPostText } from "@open-workspace/chat-contracts";
import type { ChatPost, ConversationView } from "@open-workspace/chat-contracts";
import { useSession } from "@open-workspace/client-core/account";
import { useT } from "@open-workspace/client-core/i18n";
import { extractWorkspaceLinks, isDriveFileCardType } from "@open-workspace/client-core/resource-links";
import { ResourceCard } from "@open-workspace/client-core/ResourceCard";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Lock } from "@open-workspace/client-core/ui/icons";
import type { WorkspaceRequest } from "@open-workspace/core/request";
import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { chatApi } from "./api";
import { ConversationFileAccess } from "./Dialogs";
import { RichPost } from "./RichPost";
import "./secretary-resources.css";

// Only resolve the owner's view. Never persist titles, covers or access information on the request.
export default function SecretaryResources({
  request,
  post,
  view,
  children,
}: {
  request: WorkspaceRequest;
  post?: ChatPost;
  view: ConversationView;
  children: ReactNode;
}) {
  const t = useT();
  const user = useSession()?.principal?.user?.id;
  const [resolved, setResolved] = useState<Awaited<ReturnType<typeof chatApi.resolveLinks>> | null>();
  const [managing, setManaging] = useState(false);
  const [revision, setRevision] = useState(0);
  const input = request.input;
  const conversation = input?.conversation;
  const text = input?.text;
  const canRead = !!user && input?.owner === user && conversation === view.id;
  const links = useMemo(
    () => (canRead && typeof text === "string" ? extractWorkspaceLinks(text) : []),
    [canRead, text],
  );
  useEffect(() => {
    if (!links.length || typeof conversation !== "string") return;
    let active = true;
    void chatApi
      .resolveLinks(
        links.map((link) => link.url),
        conversation,
      )
      .then(
        (result) => {
          if (active) setResolved(result);
        },
        () => {
          if (active) setResolved(null);
        },
      );
    return () => {
      active = false;
    };
  }, [conversation, links, revision]);
  if (!canRead || typeof text !== "string") return children;
  if (resolved === null)
    return (
      <>
        {children}
        <span>
          <output>{t("workspace.resourceCard.error")}</output>
        </span>
      </>
    );
  const cards = resolved?.cards;
  const files = [
    ...new Set(
      cards?.flatMap((card) =>
        card.state === "ok" && isDriveFileCardType(card.ref.type) && card.reader.canShare && card.cannotOpen
          ? [card.ref.id]
          : [],
      ),
    ),
  ];
  const members = resolved?.affectedMembers;
  const access = files.length > 0 && (
    <div className="ch-secretary-access">
      <Lock size={16} aria-hidden />
      <span>
        {members
          ? t("chat.secretary.access", { members, files: files.length })
          : t("chat.secretary.accessUnknown", { files: files.length })}
      </span>
      {view.may.shareFiles?.allowed !== false && (
        <Button size="sm" onClick={() => setManaging(true)}>
          {t("chat.cardAccess.manage")}
        </Button>
      )}
      {managing && (
        <ConversationFileAccess
          conversation={view}
          files={files}
          onClose={() => setManaging(false)}
          onManaged={() => {
            setManaging(false);
            setRevision((value) => value + 1);
          }}
        />
      )}
    </div>
  );
  // Keep the full draft visible while links load or if any destination cannot be shown.
  if (post && matchesPostText(post, text, cards) && !cards?.some((card) => card.state !== "ok")) {
    return (
      <>
        <RichPost post={post} cards={cards} />
        {access}
      </>
    );
  }
  if (!cards?.length) return children;
  // Leave every unrecognized URL, repeated link and line of prose in view.
  const lines = text.trim().split(/\s+/);
  const linksOnly =
    lines.length === cards.length && cards.every((card, index) => card.state === "ok" && card.url === lines[index]);
  return (
    <>
      {!linksOnly && children}
      <div className="ch-secretary-resources">
        {cards.map((card, index) => (
          <ResourceCard key={index} card={card} compact openInNewTab />
        ))}
      </div>
      {access}
    </>
  );
}

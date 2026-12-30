import { Menu } from "@base-ui/react/menu";
import type { ConversationView } from "@open-workspace/chat-contracts";
import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { isDriveFileCardType } from "@open-workspace/client-core/resource-links";
import { workspaceOrigin } from "@open-workspace/client-core/server";
import { errorText } from "@open-workspace/client-core/shell";
import { fileAsNow } from "@open-workspace/client-core/storage";
import { Check, ChevronDown } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import type { ResolvedCard, ResolvedCardOk } from "@open-workspace/core/resource-links";
import { lazy, Suspense, useState } from "react";
import { chatApi } from "./api";
import { ConversationFileAccess } from "./Dialogs";

/*
 * Conversation-aware access chip and manager menu for Drive file cards in Chat (LK3; CHAT-136).
 *
 * - Managers (`card.reader.canManage`) see the right-aligned access chip ("Group members can comment ▾",
 *   "Space members can …", "{name} can …", "Shared with {count} people", "{count} members can't open")
 *   opening a menu with Can view / Can comment / Can edit / Remove the group's access / Open sharing settings.
 * - Non-manager sharers (`card.reader.canShare && !card.reader.canManage`) see "Give access" when `cannotOpen > 0`.
 * - Never offers "manager" from Chat; policy-forbidden items render disabled with the refusal reason.
 */

const ShareDialog = lazy(() => import("@open-workspace/client-core/sharing/ShareDialog"));

type GrantableRole = "viewer" | "commenter" | "editor";
const GRANTABLE_ROLES: readonly GrantableRole[] = ["viewer", "commenter", "editor"];

export function FileCardAccess({
  card,
  conversation,
  me,
  onCardUpdated,
}: {
  card: ResolvedCardOk;
  conversation: ConversationView;
  me: string;
  onCardUpdated(next: ResolvedCard): void;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [givingAccess, setGivingAccess] = useState(false);
  const [sharingFile, setSharingFile] = useState<WorkspaceFile | undefined>(undefined);

  if (!isDriveFileCardType(card.ref.type) || conversation.kind === "self") return null;

  const shareFiles = conversation.may.shareFiles ?? { allowed: true as const };
  const shareFilesReason = shareFiles.allowed ? undefined : t(`chat.why.${shareFiles.why}`);
  const otherName =
    conversation.kind === "direct"
      ? (conversation.people.find((person) => person.id !== me)?.name ?? conversation.people[0]?.name ?? "")
      : "";

  async function refreshCard() {
    const url = card.url ?? `${workspaceOrigin()}/#/file/${encodeURIComponent(card.ref.id)}`;
    const resolved = await chatApi.resolveLinks([url], conversation.id).catch(() => undefined);
    const updated = resolved?.cards[0];
    if (updated) onCardUpdated(updated);
  }

  async function applyRole(role: GrantableRole) {
    if (busy || !shareFiles.allowed) return;
    setBusy(true);
    setError("");
    try {
      await chatApi.setFileAccess(conversation.id, card.ref.id, role, "conversation");
      await refreshCard();
      setOpen(false);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  async function removeGrant() {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await chatApi.removeFileAccess(conversation.id, card.ref.id);
      await refreshCard();
      setOpen(false);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  async function openSharingSettings() {
    setOpen(false);
    setError("");
    try {
      const file = await fileAsNow(card.ref.id);
      if (file) {
        setSharingFile(file);
        return;
      }
    } catch {
      // Fall back to opening the file directly if catalog fetch fails.
    }
    window.location.hash = `#/file/${encodeURIComponent(card.ref.id)}`;
  }

  if (card.reader.canManage) {
    let chipLabel: string;
    if (card.grant?.to === "conversation") {
      const role = card.grant.role;
      chipLabel =
        conversation.kind === "space"
          ? t(`chat.cardAccess.space.${role}`)
          : conversation.kind === "direct"
            ? t(`chat.cardAccess.direct.${role}`, { name: otherName })
            : t(`chat.cardAccess.group.${role}`);
    } else if ((card.cannotOpen ?? 0) > 0) {
      chipLabel = t("chat.cardAccess.cannotOpen", { count: card.cannotOpen! });
    } else if (card.grant?.to === "members" && card.grant.count > 0) {
      chipLabel = t("chat.cardAccess.sharedWith", { count: card.grant.count });
    } else {
      chipLabel = t("chat.cardAccess.manage");
    }

    const activeRole = card.grant?.to === "conversation" ? card.grant.role : undefined;
    const removeLabel =
      conversation.kind === "space"
        ? t("chat.cardAccess.removeSpace")
        : conversation.kind === "direct"
          ? t("chat.cardAccess.removeDirect")
          : t("chat.cardAccess.removeGroup");

    return (
      <>
        <Menu.Root open={open} onOpenChange={setOpen}>
          <Menu.Trigger className="ch-access-chip" disabled={busy} data-testid="card-access-chip">
            <span>{chipLabel}</span>
            <ChevronDown size={14} aria-hidden="true" />
          </Menu.Trigger>
          <Menu.Portal>
            <Menu.Positioner
              className="ow-ui-menu-positioner"
              positionMethod="fixed"
              align="end"
              sideOffset={4}
              collisionPadding={8}
            >
              <Menu.Popup className="ow-ui-menu ch-access-menu" aria-label={t("chat.cardAccess.menuLabel")}>
                <Menu.RadioGroup value={activeRole ?? ""}>
                  {GRANTABLE_ROLES.map((role) => (
                    <Menu.RadioItem
                      key={role}
                      value={role}
                      className="ow-ui-menu-item"
                      disabled={busy || !shareFiles.allowed}
                      title={shareFilesReason}
                      onClick={() => void applyRole(role)}
                    >
                      <span className="ch-access-check" aria-hidden="true">
                        {activeRole === role && <Check size={14} />}
                      </span>
                      <span>{t(`chat.cardAccess.can.${role}`)}</span>
                    </Menu.RadioItem>
                  ))}
                </Menu.RadioGroup>
                {card.grant?.to === "conversation" && (
                  <Menu.Item
                    className="ow-ui-menu-item"
                    data-tone="danger"
                    disabled={busy}
                    closeOnClick={false}
                    onClick={() => void removeGrant()}
                  >
                    <span className="ch-access-check" aria-hidden="true" />
                    <span>{removeLabel}</span>
                  </Menu.Item>
                )}
                <Menu.Separator className="ow-ui-menu-sep" />
                <Menu.Item className="ow-ui-menu-item" disabled={busy} onClick={() => void openSharingSettings()}>
                  <span className="ch-access-check" aria-hidden="true" />
                  <span>{t("chat.cardAccess.openSettings")}</span>
                </Menu.Item>
                {error && (
                  <p className="ch-error ch-access-error" role="alert">
                    {error}
                  </p>
                )}
              </Menu.Popup>
            </Menu.Positioner>
          </Menu.Portal>
        </Menu.Root>
        {sharingFile && (
          <Suspense fallback={<LoadingBar placement="dialog" />}>
            <ShareDialog
              file={sharingFile}
              files={[sharingFile]}
              onClose={() => {
                setSharingFile(undefined);
                void refreshCard();
              }}
            />
          </Suspense>
        )}
      </>
    );
  }

  if (card.reader.canShare && (card.cannotOpen ?? 0) > 0) {
    return (
      <>
        <button
          type="button"
          className="ch-access-chip"
          disabled={!shareFiles.allowed}
          title={shareFilesReason}
          data-testid="card-give-access"
          onClick={(event) => {
            event.stopPropagation();
            setGivingAccess(true);
          }}
        >
          {t("chat.giveAccess")}
        </button>
        {givingAccess && (
          <ConversationFileAccess
            conversation={conversation}
            files={[card.ref.id]}
            onClose={() => setGivingAccess(false)}
            onSend={async () => {
              setGivingAccess(false);
              await refreshCard();
            }}
          />
        )}
      </>
    );
  }

  return null;
}

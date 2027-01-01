import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { errorText, ShareDialog } from "@open-workspace/client-core/shell";
import { fileAsNow } from "@open-workspace/client-core/storage";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Download, EllipsisVertical, FileText, Users } from "@open-workspace/client-core/ui/icons";
import { Menu } from "@open-workspace/client-core/ui/Menu";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import { useRef, useState } from "react";

/** A document is an independent copy. Sharing it never grants access to the meeting. */
export function MeetingDocument({
  kind,
  file,
  create,
  disabled,
  onDownload,
  onShareMeeting,
}: {
  kind: "minutes" | "transcript";
  file?: string;
  create?: () => Promise<string>;
  disabled: boolean;
  onDownload?: () => void;
  onShareMeeting?: () => void;
}) {
  const t = useT();
  const bar = useRef<HTMLDivElement>(null);
  const [created, setCreated] = useState<string>();
  const [operation, setOperation] = useState<"edit" | "share">();
  const [sharing, setSharing] = useState<WorkspaceFile>();
  const [error, setError] = useState<string>();
  const id = file ?? created;
  const pending = disabled || !!operation;
  const shareDocument = !!create || (!!id && kind === "minutes");
  if (!id && !create && !onDownload && !onShareMeeting) return null;
  const documentLabel = t(kind === "minutes" ? "meet.document.shareMinutes" : "meet.transcript.shareDocument");
  const downloadLabel = t(kind === "minutes" ? "meet.minutes.download" : "meet.transcript.download");

  async function start(action: "edit" | "share") {
    if (pending) return;
    setOperation(action);
    setError(undefined);
    const from = location.hash;
    const active = () => bar.current && !bar.current.closest("[hidden]") && location.hash === from;
    try {
      const target = id ?? (await create?.());
      if (!target || !bar.current) return;
      if (!id) setCreated(target);
      if (!active()) return;
      if (action === "edit") {
        location.hash = "#/file/" + encodeURIComponent(target);
        return;
      }
      const entry = await fileAsNow(target);
      if (!active()) return;
      if (entry) setSharing(entry);
      else setError(t("meet.document.unavailable"));
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setOperation(undefined);
    }
  }

  return (
    <>
      <div className="mr-transcript-actions" ref={bar}>
        {id ? (
          <Button variant="tonal" icon={FileText} href={`#/file/${encodeURIComponent(id)}`} disabled={pending}>
            {t(kind === "minutes" ? "meet.minutes.openDoc" : "meet.document.openTranscript")}
          </Button>
        ) : create ? (
          <Button
            variant="tonal"
            icon={FileText}
            {...pendingButton(operation === "edit", pending)}
            onClick={() => void start("edit")}
          >
            {t("meet.document.edit")}
          </Button>
        ) : null}
        {shareDocument && onShareMeeting ? (
          <Menu
            trigger={
              <>
                <Users size={18} aria-hidden />
                {t("workspace.share")}
              </>
            }
            triggerClassName="mr-share-trigger"
            entries={[
              {
                id: "document",
                label: documentLabel,
                icon: FileText,
                disabled: pending,
                onSelect: () => void start("share"),
              },
              {
                id: "meeting",
                label: t("meet.minutes.evidenceAccess"),
                icon: Users,
                disabled: pending,
                onSelect: onShareMeeting,
              },
            ]}
          />
        ) : shareDocument || onShareMeeting ? (
          <Button
            icon={Users}
            {...pendingButton(operation === "share", pending)}
            onClick={onShareMeeting ?? (() => void start("share"))}
          >
            {shareDocument ? documentLabel : t("workspace.share")}
          </Button>
        ) : null}
        {onDownload &&
          (id || create || onShareMeeting ? (
            <Menu
              trigger={<EllipsisVertical size={20} />}
              triggerLabel={t("workspace.moreOptions")}
              entries={[
                { id: "download", label: downloadLabel, icon: Download, disabled: pending, onSelect: onDownload },
              ]}
            />
          ) : (
            <Button variant="outlined" icon={Download} disabled={pending} onClick={onDownload}>
              {downloadLabel}
            </Button>
          ))}
      </div>
      {(create || id) && <p className="mr-note">{t("meet.document.independent")}</p>}
      {error && <p role="alert">{error}</p>}
      {sharing && (
        <ShareDialog initialRole="viewer" file={sharing} files={[sharing]} onClose={() => setSharing(undefined)} />
      )}
    </>
  );
}

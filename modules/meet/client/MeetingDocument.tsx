import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { errorText, ShareDialog } from "@open-workspace/client-core/shell";
import { fileAsNow } from "@open-workspace/client-core/storage";
import { Button } from "@open-workspace/client-core/ui/Button";
import { FileText, Users } from "@open-workspace/client-core/ui/icons";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import type { ReactNode } from "react";
import { useRef, useState } from "react";

/** A document is an independent copy. Sharing it never grants access to the meeting. */
export function MeetingDocument({
  kind,
  file,
  create,
  disabled,
  children,
}: {
  kind: "minutes" | "transcript";
  file?: string;
  create?: () => Promise<string>;
  disabled: boolean;
  children?: ReactNode;
}) {
  const t = useT();
  const bar = useRef<HTMLDivElement>(null);
  const [created, setCreated] = useState<string>();
  const [operation, setOperation] = useState<"edit" | "share">();
  const [sharing, setSharing] = useState<WorkspaceFile>();
  const [error, setError] = useState<string>();
  const id = file ?? created;
  const pending = disabled || !!operation;
  if (!id && !create && !children) return null;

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
        {(create || (id && kind === "minutes")) && (
          <Button icon={Users} {...pendingButton(operation === "share", pending)} onClick={() => void start("share")}>
            {t(kind === "minutes" ? "meet.document.shareMinutes" : "meet.transcript.shareDocument")}
          </Button>
        )}
        {children}
      </div>
      {(create || id) && <p className="mr-note">{t("meet.document.independent")}</p>}
      {error && <p role="alert">{error}</p>}
      {sharing && (
        <ShareDialog initialRole="viewer" file={sharing} files={[sharing]} onClose={() => setSharing(undefined)} />
      )}
    </>
  );
}

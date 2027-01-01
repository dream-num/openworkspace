import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Download, EllipsisVertical, FileText } from "@open-workspace/client-core/ui/icons";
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
}: {
  kind: "minutes" | "transcript";
  file?: string;
  create?: () => Promise<string>;
  disabled: boolean;
  onDownload?: () => void;
}) {
  const t = useT();
  const bar = useRef<HTMLDivElement>(null);
  const [created, setCreated] = useState<string>();
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState<string>();
  const id = file ?? created;
  const pending = disabled || creating;
  if (!id && !create && !onDownload) return null;
  const downloadLabel = t(kind === "minutes" ? "meet.minutes.download" : "meet.transcript.download");

  async function edit() {
    if (pending || !create) return;
    setCreating(true);
    setError(undefined);
    const from = location.hash;
    try {
      const target = await create();
      if (!bar.current) return;
      setCreated(target);
      if (bar.current.closest("[hidden]") || location.hash !== from) return;
      location.hash = "#/file/" + encodeURIComponent(target);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setCreating(false);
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
          <Button variant="tonal" icon={FileText} {...pendingButton(creating, pending)} onClick={() => void edit()}>
            {t("meet.document.edit")}
          </Button>
        ) : null}
        {onDownload &&
          (id || create ? (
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
    </>
  );
}

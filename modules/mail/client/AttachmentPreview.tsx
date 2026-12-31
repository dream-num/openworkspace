import { useOfficePreview } from "@open-workspace/client-core/editor/office-preview";
import { useT } from "@open-workspace/client-core/i18n";
import type { Kind, WorkspaceFile } from "@open-workspace/client-core/model";
import { download, errorText } from "@open-workspace/client-core/shell";
import { Download, X } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { PreviewMedia } from "@open-workspace/client-core/ui/PreviewMedia";
import { TextPreview } from "@open-workspace/client-core/ui/TextPreview";
import { editorsFor, isOfficePreviewable, viewerFor } from "@open-workspace/client-core/uploads";
import { useEffect, useMemo, useRef, useState } from "react";
import { attachmentBlob, useAttachment } from "./attachment";
import type { AttachmentTarget } from "./attachment";

function OfficeAttachment({ file, blob, kind }: { file: WorkspaceFile; blob: Blob; kind: Kind }) {
  const t = useT();
  const { hostRef, state, errorDetail } = useOfficePreview(file, blob, kind, t("mail.files.noPreview"));
  return (
    <>
      <div ref={hostRef} className="ml-office-host" data-state={state} hidden={state === "error"} />
      {state === "loading" && <LoadingBar placement="overlay" label={t("mail.web.loading")} />}
      {state === "error" && <p role="alert">{errorDetail || t("mail.files.noPreview")}</p>}
    </>
  );
}

export default function FileDialog({ target, close }: { target: AttachmentTarget; close(): void }) {
  const t = useT(),
    dialog = useRef<HTMLDialogElement>(null);
  const { file } = target;
  const info = useMemo<WorkspaceFile>(
    () => ({
      id: JSON.stringify([target.mailbox, target.message, file.blobId]),
      kind: "upload",
      name: file.name,
      mediaType: file.type,
      parentId: null,
      createdAt: 0,
      modifiedAt: 0,
    }),
    [target.mailbox, target.message, file.blobId, file.name, file.type],
  );
  const viewer = viewerFor(info),
    office = isOfficePreviewable(info) ? editorsFor(info)[0] : undefined;
  const { loaded, source, error } = useAttachment(target, !office && (viewer === "text" || viewer === "markdown"));
  const [downloading, setDownloading] = useState(false);
  const [downloadError, setDownloadError] = useState("");
  const [failed, setFailed] = useState(false);
  async function save() {
    if (downloading) return;
    setDownloading(true);
    setDownloadError("");
    try {
      download(loaded?.blob ?? (await attachmentBlob(target)), file.name);
    } catch (failure) {
      setDownloadError(errorText(failure));
    } finally {
      setDownloading(false);
    }
  }
  useEffect(() => {
    const modal = dialog.current;
    modal?.showModal();
    return () => modal?.close();
  }, []);
  return (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/click-events-have-key-events -- Native cancel and the close button handle keyboard dismissal. Only backdrop clicks close here.
    <dialog
      ref={dialog}
      className="ml-file-dialog"
      aria-label={file.name}
      onCancel={close}
      onKeyDown={(event) => {
        // Escape belongs to the innermost dialog when this file is inside an attached message.
        if (event.key === "Escape") event.stopPropagation();
      }}
      onClick={(event) => {
        if (event.target === event.currentTarget) close();
      }}
    >
      <div className="ml-file-dialog-inner">
        <header>
          <strong>{file.name}</strong>
          <button
            className="ml-round"
            disabled={downloading || (!loaded && !source)}
            onClick={() => void save()}
            aria-label={t("mail.web.download", { name: file.name })}
            title={t("mail.web.download", { name: file.name })}
          >
            <Download size={20} />
          </button>
          <button className="ml-round" onClick={close} aria-label={t("mail.read.close")} title={t("mail.read.close")}>
            <X size={20} />
          </button>
        </header>
        {downloadError && (
          <p role="alert" className="ml-problem">
            {downloadError}
          </p>
        )}
        <div className="ml-file-stage">
          {error || failed ? (
            <p role="alert">{error || t("mail.files.noPreview")}</p>
          ) : source ? (
            <TextPreview className="ml-file-text" source={source} markdown={viewer === "markdown"} />
          ) : !loaded ? (
            <LoadingBar placement="overlay" label={t("mail.web.loading")} />
          ) : office ? (
            <OfficeAttachment file={info} blob={loaded.blob} kind={office} />
          ) : viewer === "image" ||
            viewer === "video" ||
            viewer === "audio" ||
            (viewer === "pdf" && loaded.type.toLowerCase().split(";")[0] === "application/pdf") ? (
            <PreviewMedia kind={viewer} src={loaded.url} name={file.name} onError={() => setFailed(true)} />
          ) : (
            <p role="alert">{t("mail.files.noPreview")}</p>
          )}
        </div>
      </div>
    </dialog>
  );
}

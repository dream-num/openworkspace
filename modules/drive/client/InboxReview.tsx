import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { Modal, ProductIcon } from "@open-workspace/client-core/shell";
import { listFiles } from "@open-workspace/client-core/storage";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { useEffect, useState } from "react";
import FileReviewDialog from "./FileReviewDialog";
import "./drive.css";

/** The inbox reviews one request. Keep file management and starting new requests in Drive. */
export default function InboxReview({
  fileId,
  approvalId,
  onClose,
  onChanged,
}: {
  fileId: string;
  approvalId: string;
  onClose: () => void;
  onChanged: () => void;
}) {
  const t = useT();
  const [files, setFiles] = useState<WorkspaceFile[]>();
  useEffect(() => {
    let active = true;
    void listFiles()
      .catch(() => [])
      .then((items) => {
        if (active) setFiles(items);
      });
    return () => {
      active = false;
    };
  }, [fileId]);
  const file = files?.find((item) => item.id === fileId && !item.trashedAt);
  if (!files || !file)
    return (
      <Modal labelledBy="dr-inbox-title" onClose={onClose}>
        <h2 id="dr-inbox-title">{t("drive.approvals.heading")}</h2>
        {!files ? <LoadingBar /> : <p role="alert">{t("drive.noPreviewAvailable")}</p>}
        <button type="button" className="text-button" onClick={onClose}>
          {t("workspace.close")}
        </button>
      </Modal>
    );
  return (
    <FileReviewDialog
      file={file}
      files={files}
      mark={<ProductIcon kind={file.kind} size={24} />}
      ownerLabel={file.owner?.name ?? t("drive.someoneElse")}
      initialReview
      focusApprovalId={approvalId}
      canEdit={false}
      guest={false}
      onClose={onClose}
      onChanged={onChanged}
      onRequestApproval={onClose}
    >
      {null}
    </FileReviewDialog>
  );
}

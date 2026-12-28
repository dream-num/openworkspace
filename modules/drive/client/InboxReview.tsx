import { useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { Modal, ProductIcon } from "@open-workspace/client-core/shell";
import { listFiles } from "@open-workspace/client-core/storage";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { driveApprovalEvents } from "@open-workspace/core/drive-approvals";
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
  // Drive supplies a refresh token when it hosts the same review. The inbox has no Drive page.
  const [revision, setRevision] = useState(0);
  const refresh = () => setRevision((value) => value + 1);
  useLiveEvents(
    Object.values(driveApprovalEvents).map((event) => event.type),
    (event) => {
      if (event.subject === fileId) refresh();
    },
    refresh,
  );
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
      refreshToken={revision}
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

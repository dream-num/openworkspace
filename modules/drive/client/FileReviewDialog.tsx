import { useState, type ReactNode } from "react";
import { CatalogThumbnail } from "@open-workspace/client-core/covers";
import { FileFacts } from "@open-workspace/client-core/FileDetails";
import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { filePath, Modal } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ExternalLink, Lock, X } from "@open-workspace/client-core/ui/icons";
import { FileApprovalsPanel, type FileApprovalsPanelProps } from "./FileApprovalsPanel";

interface FileReviewDialogProps extends FileApprovalsPanelProps {
  files: WorkspaceFile[];
  mark: ReactNode;
  ownerLabel: string;
  initialReview: boolean;
  onClose: () => void;
  children: ReactNode;
}

/** Keep both panes mounted when switching on a phone, including any unsent review comment. */
export default function FileReviewDialog({ files, mark, ownerLabel, initialReview, onClose, children, ...panel }: FileReviewDialogProps) {
  const t = useT();
  const { file } = panel;
  const [review, setReview] = useState(initialReview);
  return <Modal className="dr-details dr-review" labelledBy="dr-review-title" onClose={onClose}>
    <header className="dr-review-head">
      {mark}
      <h2 id="dr-review-title" title={file.name}><UserText>{file.name}</UserText></h2>
      {review && !file.protected && <IconButton className="dr-review-open" icon={ExternalLink} label={t("drive.openInNewTab")} href={filePath(file)} target="_blank" rel="noopener noreferrer"/>}
      <IconButton icon={X} label={t("workspace.close")} onClick={onClose}/>
    </header>
    <div className="dr-review-switch">
      <button type="button" aria-pressed={!review} aria-controls="dr-review-info" onClick={() => setReview(false)}>{t("drive.fileInformation")}</button>
      <button type="button" aria-pressed={review} aria-controls="dr-review-approvals" onClick={() => setReview(true)}>{t("drive.approvals.heading")}</button>
    </div>
    <div className="dr-review-body" data-pane={review ? "review" : "info"}>
      <section className="dr-review-info" id="dr-review-info" aria-label={t("drive.fileInformation")}>
        {file.protected ? (
          <div className="dr-review-protected"><Lock size={20}/>{t("drive.protected")}</div>
        ) : (
          <a className="dr-review-preview" href={filePath(file)} target="_blank" rel="noopener noreferrer">
            <span className="dr-card-thumb"><CatalogThumbnail file={file}>{mark}</CatalogThumbnail></span>
            <span>{t("drive.openInNewTab")}<ExternalLink size={16}/></span>
          </a>
        )}
        <h3>{t("drive.fileInformation")}</h3>
        <FileFacts file={file} files={files} ownerLabel={ownerLabel} rootLabel={file.shared ? t("drive.page.shared") : undefined}/>
        {children}
      </section>
      <div className="dr-review-approvals" id="dr-review-approvals">
        <FileApprovalsPanel {...panel}/>
      </div>
    </div>
  </Modal>;
}

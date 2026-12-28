import { FileFacts } from "@open-workspace/client-core/FileDetails";
import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { filePath, Modal } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ArrowLeft, ExternalLink, Lock, X } from "@open-workspace/client-core/ui/icons";
import { useRef, useState } from "react";
import type { ReactNode } from "react";
import { FileApprovalsPanel } from "./FileApprovalsPanel";
import type { FileApprovalsPanelProps } from "./FileApprovalsPanel";
import { reviewPath } from "./review-content";
import ReviewFiles, { ReviewDeck } from "./ReviewFiles";

interface FileReviewDialogProps extends FileApprovalsPanelProps {
  files: WorkspaceFile[];
  mark: ReactNode;
  ownerLabel: string;
  initialReview: boolean;
  onClose: () => void;
  children: ReactNode;
}

/** Keep both panes mounted when switching on a phone, including any unsent review comment. */
export default function FileReviewDialog({
  files,
  mark,
  ownerLabel,
  initialReview,
  onClose,
  children,
  ...panel
}: FileReviewDialogProps) {
  const t = useT();
  const { file } = panel;
  const [review, setReview] = useState(initialReview);
  const [revision, setRevision] = useState(0);
  const [attachmentId, setAttachmentId] = useState<string>();
  const [expanded, setExpanded] = useState<string>();
  const [historyVersion, setHistoryVersion] = useState<number>();
  const [materials, setMaterials] = useState<{ ids: string[]; versions?: Record<string, number> }>();
  const version = materials?.versions?.[file.id];
  const previewFiles = [
    file,
    ...(materials?.ids ?? []).flatMap((id) => {
      const item = files.find((candidate) => candidate.id === id);
      return item && item.id !== file.id && !item.protected && !item.trashedAt && !item.source ? [item] : [];
    }),
  ];
  const preview = previewFiles.find((item) => item.id === attachmentId) ?? file;
  const info = useRef<HTMLElement>(null);
  function select(item: WorkspaceFile) {
    setAttachmentId(item.id !== file.id ? item.id : undefined);
    info.current?.scrollTo({ top: 0 });
  }
  function showPreview(item: WorkspaceFile) {
    if (window.matchMedia("(max-width: 820px)").matches) {
      setExpanded(item.id);
      return;
    }
    select(item);
    setReview(false);
  }
  return (
    <Modal className="dr-details dr-review" labelledBy="dr-review-title" onClose={onClose}>
      <header className="dr-review-head">
        {mark}
        <h2 id="dr-review-title" title={file.name}>
          <UserText>{file.name}</UserText>
        </h2>
        {review && materials && !file.protected && (!version || ["sheet", "doc", "slide"].includes(file.kind)) && (
          <IconButton
            className="dr-review-open"
            icon={ExternalLink}
            label={t("drive.openInNewTab")}
            href={version ? reviewPath(file, version) : filePath(file)}
            target="_blank"
            rel="noopener noreferrer"
          />
        )}
        <IconButton icon={X} label={t("workspace.close")} onClick={onClose} />
      </header>
      <div className="dr-review-switch">
        <Button aria-pressed={!review} aria-controls="dr-review-info" onClick={() => setReview(false)}>
          {t("drive.fileInformation")}
        </Button>
        <Button aria-pressed={review} aria-controls="dr-review-approvals" onClick={() => setReview(true)}>
          {t("drive.approvals.heading")}
        </Button>
      </div>
      <div className="dr-review-body" data-pane={review ? "review" : "info"}>
        <section
          ref={info}
          tabIndex={-1}
          className="dr-review-info"
          id="dr-review-info"
          aria-label={t("drive.fileInformation")}
        >
          {file.protected ? (
            <div className="dr-review-protected">
              <Lock size={20} />
              {t("drive.protected")}
            </div>
          ) : (
            !expanded &&
            !historyVersion &&
            materials && (
              <ReviewDeck
                versions={materials.versions}
                files={previewFiles}
                current={preview}
                mainId={file.id}
                revision={revision}
                onSelect={select}
                onExpand={() => setExpanded(preview.id)}
              />
            )
          )}
          {preview !== file && (
            <Button className="text-button dr-review-back" onClick={() => select(file)}>
              <ArrowLeft size={16} aria-hidden />
              {t("drive.review.back")}
            </Button>
          )}
          <details className="dr-review-facts" open={!initialReview}>
            <summary>{t("drive.fileInformation")}</summary>
            <FileFacts
              file={file}
              files={files}
              ownerLabel={ownerLabel}
              rootLabel={file.shared ? t("drive.page.shared") : undefined}
            />
            {children}
          </details>
        </section>
        <div className="dr-review-approvals" id="dr-review-approvals">
          <FileApprovalsPanel
            {...panel}
            onHistory={setHistoryVersion}
            catalog={files}
            previewFileId={preview.id}
            onMaterials={setMaterials}
            onPreview={file.protected ? undefined : showPreview}
            onVersionConflict={() => {
              setAttachmentId(undefined);
              setExpanded(undefined);
              setRevision((value) => value + 1);
            }}
          />
        </div>
      </div>
      {historyVersion && (
        <ReviewFiles
          versions={{ [file.id]: historyVersion }}
          files={[file]}
          mainId={file.id}
          initialId={file.id}
          onClose={() => setHistoryVersion(undefined)}
        />
      )}
      {expanded && (
        <ReviewFiles
          versions={materials?.versions}
          files={previewFiles}
          initialId={expanded}
          mainId={file.id}
          onClose={() => setExpanded(undefined)}
        />
      )}
    </Modal>
  );
}

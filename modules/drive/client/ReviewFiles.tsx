import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { filePath, Modal, ProductIcon } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import {
  ArrowLeft,
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  Maximize,
  ZoomIn,
  ZoomOut,
} from "@open-workspace/client-core/ui/icons";
import { useInputsChanged } from "@open-workspace/client-core/ui/lifecycle";
import { viewerFor } from "@open-workspace/client-core/uploads";
import { useEffect, useId, useRef, useState } from "react";
import { reviewPath } from "./review-content";
import { ReviewPreview } from "./ReviewPreview";
import "./review-files.css";

interface DeckProps {
  files: WorkspaceFile[];
  current: WorkspaceFile;
  mainId?: string;
  revision?: number;
  versions?: Record<string, number>;
  onSelect: (file: WorkspaceFile) => void;
  onExpand?: () => void;
}

/** Preview navigation never changes the subject or version of the decision. */
export function ReviewDeck({ files, current, mainId, revision, versions, onSelect, onExpand }: DeckProps) {
  const t = useT();
  const [zoom, setZoom] = useState(100);
  const selected = useRef<HTMLButtonElement>(null);
  if (useInputsChanged(current.id)) setZoom(100);
  useEffect(() => {
    selected.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [current.id]);
  const index = files.findIndex((item) => item.id === current.id);
  const attachment = current.id !== mainId;
  const version = versions?.[current.id];
  const scalable = current.kind === "upload" && viewerFor(current) === "image";
  const external = version ? reviewPath(current, version) : filePath(current);
  return (
    <div className="dr-review-preview">
      <div className="dr-review-source" aria-live="polite">
        <ProductIcon kind={current.kind} size={20} />
        <span className="dr-review-kind">{t(attachment ? "drive.review.attachment" : "drive.review.current")}</span>
        <strong title={current.name}>
          <UserText>{current.name}</UserText>
        </strong>
        <small>
          {version ? t("drive.approvals.versionTag", { version: String(version) }) : t("drive.review.live")}
        </small>
        {(!version || ["doc", "sheet", "slide"].includes(current.kind)) && (
          <IconButton
            icon={ExternalLink}
            label={t("drive.openInNewTab")}
            href={external}
            target="_blank"
            rel="noopener noreferrer"
          />
        )}
        {onExpand && <IconButton icon={Maximize} label={t("drive.review.expand")} onClick={onExpand} />}
      </div>
      {files.length > 1 && (
        <div className="dr-review-files">
          {files.map((file) => (
            <Button
              key={file.id}
              ref={file.id === current.id ? selected : undefined}
              aria-pressed={file.id === current.id}
              title={file.name}
              onClick={() => onSelect(file)}
            >
              <UserText>{file.name}</UserText>
            </Button>
          ))}
        </div>
      )}
      {versions && !version && (
        <small>
          <output>{t("drive.review.unpinned")}</output>
        </small>
      )}
      <div
        className="dr-review-canvas"
        data-version={version}
        key={current.id}
        style={{ zoom: scalable ? zoom / 100 : 1 }}
      >
        <ReviewPreview
          key={current.id + ":" + (version ?? current.savedAt) + ":" + revision}
          file={current}
          version={version}
        />
      </div>
      {(scalable || files.length > 1) && (
        <div className="dr-review-tools">
          {files.length > 1 && (
            <>
              <IconButton
                icon={ChevronLeft}
                label={t("drive.review.previous")}
                disabled={index <= 0}
                onClick={() => onSelect(files[index - 1])}
              />
              <span aria-live="polite">
                {index + 1} / {files.length}
              </span>
              <IconButton
                icon={ChevronRight}
                label={t("drive.review.next")}
                disabled={index + 1 >= files.length}
                onClick={() => onSelect(files[index + 1])}
              />
            </>
          )}
          {scalable && (
            <div className="dr-review-scale">
              <IconButton
                icon={ZoomOut}
                label={t("drive.review.zoomOut")}
                disabled={zoom <= 50}
                onClick={() => setZoom(zoom - 25)}
              />
              <Button aria-label={t("drive.review.resetZoom")} onClick={() => setZoom(100)}>
                {zoom}%
              </Button>
              <IconButton
                icon={ZoomIn}
                label={t("drive.review.zoomIn")}
                disabled={zoom >= 200}
                onClick={() => setZoom(zoom + 25)}
              />
            </div>
          )}
        </div>
      )}
    </div>
  );
}

export default function ReviewFiles({
  files,
  initialId,
  mainId,
  versions,
  onClose,
}: {
  files: WorkspaceFile[];
  initialId: string;
  mainId?: string;
  versions?: Record<string, number>;
  onClose: () => void;
}) {
  const t = useT();
  const heading = useId();
  const [id, setId] = useState(initialId);
  const current = files.find((item) => item.id === id);
  return (
    <Modal className="dr-review-expanded" labelledBy={heading} onClose={onClose}>
      <Button id={heading} className="text-button dr-review-back" onClick={onClose}>
        <ArrowLeft size={18} />
        {t("drive.review.return")}
      </Button>
      {current ? (
        <ReviewDeck
          current={current}
          files={files}
          versions={versions}
          onSelect={(item) => setId(item.id)}
          mainId={mainId}
        />
      ) : (
        <p>
          <output>{t("drive.noPreviewAvailable")}</output>
        </p>
      )}
    </Modal>
  );
}

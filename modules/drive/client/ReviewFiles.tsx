import { useEffect, useId, useRef, useState } from "react";
import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { filePath, Modal, ProductIcon } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ArrowLeft, ChevronLeft, ChevronRight, ExternalLink, Maximize, ZoomIn, ZoomOut } from "@open-workspace/client-core/ui/icons";
import { ReviewPreview } from "./ReviewPreview";
import "./review-files.css";

interface DeckProps {
  files: WorkspaceFile[];
  current: WorkspaceFile;
  mainId?: string;
  revision?: number;
  onSelect: (file: WorkspaceFile) => void;
  onExpand?: () => void;
}

/** Preview navigation never changes the subject or version of the decision. */
export function ReviewDeck({ files, current, mainId, revision, onSelect, onExpand }: DeckProps) {
  const t = useT();
  const [zoom, setZoom] = useState(100);
  const selected = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    selected.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [current.id]);
  const index = files.findIndex(item => item.id === current.id);
  const attachment = current.id !== mainId;
  return <div className="dr-review-preview">
    <div className="dr-review-source" aria-live="polite">
      <ProductIcon kind={current.kind} size={20}/>
      <span className="dr-review-kind">{t(attachment ? "drive.review.attachment" : "drive.review.current")}</span>
      <strong title={current.name}><UserText>{current.name}</UserText></strong>
      <IconButton icon={ExternalLink} label={t("drive.openInNewTab")} href={filePath(current)} target="_blank" rel="noopener noreferrer"/>
      {onExpand && <IconButton icon={Maximize} label={t("drive.review.expand")} onClick={onExpand}/>}
    </div>
    {files.length > 1 && <div className="dr-review-files">
      {files.map(file => <button type="button" key={file.id} ref={file.id === current.id ? selected : undefined} aria-pressed={file.id === current.id} title={file.name}
        onClick={() => onSelect(file)}><UserText>{file.name}</UserText></button>)}
    </div>}
    <div className="dr-review-canvas" key={current.id} style={{ zoom: zoom / 100 }}>
      <ReviewPreview key={current.id + ":" + current.savedAt + ":" + revision} file={current} zoom={zoom}/>
    </div>
    {["slide", "board", "doc", "smartdoc"].includes(current.kind) &&
      <a className="dr-review-text-note" href={filePath(current)} target="_blank" rel="noopener noreferrer">{t("drive.review.textOnly")}</a>}
    <div className="dr-review-tools">
      {files.length > 1 && <>
        <IconButton icon={ChevronLeft} label={t("drive.review.previous")} disabled={index <= 0} onClick={() => onSelect(files[index - 1])}/>
        <span aria-live="polite">{index + 1} / {files.length}</span>
        <IconButton icon={ChevronRight} label={t("drive.review.next")} disabled={index + 1 >= files.length} onClick={() => onSelect(files[index + 1])}/>
      </>}
      <div className="dr-review-scale">
        <IconButton icon={ZoomOut} label={t("drive.review.zoomOut")} disabled={zoom <= 50} onClick={() => setZoom(zoom - 25)}/>
        <button type="button" aria-label={t("drive.review.resetZoom")} onClick={() => setZoom(100)}>{zoom}%</button>
        <IconButton icon={ZoomIn} label={t("drive.review.zoomIn")} disabled={zoom >= 200} onClick={() => setZoom(zoom + 25)}/>
      </div>
    </div>
  </div>;
}

export default function ReviewFiles({ files, initialId, mainId, onClose }: {
  files: WorkspaceFile[]; initialId: string; mainId?: string; onClose: () => void;
}) {
  const t = useT();
  const heading = useId();
  const [id, setId] = useState(initialId);
  const current = files.find(item => item.id === id);
  return <Modal className="dr-review-expanded" labelledBy={heading} onClose={onClose}>
    <button type="button" id={heading} className="text-button dr-review-back" onClick={onClose}>
      <ArrowLeft size={18}/>{t("drive.review.return")}
    </button>
    {current ? <ReviewDeck current={current} files={files} onSelect={item => setId(item.id)} mainId={mainId}/>
      : <p role="status">{t("drive.noPreviewAvailable")}</p>}
  </Modal>;
}

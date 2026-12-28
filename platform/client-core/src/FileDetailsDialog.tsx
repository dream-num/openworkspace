import type { ReactNode } from "react";
import { FileFacts } from "./FileDetails";
import { useT } from "./i18n";
import type { WorkspaceFile } from "./model";
import { Modal } from "./shell";
import { UserText } from "./text";

export interface DetailsDialogProps {
  file: WorkspaceFile;
  files: WorkspaceFile[];
  onClose: () => void;
  children?: ReactNode;
}

/** What the workspace knows about one file, as the reference product lists it under "File information". */
export default function FileDetailsDialog({ file, files, onClose, children }: DetailsDialogProps) {
  const t = useT();
  return (
    <Modal className="dr-details" labelledBy="dr-details-title" onClose={onClose}>
      <h2 id="dr-details-title">
        <UserText>{file.name}</UserText>
      </h2>
      <FileFacts file={file} files={files} />
      {children}
      <div className="dialog-actions">
        <button type="button" className="text-button" onClick={onClose}>
          {t("workspace.close")}
        </button>
      </div>
    </Modal>
  );
}

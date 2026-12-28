import { SavedFileCover } from "@open-workspace/client-core/covers";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import type { ReactNode } from "react";

export default function SiteCover({ file, children }: { file: WorkspaceFile; children: ReactNode }) {
  return (
    <SavedFileCover module="sites" id={file.id} protectedFile={file.protected}>
      {children}
    </SavedFileCover>
  );
}

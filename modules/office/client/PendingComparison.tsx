import { agentAttribution } from "@open-workspace/client-core/attention";
import { callCapability } from "@open-workspace/client-core/capabilities";
import type { EditorDialogProps } from "@open-workspace/client-core/editor/session";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { officeReviewCapabilities as ids } from "@open-workspace/core/office-review";
import type { DocumentWorktree } from "@open-workspace/core/office-review";
import { DRIVE_FILE_TARGET_KIND, pendingChangeCapabilities as pcIds } from "@open-workspace/core/pending-changes";
import type { PendingChangeView } from "@open-workspace/core/pending-changes";
import { useEffect, useState } from "react";
import CompareDraft from "./comparison/Draft";
import { MergeReview } from "./MergeReview";

type Preview = {
  fileId: string;
  fileKind: string;
  revision: number;
  beforeSnapshot?: unknown;
  afterSnapshot?: unknown;
};
type Target =
  | { item: PendingChangeView; draft: DocumentWorktree }
  | { revision: number; snapshots: { theirs: unknown; mine: unknown } };

async function resolveTarget(file: EditorDialogProps["file"], change: string): Promise<Target | undefined> {
  const { item } = await callCapability<{ item: PendingChangeView }>(pcIds.get, { id: change });
  if (
    item.targetKind !== DRIVE_FILE_TARGET_KIND ||
    item.targetId !== file.id ||
    !item.worktreeId ||
    item.status !== "pending"
  )
    return;
  const draft = await callCapability<DocumentWorktree>(ids.read, { id: file.id, worktree: item.worktreeId });
  if (draft.file !== file.id || draft.id !== item.worktreeId) return;
  if (draft.state === "submitted" && draft.canPreview) return { item, draft };
  // A live draft can still change. Compare the saved pair read-only, without freezing or submitting the author's work.
  if (draft.state !== "written" || !draft.canRead) return;
  const { item: current, preview } = await callCapability<{ item: PendingChangeView; preview?: Preview }>(pcIds.get, {
    id: change,
    includePreview: true,
  });
  if (
    current.status !== "pending" ||
    current.worktreeId !== draft.id ||
    preview?.fileId !== file.id ||
    preview.fileKind !== file.kind ||
    !preview.beforeSnapshot ||
    !preview.afterSnapshot
  )
    return;
  return { revision: preview.revision, snapshots: { theirs: preview.beforeSnapshot, mine: preview.afterSnapshot } };
}

export function PendingComparison({ file, change, onClose }: EditorDialogProps & { change: string }) {
  const t = useT();
  const [target, setTarget] = useState<Target | null>();
  useEffect(() => {
    let active = true;
    void resolveTarget(file, change)
      .catch(() => undefined)
      .then((result) => {
        if (active) setTarget(result ?? null);
      });
    return () => {
      active = false;
    };
  }, [file.id, file.kind, change]);
  if (!target)
    return (
      <Dialog title={t("office.comparison.title")} onClose={onClose}>
        {target === null ? (
          <p role="alert">{t("office.comparison.unavailable")}</p>
        ) : (
          <LoadingBar label={t("office.comparison.loading")} />
        )}
      </Dialog>
    );
  if ("snapshots" in target) return <CompareDraft file={file} {...target} onClose={onClose} />;
  const author = target.draft.written.by;
  const app = author.app?.name ?? (author.agent && agentAttribution(t, author.agent.name));
  const who = app ? t("office.review.through", { name: author.name, app }) : author.name;
  return (
    <MergeReview
      compareOnOpen
      file={file}
      worktree={target.draft}
      pendingChange={target.item}
      who={who}
      onClose={onClose}
      onBack={onClose}
      onDone={onClose}
    />
  );
}

import { useOfficePreview } from "@open-workspace/client-core/editor/office-preview";
import { useT } from "@open-workspace/client-core/i18n";
import type { Kind, WorkspaceFile } from "@open-workspace/client-core/model";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ChevronLeft, ChevronRight, Download, RefreshCw } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { uploadIcon } from "@open-workspace/client-core/uploads";
import type { KnowledgePassage } from "@open-workspace/core/knowledge";

export interface OfficePreviewProps {
  file: WorkspaceFile;
  blob: Blob | { snapshot: unknown };
  editorKind: Kind;
  review?: boolean;
  passage?: KnowledgePassage;
  onSnapshot?: (snapshot: unknown) => void;
  onDownload?: () => void;
}

/**
 * Read-only viewer for native snapshots and original uploaded Office files.
 * Loads the product editor dynamically through the platform app registry (preserving module boundaries),
 * converts the uploaded bytes into a snapshot once in a short-lived off-screen instance, hands the snapshot back to
 * `Preview.tsx` for reuse on "Create copy & edit", and mounts the viewer strictly read-only.
 */
export default function OfficePreview({
  file,
  blob,
  editorKind,
  review,
  passage,
  onSnapshot,
  onDownload,
}: OfficePreviewProps) {
  const t = useT();
  const Icon = uploadIcon(file);
  const { hostRef, state, offline, errorDetail, passageStatus, retry, page, pageCount, showPage, fitContent } =
    useOfficePreview(file, blob, editorKind, t("drive.preview.officeUnavailable"), onSnapshot, passage, review);
  return (
    <div
      className={`dv-office-stage ${state === "error" ? "is-error" : ""}`}
      onKeyDownCapture={
        pageCount > 1
          ? (event) => {
              if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
              event.preventDefault();
              event.stopPropagation();
              showPage(page + (event.key === "ArrowRight" ? 1 : -1));
            }
          : undefined
      }
    >
      <div
        ref={hostRef}
        role={pageCount > 1 ? "region" : undefined}
        aria-label={pageCount > 1 ? file.name : undefined}
        tabIndex={pageCount > 1 ? 0 : undefined}
        className="dv-office-host"
        data-testid="drive-office-preview-host"
        data-readonly="true"
        data-passage-status={passageStatus}
        data-state={state}
        hidden={state === "error"}
      />
      {review && state !== "error" && (pageCount > 1 || editorKind === "board") && (
        <div className="dr-review-navigation" style={{ visibility: state === "ready" ? "visible" : "hidden" }}>
          {editorKind === "board" ? (
            <button type="button" className="text-button" onClick={fitContent}>
              {t("drive.review.fitContent")}
            </button>
          ) : (
            <>
              <IconButton
                icon={ChevronLeft}
                label={t("drive.review.previousSlide")}
                disabled={page === 0}
                onClick={() => showPage(page - 1)}
              />
              <span aria-live="polite">{t("drive.review.slideNumber", { current: page + 1, total: pageCount })}</span>
              <IconButton
                icon={ChevronRight}
                label={t("drive.review.nextSlide")}
                disabled={page + 1 === pageCount}
                onClick={() => showPage(page + 1)}
              />
            </>
          )}
        </div>
      )}
      {state === "loading" && (review || !(blob instanceof Blob)) && (
        <LoadingBar placement="overlay" label={t("drive.review.loading")} />
      )}
      {passageStatus === "unavailable" && (
        <p className="dv-note">
          <output>{t("drive.citationChanged")}</output>
        </p>
      )}
      {state === "error" && (
        <div className="dv-card dv-office-error" role="alert" data-testid="drive-office-preview-error">
          {/* oxlint-disable-next-line react/static-components -- The existing attachment family icon is selected by file type. */}
          <Icon size={48} aria-hidden />
          <strong>{t("drive.preview.officeUnavailable")}</strong>
          <span>
            {offline
              ? t("drive.startTheWorkspaceServerPnpmServe")
              : !review && errorDetail && errorDetail !== t("drive.preview.officeUnavailable")
                ? errorDetail
                : ""}
          </span>
          <div>
            <button type="button" className="secondary" onClick={retry}>
              <RefreshCw size={16} aria-hidden />
              {t("drive.preview.retry")}
            </button>
            {!review && (
              <button
                type="button"
                className="secondary"
                disabled={!onDownload}
                title={onDownload ? undefined : t("drive.askForAccess")}
                onClick={onDownload}
              >
                <Download size={16} aria-hidden />
                {t("drive.download")}
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

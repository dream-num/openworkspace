import { useSession } from "@open-workspace/client-core/account";
import { appById, appName, appOfKind, returnLabel } from "@open-workspace/client-core/apps";
import type { FileViewProps } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { PageSurface } from "@open-workspace/client-core/frames/PageSurface";
import { useT } from "@open-workspace/client-core/i18n";
import { currentPack } from "@open-workspace/client-core/interface";
import { can, formatBytes } from "@open-workspace/client-core/model";
import type { Kind } from "@open-workspace/client-core/model";
import { AppPanels, PanelButtons } from "@open-workspace/client-core/panels";
import { download, errorText, FileDialog, Popover, ProductIcon } from "@open-workspace/client-core/shell";
import { noteOpened, readUpload, updateFile } from "@open-workspace/client-core/storage";
import { capability, provideSurface, providerId } from "@open-workspace/client-core/surface";
import { UserText } from "@open-workspace/client-core/text";
import {
  ArrowLeft,
  ChevronDown,
  Download,
  EllipsisVertical,
  Lock,
  Pencil,
  Star,
  Trash2,
  StarFilled,
} from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { PreviewMedia } from "@open-workspace/client-core/ui/PreviewMedia";
import {
  editorsFor,
  isOfficePreviewable,
  officeFormatLabel,
  pdfForPreview,
  uploadIcon,
  uploadTone,
  viewerFor,
} from "@open-workspace/client-core/uploads";
import { DEFAULT_WORKSPACE } from "@open-workspace/core/context";
import type { KnowledgePassage } from "@open-workspace/core/knowledge";
import { versionInRoute } from "@open-workspace/core/navigation";
import "./drive.css";
import { FILE_RESOURCE } from "@open-workspace/core/surface";
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { EditCopyDialog } from "./EditCopyDialog";
import { fileLabel } from "./FileName";

// The Markdown renderer and Office read-only viewer load on demand so the entry script stays small.
// If Markdown cannot be loaded the file is still readable as the text it is.
const Markdown = lazy(() =>
  import("./Markdown").catch(() => ({ default: ({ source }: { source: string }) => <pre>{source}</pre> })),
);
const OfficePreview = lazy(() => import("./OfficePreview"));
// Text beyond this is left to the download: a preview does not need to hold a whole log in the page.
const TEXT_LIMIT = 2 * 1024 * 1024;

/** What the app that opens a kind of file is called. */
const productName = (kind: Kind) => {
  const app = appOfKind(kind);
  return app ? appName(app) : "";
};

/**
 * The viewer for a file Drive keeps as it was uploaded: pictures, video, audio, PDF, Office documents, Markdown and text
 * are shown read-only; anything else offers a download. Office and PDF files can be edited by creating a collaborative copy.
 */
export default function Preview({ file, files, back, returnTo }: FileViewProps) {
  const t = useT();
  const session = useSession();
  const workspace = session?.principal?.workspace?.id ?? DEFAULT_WORKSPACE;
  const [blob, setBlob] = useState<Blob>();
  const [url, setUrl] = useState<string>();
  const [text, setText] = useState<string>();
  const [error, setError] = useState("");
  const [waiting, setWaiting] = useState(false);
  const [citation, setCitation] = useState<{ passage?: KnowledgePassage; stale?: boolean }>();
  const [previewSnapshot, setPreviewSnapshot] = useState<unknown>(undefined);
  const [copyKind, setCopyKind] = useState<Kind>();
  const editButton = useRef<HTMLButtonElement>(null);
  const hash = location.hash;
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        const params = new URLSearchParams(hash.split("?")[1]),
          id = params.get("passage"),
          revision = params.get("revision");
        setCitation(undefined);
        if (id && revision)
          void callCapability<KnowledgePassage>("knowledge.passage.get", { id }).then(
            (hit) => {
              if (live)
                setCitation(
                  hit.resource.workspace === workspace &&
                    hit.resource.type === FILE_RESOURCE &&
                    hit.resource.id === file.id &&
                    hit.revision === revision
                    ? { passage: hit }
                    : { stale: true },
                );
            },
            () => {
              if (live) setCitation({ stale: true });
            },
          );
        return () => {
          live = false;
        };
      }),
    [hash, file.id, file.savedAt, workspace],
  );
  const page = citation?.passage?.anchor.kind === "page" ? citation.passage.anchor.page : undefined;
  const [renaming, setRenaming] = useState(false);
  const [undecoded, setUndecoded] = useState<string>();
  // An address can ask for the version that was submitted for approval. It is read as it was, and never edited.
  const version = versionInRoute(hash);
  const revision = `${file.id}:${version ? `v${version}` : file.savedAt}`;
  const broken = undecoded === revision;
  const failed = () => setUndecoded(revision);
  const viewer = viewerFor(file);
  const editors = editorsFor(file);
  const officePreview = isOfficePreviewable(file) && editors.length > 0;
  const format = officeFormatLabel(file);
  const { name } = fileLabel(file);
  const fileFrameOwnsWorkspacePlaces = currentPack()?.capabilities?.fileFrameOwnsWorkspacePlaces !== false;
  const canDownload = can(file, "canDownload");
  // Mounted originals are opened under their source's read permission.
  const restricted = !canDownload && !file.source;
  // A browser that cannot display TIFF or HEIC can still ask the image editor to convert it.
  const invalidPdf = viewer === "pdf" && broken && !url;
  const canDuplicate = can(file, "canDuplicate") && !restricted && !invalidPdf;
  const canRename = !version && can(file, "canEdit");
  const canTrash = can(file, "canTrash");
  const notAllowed = t("drive.askForAccess");
  const editUnavailable = invalidPdf ? t("drive.noPreviewAvailable") : !canDuplicate ? notAllowed : undefined;
  const save = blob && canDownload ? () => download(blob, file.name) : undefined;
  const Icon = uploadIcon(file);

  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        let objectUrl: string | undefined;
        setBlob(undefined);
        setText(undefined);
        setUrl(undefined);
        setPreviewSnapshot(undefined);
        setError("");
        setWaiting(false);
        if (restricted) return;
        void readUpload(file.id, version)
          .then(async (stored) => {
            if (!live) return;
            if (stored === undefined) {
              setWaiting(true);
              return;
            }
            const media = viewer === "pdf" ? await pdfForPreview(stored) : stored;
            if (!live) return;
            setBlob(stored);
            if (!media) {
              setUndecoded(revision);
              return;
            }
            if (viewer === "markdown" || viewer === "text") {
              const content = await stored.slice(0, TEXT_LIMIT).text();
              if (live) setText(content);
            } else if (viewer !== "none") {
              objectUrl = URL.createObjectURL(media);
              setUrl(objectUrl);
            }
          })
          .catch((error: unknown) => {
            if (live) setError(version ? t("drive.review.versionMissing") : errorText(error));
          });
        return () => {
          live = false;
          if (objectUrl) URL.revokeObjectURL(objectUrl);
        };
      }),
    [file.id, revision, viewer, restricted],
  );

  if (!canDuplicate && copyKind !== undefined) setCopyKind(undefined);
  if (!canRename && renaming) setRenaming(false);

  useEffect(() => {
    // What is offered to the assistant is the file as it is now.
    if (viewer !== "pdf" || version || file.trashedAt || restricted || broken) return;
    const resource = { workspace, type: FILE_RESOURCE, id: file.id };
    return provideSurface(
      () => ({
        moduleId: "drive",
        surfaceId: `drive:pdf:${file.id}`,
        providerId: providerId("drive", "pdf"),
        resources: [resource],
        contentRefs: [{ resource, ...capability("drive.pdf.read", { id: file.id }, "the open PDF") }],
        viewState: { pdf: { id: file.id, name: file.name, kind: file.kind, mediaType: file.mediaType } },
      }),
      "editor",
    );
  }, [viewer, file.id, file.name, file.kind, file.mediaType, file.trashedAt, workspace, restricted, broken, version]);

  useEffect(() => noteOpened(file.id), [file.id]);

  const act = (operation: () => Promise<unknown>) => {
    setError("");
    void operation().catch((error: unknown) => setError(errorText(error)));
  };

  return (
    <PageSurface mode="file" app={appById("drive")} title={file.name} chrome={{ bar: false }}>
      <main className="dv">
        <header className="dv-bar">
          {/* Opened from a Chat thread, the arrow leads back there (CHAT-043). */}
          {returnTo ? (
            <a
              className="dv-button"
              href={`#${returnTo.route}`}
              aria-label={t(returnLabel(returnTo))}
              title={t(returnLabel(returnTo))}
            >
              <ArrowLeft size={20} className="ow-mirror" />
            </a>
          ) : (
            <a className="dv-button" href={back} aria-label={t("drive.close")} title={t("drive.close")}>
              <ArrowLeft size={20} className="ow-mirror" />
            </a>
          )}
          {/* oxlint-disable-next-line react/static-components -- The preview header uses the shared icon registry for the active file type. */}
          <Icon size={20} className="dv-kind" aria-hidden />
          <h1 title={file.name} aria-label={file.name}>
            <UserText>{name}</UserText>
          </h1>
          {file.aiDisclosure?.containsAiGenerated && (
            <span className="dr-ai-badge" data-testid="drive-preview-ai-badge" title={t("drive.aiDisclosure.means")}>
              {t("drive.aiDisclosure.containsAi")}
            </span>
          )}
          {format && (
            <span
              className={`dv-original-badge tone-${uploadTone(file)}`}
              data-testid="drive-preview-original-badge"
              title={t("drive.preview.originalTooltip")}
            >
              <Lock size={16} aria-hidden />
              <span>{t("drive.preview.originalBadge", { format })}</span>
            </span>
          )}
          {version && (
            <span className="dv-original-badge">{t("drive.approvals.versionTag", { version: String(version) })}</span>
          )}
          <span className="dv-space" />
          {viewer === "pdf" && !restricted && !broken && (
            <>
              <AppPanels current="drive" />
              {fileFrameOwnsWorkspacePlaces && <PanelButtons />}
            </>
          )}
          {editors.length > 0 && !version && (
            <fieldset
              className={`dv-edit-group ${editors.length > 1 ? "dv-edit-group-split" : ""}`}
              disabled={!canDuplicate || !blob}
              title={editUnavailable}
            >
              <button
                type="button"
                className="primary dv-edit-btn"
                ref={editButton}
                data-testid="drive-preview-edit-btn"
                title={editUnavailable ?? t("drive.preview.editWithApp", { app: productName(editors[0]) })}
                onClick={() => setCopyKind(editors[0])}
              >
                <Pencil size={16} aria-hidden />
                <span>{t("drive.preview.edit")}</span>
              </button>
              {editors.length > 1 && (
                <Popover
                  className="dv-edit-split"
                  label={t("drive.preview.editOptions")}
                  icon={<ChevronDown size={16} />}
                >
                  {editors.map((kind) => (
                    <button key={kind} type="button" onClick={() => setCopyKind(kind)}>
                      <ProductIcon kind={kind} size={20} />
                      <span>{t("drive.preview.editAsCopy", { app: productName(kind) })}</span>
                    </button>
                  ))}
                </Popover>
              )}
            </fieldset>
          )}
          <button
            type="button"
            className="dv-button"
            aria-label={t("drive.download")}
            title={canDownload ? t("drive.download") : notAllowed}
            disabled={!save}
            onClick={save}
          >
            <Download size={20} />
          </button>
          <Popover className="dv-menu" label={t("drive.moreActions")} icon={<EllipsisVertical size={20} />}>
            <button
              type="button"
              disabled={!canRename}
              title={canRename ? undefined : notAllowed}
              onClick={() => setRenaming(true)}
            >
              <Pencil size={16} /> {t("drive.rename")}
            </button>
            <button type="button" onClick={() => act(() => updateFile(file.id, { starred: !file.starred }))}>
              {file.starred ? <StarFilled size={16} /> : <Star size={16} />}{" "}
              {t(file.starred ? "drive.removeStar" : "drive.addStar")}
            </button>
            <button
              type="button"
              className="destructive"
              disabled={!canTrash}
              title={canTrash ? undefined : notAllowed}
              onClick={() =>
                act(async () => {
                  await updateFile(file.id, { trashedAt: Date.now() });
                  window.location.hash = back;
                })
              }
            >
              <Trash2 size={16} /> {t("drive.moveToTrash2")}
            </button>
          </Popover>
        </header>
        {citation?.stale && (
          <p className="dv-note">
            <output>{t("drive.citationChanged")}</output>
          </p>
        )}
        {error && (
          <p className="error dv-error" role="alert">
            {error}
          </p>
        )}
        {restricted ? (
          <div className="dv-stage">
            <output className="dv-card">
              <Lock size={48} aria-hidden />
              <strong>{t("drive.preview.restricted")}</strong>
              <span>{notAllowed}</span>
            </output>
          </div>
        ) : (
          <div
            className={`dv-stage ${officePreview ? "dv-office" : `dv-${broken ? "none" : viewer}`}`}
            data-version={version}
          >
            {!error && (waiting || (!officePreview && viewer !== "none" && !blob)) && (
              <LoadingBar placement="overlay" label={t("drive.waitingForFileContent")} />
            )}
            {(viewer === "image" || viewer === "video") && url && !broken && (
              <PreviewMedia kind={viewer} src={url} name={file.name} onError={failed} />
            )}
            {viewer === "audio" && url && !broken && (
              <div className="dv-card">
                {/* oxlint-disable-next-line react/static-components -- The restricted viewer uses the file type icon from the shared attachment registry. */}
                <Icon size={48} />
                <PreviewMedia kind="audio" src={url} name={file.name} onError={failed} />
              </div>
            )}
            {viewer === "pdf" && url && !broken && (
              <PreviewMedia kind="pdf" src={page ? url + "#page=" + page : url} name={file.name} onError={failed} />
            )}
            {viewer === "markdown" && text !== undefined && (
              <Suspense fallback={<LoadingBar placement="overlay" />}>
                <Markdown
                  source={text}
                  offset={citation?.passage?.anchor.kind === "paragraph" ? citation.passage.anchor.start : undefined}
                />
              </Suspense>
            )}
            {viewer === "text" && text !== undefined && (
              <article className="dv-paper">
                <pre>{text}</pre>
                {(blob?.size ?? 0) > TEXT_LIMIT && (
                  <p className="dv-note">{t("drive.thePreviewShowsTheBeginningOf")}</p>
                )}
              </article>
            )}
            {/* A single indicator spans the download, the viewer chunk and conversion of the original. */}
            {officePreview && !waiting && !error && (
              <div className="dv-office-loading" data-testid="drive-office-preview-loading">
                <LoadingBar label={t("drive.preview.loadingOffice", { name })} />
              </div>
            )}
            {officePreview && !waiting && blob && (
              <Suspense fallback={null}>
                <OfficePreview
                  file={file}
                  blob={blob}
                  editorKind={editors[0]}
                  passage={citation?.passage}
                  onSnapshot={setPreviewSnapshot}
                  onDownload={save}
                />
              </Suspense>
            )}
            {(viewer === "none" || broken) && !officePreview && !waiting && (
              <div className="dv-card">
                {/* oxlint-disable-next-line react/static-components -- The fallback viewer selects a stable icon from the attachment registry. */}
                <Icon size={48} />
                <strong>{t("drive.noPreviewAvailable")}</strong>
                <span>{formatBytes(file.size ?? 0)}</span>
                <div>
                  {editors[0] && !version && !invalidPdf && (
                    <button
                      type="button"
                      className="primary"
                      disabled={!blob || !canDuplicate}
                      title={editUnavailable}
                      onClick={() => setCopyKind(editors[0])}
                    >
                      {t("drive.preview.editWithApp", { app: productName(editors[0]) })}
                    </button>
                  )}
                  <button
                    type="button"
                    className="secondary"
                    disabled={!save}
                    title={canDownload ? undefined : notAllowed}
                    onClick={save}
                  >
                    <Download size={16} /> {t("drive.download")}
                  </button>
                </div>
              </div>
            )}
          </div>
        )}
        {copyKind && (
          <EditCopyDialog
            file={file}
            initialKind={copyKind}
            previewSnapshot={previewSnapshot}
            onClose={() => {
              setCopyKind(undefined);
              // The Office viewer can claim focus while the dialog loads after a resize.
              if (officePreview) requestAnimationFrame(() => editButton.current?.focus());
            }}
          />
        )}
        {renaming && (
          <FileDialog
            action={{ type: "name", file }}
            files={files}
            onClose={() => setRenaming(false)}
            onSubmit={async (value) => {
              await updateFile(file.id, { name: value });
            }}
          />
        )}
      </main>
    </PageSurface>
  );
}

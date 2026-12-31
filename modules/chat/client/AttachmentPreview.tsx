import { kindById } from "@open-workspace/client-core/apps";
import { useOfficePreview } from "@open-workspace/client-core/editor/office-preview";
import { useT } from "@open-workspace/client-core/i18n";
import { can, formatBytes } from "@open-workspace/client-core/model";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { fileAsNow, readContent, readTextSource } from "@open-workspace/client-core/storage";
import { ExternalLink, Play, ProgressActivity, X } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { PreviewMedia } from "@open-workspace/client-core/ui/PreviewMedia";
import { TextPreview } from "@open-workspace/client-core/ui/TextPreview";
import {
  editorsFor,
  isOfficePreviewable,
  pdfForPreview,
  uploadIcon,
  viewerFor,
} from "@open-workspace/client-core/uploads";
import { routes } from "@open-workspace/core/api";
import { createElement, useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ImageLightbox, releaseMediaElement } from "./MediaViewer";
import type { QueuedAttachment } from "./upload-queue";

const nativeOffice = new Set(["doc", "smartdoc", "sheet", "slide"]);

// The standalone preview cannot enforce the Drive editor's watermark or copy and print restrictions.
function canPreview(file: WorkspaceFile) {
  return (
    !file.protected &&
    !file.watermark &&
    can(file, "canRead") &&
    can(file, "canPrint") &&
    can(file, "canCopy") &&
    can(file, "canDownload") &&
    can(file, "canExport") &&
    can(file, "canDuplicate")
  );
}

type Preview = { file: WorkspaceFile; state: "checking" | "unavailable" | "ready"; src?: string };

type DocumentContent =
  | { type: "office"; source: Blob | { snapshot: unknown }; kind: string }
  | { type: "pdf"; url: string }
  | { type: "text"; source: NonNullable<Awaited<ReturnType<typeof readTextSource>>> }
  | { type: "unavailable" };

async function loadDocument(file: WorkspaceFile, signal: AbortSignal, local?: File): Promise<DocumentContent> {
  const native = file.kind !== "upload";
  let office: string | undefined;
  if (native && nativeOffice.has(file.kind)) office = file.kind;
  else if (!native && isOfficePreviewable(file)) office = editorsFor(file)[0];
  const viewer = viewerFor(file);
  if (!office && (native || !["text", "markdown", "pdf"].includes(viewer))) return { type: "unavailable" };
  if (!office && (viewer === "markdown" || viewer === "text")) {
    const source = local ?? (await readTextSource(file.id, signal));
    return source ? { type: "text", source } : { type: "unavailable" };
  }
  const content = local ?? (await readContent(file.id));
  if (office && (native || content instanceof Blob)) {
    return { type: "office", kind: office, source: content instanceof Blob ? content : { snapshot: content } };
  }
  if (!(content instanceof Blob)) return { type: "unavailable" };
  if (viewer === "pdf") {
    const pdf = await pdfForPreview(content);
    return pdf ? { type: "pdf", url: URL.createObjectURL(pdf) } : { type: "unavailable" };
  }
  return { type: "unavailable" };
}

function OfficePreview({
  file,
  content,
}: {
  file: WorkspaceFile;
  content: Extract<DocumentContent, { type: "office" }>;
}) {
  const t = useT();
  const { hostRef, state } = useOfficePreview(file, content.source, content.kind, t("chat.media.noPreview"));
  return (
    <>
      <div ref={hostRef} className="ch-preview-office" data-state={state} hidden={state === "error"} />
      {state === "loading" && <LoadingBar placement="overlay" label={t("chat.loading")} />}
      {state === "error" && <p role="alert">{t("chat.media.noPreview")}</p>}
    </>
  );
}

function DocumentPreview({ file, local }: { file: WorkspaceFile; local?: File }) {
  const t = useT();
  const [content, setContent] = useState<DocumentContent>();
  useEffect(() => {
    let live = true;
    let url: string | undefined;
    const controller = new AbortController();
    void loadDocument(file, controller.signal, local).then(
      (result) => {
        if (result.type === "pdf") {
          if (!live) {
            URL.revokeObjectURL(result.url);
            return;
          }
          url = result.url;
        }
        if (live) setContent(result);
      },
      () => {
        if (live) setContent({ type: "unavailable" });
      },
    );
    return () => {
      live = false;
      controller.abort();
      if (url) URL.revokeObjectURL(url);
    };
  }, [file, local]);
  if (!content) return <LoadingBar placement="overlay" label={t("chat.loading")} />;
  if (content.type === "office") return <OfficePreview file={file} content={content} />;
  if (content.type === "pdf") return <PreviewMedia kind="pdf" src={content.url} name={file.name} />;
  if (content.type === "text") return <TextPreview source={content.source} markdown={viewerFor(file) === "markdown"} />;
  return (
    <p>
      <output>{t("chat.media.noPreview")}</output>
    </p>
  );
}

function PreviewDialog({
  file,
  state,
  local,
  src,
  driveHref,
  onClose,
}: Preview & {
  local?: File;
  driveHref?: string;
  onClose(): void;
}) {
  const t = useT();
  const dialog = useRef<HTMLDialogElement>(null);
  const [failed, setFailed] = useState(false);
  const video = src && viewerFor(file) === "video";
  const close = t(video ? "chat.media.closeVideo" : "chat.close");
  useEffect(() => {
    const element = dialog.current!;
    element.showModal();
    return () => element.close();
  }, []);
  useEffect(() => {
    const media = dialog.current?.querySelector<HTMLMediaElement>("video, audio");
    return () => releaseMediaElement(media ?? null);
  }, [src]);
  return createPortal(
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/click-events-have-key-events -- Only a backdrop click closes the preview here. Escape uses the native cancel event.
    <dialog
      ref={dialog}
      className="ch-file-preview"
      aria-label={file.name}
      onCancel={onClose}
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <header className="ch-lightbox-bar">
        <span className="ch-lightbox-title" title={file.name}>
          {file.name}
        </span>
        {file.size !== undefined && <small>{formatBytes(file.size)}</small>}
        {driveHref && (
          <a
            className="ch-lightbox-btn ch-lightbox-drive"
            href={driveHref}
            target="_blank"
            rel="noopener noreferrer"
            aria-label={t("chat.media.openInDrive")}
            title={t("chat.media.openInDrive")}
          >
            <ExternalLink size={18} aria-hidden="true" />
            <span>{t("chat.media.openInDrive")}</span>
          </a>
        )}
        <button type="button" autoFocus className="ch-lightbox-btn" aria-label={close} title={close} onClick={onClose}>
          <X size={20} />
        </button>
      </header>
      <div className="ch-file-stage">
        {state === "checking" ? (
          <LoadingBar placement="overlay" label={t("chat.loading")} />
        ) : state === "unavailable" ? (
          <p>
            <output>{t("chat.media.noPreview")}</output>
          </p>
        ) : failed ? (
          <p role="alert">{t(video ? "chat.media.videoError" : "chat.media.noPreview")}</p>
        ) : !src ? (
          <DocumentPreview file={file} local={local} />
        ) : (
          <PreviewMedia
            kind={video ? "video" : "audio"}
            src={src}
            name={file.name}
            autoPlay
            onError={() => setFailed(true)}
          />
        )}
      </div>
    </dialog>,
    document.body,
  );
}

function attachmentViewer({ drive, file, name }: QueuedAttachment) {
  if (drive && drive.kind !== "upload") return "none";
  return viewerFor(drive ?? { name, mediaType: file?.type });
}

/** Drafts preview the exact local selection even while uploading. Drive bytes are requested only on open. */
export function AttachmentButton({
  entry,
  entries,
  viewers,
  onEdit,
}: {
  entry: QueuedAttachment;
  entries: readonly QueuedAttachment[];
  viewers?: number;
  onEdit(entry: QueuedAttachment, image: HTMLImageElement): void;
}) {
  const t = useT();
  const trigger = useRef<HTMLButtonElement>(null);
  const statusId = useId();
  const [preview, setPreview] = useState<Preview & { entry: QueuedAttachment }>();
  // Escape can make a pointer-opened dialog restore :focus-visible. Keep focus without implying a selection.
  const [pointerPreview, setPointerPreview] = useState(false);
  const { drive, file, name } = entry;
  const info = drive ?? { name, mediaType: file?.type };
  const viewer = attachmentViewer(entry);
  const Icon = (drive && drive.kind !== "upload" ? kindById(drive.kind)?.icon : undefined) ?? uploadIcon(info);
  const image = viewer === "image",
    video = viewer === "video";
  const label = t(image ? "chat.media.viewImage" : video ? "chat.media.playVideo" : "chat.media.preview", { name });
  const sharing =
    viewers && entry.staged
      ? t("chat.upload.viewOnSend", { size: formatBytes(entry.staged.size), count: viewers })
      : undefined;
  const thumbnail = drive && !canPreview(drive) ? undefined : entry.preview;
  const showingImage = preview?.src && viewerFor(preview.file) === "image";

  const pictures = showingImage
    ? entries.filter((item) => (item.drive ? canPreview(item.drive) : item.file) && attachmentViewer(item) === "image")
    : [];
  const index = pictures.findIndex((item) => item.key === preview?.entry.key);

  async function open(item: QueuedAttachment) {
    if (item.drive) {
      // Permissions can change while a draft is open. A late reply must not reopen a dismissed dialog.
      const pending = { entry: item, file: item.drive, state: "checking" } as const;
      setPreview(pending);
      const current = await fileAsNow(item.drive.id).catch(() => null);
      setPreview((active) => {
        if (active !== pending) return active;
        if (!current || !canPreview(current)) return { ...pending, state: "unavailable" };
        const media = current.kind === "upload" && ["image", "video", "audio"].includes(viewerFor(current));
        return { entry: item, file: current, state: "ready", src: media ? routes.fileContent(current.id) : undefined };
      });
      return;
    }
    if (!item.file) return;
    const source = {
      id: item.key,
      kind: "upload",
      name: item.name,
      mediaType: item.file.type,
      size: item.file.size,
      parentId: null,
      createdAt: 0,
      modifiedAt: 0,
    };
    const media = attachmentViewer(item);
    const src =
      media === "image" || media === "video" || media === "audio" ? URL.createObjectURL(item.file) : undefined;
    setPreview({ entry: item, file: source, state: "ready", src });
  }
  function close() {
    setPreview(undefined);
    // The native dialog keeps the rest of the page inert until React unmounts it.
    if (!showingImage) requestAnimationFrame(() => trigger.current?.focus({ preventScroll: true }));
  }
  useEffect(
    () => () => {
      if (preview?.src && preview.entry.file) URL.revokeObjectURL(preview.src);
    },
    [preview],
  );

  return (
    <>
      <button
        type="button"
        ref={trigger}
        className="ch-queue-open"
        aria-label={label}
        aria-describedby={sharing ? statusId : undefined}
        aria-haspopup="dialog"
        title={label}
        disabled={!file && !drive}
        data-pointer-preview={pointerPreview || undefined}
        onClick={(event) => {
          setPointerPreview(event.detail > 0);
          void open(entry);
        }}
        onBlur={() => {
          if (!preview) setPointerPreview(false);
        }}
      >
        <span className="ch-queue-thumb" aria-hidden="true">
          {thumbnail ? (
            <img src={thumbnail} alt="" draggable={false} />
          ) : entry.state === "uploading" ? (
            <ProgressActivity size={16} className="ch-spin" />
          ) : (
            createElement(Icon, { size: 18 })
          )}
          {video && thumbnail && (
            <span className="ch-queue-play">
              <Play size={18} filled />
            </span>
          )}
        </span>
        <span className="ch-queue-meta">
          <span className="ch-queue-name">{name}</span>
          {entry.state === "uploading" && (
            <small className="ch-queue-status">
              <output>
                {t("chat.uploading")} {entry.progress !== undefined && entry.progress + "%"}
              </output>
            </small>
          )}
          {entry.state === "ready" && (
            <small className="ch-queue-status ready" id={statusId}>
              {sharing ??
                (entry.staged
                  ? t(file ? "chat.upload.private" : "chat.upload.restored", { size: formatBytes(entry.staged.size) })
                  : t("chat.upload.ready"))}
            </small>
          )}
          {entry.state === "failed" && (
            <small className="ch-queue-status failed" role="alert">
              {entry.error || t("chat.upload.failed")}
            </small>
          )}
        </span>
      </button>
      {preview &&
        (showingImage && preview.src ? (
          <ImageLightbox
            name={preview.file.name}
            src={preview.src}
            fileId={preview.entry.drive?.id}
            triggerRef={trigger}
            navigation={
              index < 0
                ? undefined
                : { occurrence: preview.entry.key, index, count: pictures.length, go: (at) => void open(pictures[at]) }
            }
            onClose={close}
            onEdit={(picture) => {
              onEdit(preview.entry, picture);
              close();
            }}
          />
        ) : (
          <PreviewDialog
            {...preview}
            local={preview.entry.file}
            driveHref={
              preview.entry.id && !preview.entry.staged ? `#/file/${encodeURIComponent(preview.entry.id)}` : undefined
            }
            onClose={close}
          />
        ))}
    </>
  );
}

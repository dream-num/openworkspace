import type { FileCard } from "@open-workspace/chat-contracts";
import { workspaceClipboard } from "@open-workspace/client-core/clipboard";
import { useT } from "@open-workspace/client-core/i18n";
import { formatBytes } from "@open-workspace/client-core/model";
import { fileAsNow } from "@open-workspace/client-core/storage";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Copy,
  Crop,
  ExternalLink,
  Fit,
  Play,
  X,
  ZoomIn,
  ZoomOut,
} from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { routes } from "@open-workspace/core/api";
import { useLayoutEffect, useCallback, useEffect, useRef, useState } from "react";
import type { PointerEvent, RefObject } from "react";
import { createPortal } from "react-dom";

/*
 * In-chat media presentation (CHAT-043, CHAT-152):
 *   - ImageLightbox opens uploaded images directly inside Chat with zoom, pan, reset, keyboard and touch gestures
 *     without changing location.hash, preserving timeline scroll and restoring focus to its trigger on close.
 *   - InlineVideoCard renders a lazy thumbnail/poster with zero requests to the original video bytes until Play,
 *     then streams and seeks inline via Drive's authorized byte-range content route (206 Partial Content), releasing
 *     decoders on collapse/unmount and degrading cleanly on codec or non-range failures.
 */

export const ZOOM_MIN = 0.5;
export const ZOOM_MAX = 5;
export const ZOOM_STEP = 0.5;

export function clampZoom(value: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(value * 100) / 100));
}

export function releaseMediaElement(media: HTMLMediaElement | null) {
  if (!media) return;
  try {
    media.pause();
    media.removeAttribute("src");
    media.load();
  } catch {
    // Ignore teardown errors when the element is already detached.
  }
}

/** Copy the full picture already loaded by the viewer, independent of zoom and pan. */
async function asPng(image: HTMLImageElement, fileId: string | undefined) {
  // Drive can allow viewing and downloading but forbid copying, even after the picture was opened.
  if (fileId !== undefined) {
    const file = await fileAsNow(fileId);
    if (!file?.capabilities?.canRead || !file.capabilities.canCopy) throw new Error("Copy unavailable.");
  }
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("Canvas unavailable.");
  context.drawImage(image, 0, 0, canvas.width, canvas.height);
  return new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error("Could not encode image."))), "image/png");
  });
}

function CopyImage({ image, fileId }: { image?: HTMLImageElement; fileId: string | undefined }) {
  const t = useT();
  const [result, setResult] = useState<boolean>();
  useEffect(() => {
    if (result === undefined) return;
    const timer = window.setTimeout(() => setResult(undefined), 2500);
    return () => window.clearTimeout(timer);
  }, [result]);

  async function copy() {
    if (!image) return;
    const clipboard = workspaceClipboard();
    if (!clipboard.capabilities().image) return setResult(false);
    const png = asPng(image, fileId);
    // Hand over the promise during the click, while the browser permits a clipboard write.
    const copied = await Promise.all([clipboard.copyImage(png), png]).then(
      ([ok]) => ok,
      () => false,
    );
    setResult(copied);
  }

  const label = t("chat.media.copyImage");
  return (
    <>
      <button
        type="button"
        className="ch-lightbox-btn ch-lightbox-copy"
        aria-label={label}
        title={label}
        disabled={!image}
        onClick={() => void copy()}
      >
        {result ? <Check size={18} aria-hidden="true" /> : <Copy size={18} aria-hidden="true" />}
        <span>{label}</span>
      </button>
      {result !== undefined && (
        <output className="ch-lightbox-feedback">
          {t(result ? "chat.media.imageCopied" : "chat.media.imageCopyFailed")}
        </output>
      )}
    </>
  );
}

export function ImageLightbox({
  name,
  src,
  fileId,
  driveHref,
  navigation,
  triggerRef,
  onClose,
  onEdit,
}: {
  name: string;
  src: string;
  /** Only an unsent local file has no Drive id. */
  fileId: string | undefined;
  driveHref?: string;
  navigation?: { occurrence: string; index: number; count: number; go(index: number): void };
  triggerRef: RefObject<HTMLButtonElement | null>;
  onClose(): void;
  onEdit?(image: HTMLImageElement): void;
}) {
  const t = useT();
  const [scale, setScale] = useState(1);
  const [offset, setOffset] = useState({ x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);
  const [failed, setFailed] = useState(false);
  const [loaded, setLoaded] = useState<HTMLImageElement>();

  const dialogRef = useRef<HTMLDivElement>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const scaleRef = useRef(scale);
  useLayoutEffect(() => {
    scaleRef.current = scale;
  });
  const offsetRef = useRef(offset);
  useLayoutEffect(() => {
    offsetRef.current = offset;
  });

  const pointers = useRef(new Map<number, { x: number; y: number }>());
  const dragState = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    originX: number;
    originY: number;
    moved: boolean;
    onBackdrop: boolean;
  } | null>(null);
  const pinchState = useRef<{ startDistance: number; startScale: number } | null>(null);

  // The same file can appear in consecutive messages.
  const picture = `${navigation?.occurrence ?? ""}:${src}`;
  const [previousPicture, setPreviousPicture] = useState(picture);
  if (previousPicture !== picture) {
    setPreviousPicture(picture);
    setScale(1);
    setOffset({ x: 0, y: 0 });
    setDragging(false);
    setLoaded(undefined);
    setFailed(false);
  }
  useLayoutEffect(() => {
    pointers.current.clear();
    dragState.current = null;
    pinchState.current = null;
  }, [picture]);

  const gallery = navigation && navigation.count > 1 ? navigation : undefined;

  const panTo = useCallback(
    (x: number, y: number) => {
      // Keep the original fitted area covered even during a long inertial scroll.
      const extra = Math.max(0, scaleRef.current - 1) / 2;
      const limit = (value: number, size: number) => Math.max(-size * extra, Math.min(size * extra, value));
      offsetRef.current = { x: limit(x, loaded?.clientWidth ?? 0), y: limit(y, loaded?.clientHeight ?? 0) };
      setOffset(offsetRef.current);
    },
    [loaded],
  );

  const zoomTo = useCallback(
    (value: number, anchor?: { clientX: number; clientY: number }) => {
      const next = clampZoom(value);
      const ratio = next / scaleRef.current;
      // Narrow galleries reserve space below the picture for the arrows. Use the unscaled image center.
      const stage = stageRef.current;
      let x = 0;
      let y = 0;
      if (anchor && stage && loaded) {
        const bounds = stage.getBoundingClientRect();
        x = anchor.clientX - bounds.left - loaded.offsetLeft - loaded.offsetWidth / 2;
        y = anchor.clientY - bounds.top - loaded.offsetTop - loaded.offsetHeight / 2;
      }
      // Keep the point under the fingers still. Consecutive events can arrive before React paints.
      scaleRef.current = next;
      setScale(next);
      panTo(x + (offsetRef.current.x - x) * ratio, y + (offsetRef.current.y - y) * ratio);
    },
    [loaded, panTo],
  );

  const zoomIn = useCallback(() => zoomTo(scaleRef.current + ZOOM_STEP), [zoomTo]);
  const zoomOut = useCallback(() => zoomTo(scaleRef.current - ZOOM_STEP), [zoomTo]);
  const resetView = useCallback(() => zoomTo(1), [zoomTo]);

  // Capture focus on open without scrolling the underlying timeline, and restore focus to the trigger on close.
  useEffect(() => {
    const opener =
      triggerRef.current ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null);
    closeRef.current?.focus({ preventScroll: true });
    return () => {
      opener?.focus({ preventScroll: true });
    };
  }, [triggerRef]);

  // Keyboard shortcuts and Tab focus trapping inside the modal dialog.
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onClose();
        return;
      }
      if (event.key === "+" || event.key === "=") {
        event.preventDefault();
        zoomIn();
        return;
      }
      if (event.key === "-" || event.key === "_") {
        event.preventDefault();
        zoomOut();
        return;
      }
      if (event.key === "0") {
        event.preventDefault();
        resetView();
        return;
      }
      if (
        scaleRef.current > 1 &&
        (event.key === "ArrowLeft" ||
          event.key === "ArrowRight" ||
          event.key === "ArrowUp" ||
          event.key === "ArrowDown")
      ) {
        event.preventDefault();
        const delta = 40;
        panTo(
          offsetRef.current.x + (event.key === "ArrowLeft" ? delta : event.key === "ArrowRight" ? -delta : 0),
          offsetRef.current.y + (event.key === "ArrowUp" ? delta : event.key === "ArrowDown" ? -delta : 0),
        );
        return;
      }
      if (
        gallery &&
        (event.key === "ArrowLeft" || event.key === "ArrowRight") &&
        !event.altKey &&
        !event.metaKey &&
        !event.ctrlKey
      ) {
        event.preventDefault();
        event.stopPropagation();
        const next = gallery.index + (event.key === "ArrowLeft" ? -1 : 1);
        if (next >= 0 && next < gallery.count) gallery.go(next);
        return;
      }
      if (event.key === "Tab" && dialogRef.current) {
        const focusables = [
          ...dialogRef.current.querySelectorAll<HTMLElement>(
            'button:not(:disabled), a[href], [tabindex]:not([tabindex="-1"])',
          ),
        ];
        if (!focusables.length) return;
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        // At either end an arrow can become disabled and leave focus on the document body.
        const active = document.activeElement;
        if (!focusables.some((item) => item === active) || active === (event.shiftKey ? first : last)) {
          event.preventDefault();
          (event.shiftKey ? last : first).focus({ preventScroll: true });
        }
      }
    }
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [onClose, zoomIn, zoomOut, resetView, gallery, panTo]);

  // Browsers expose trackpad scrolling and some mouse wheels as identical pixel deltas.
  useEffect(() => {
    const stage = stageRef.current;
    if (!stage) return;
    let gestureStart: number | undefined;
    function onWheel(event: WheelEvent) {
      event.preventDefault();
      if (gestureStart !== undefined) return;
      const pixels = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL;
      if (!pixels && event.deltaY) {
        zoomTo(scaleRef.current - Math.sign(event.deltaY) * 0.25, event);
      } else if (event.ctrlKey || event.metaKey) {
        // Chromium and Firefox deliver pinch as Ctrl+wheel.
        zoomTo(scaleRef.current * Math.exp(-event.deltaY / 100), event);
      } else if (scaleRef.current > 1) {
        panTo(offsetRef.current.x - event.deltaX, offsetRef.current.y - event.deltaY);
      }
    }
    // Safari sends a cumulative scale, relative to the start of this gesture.
    function onGesture(event: Event) {
      event.preventDefault();
      if (event.type === "gestureend") {
        gestureStart = undefined;
      } else if (event.type === "gesturestart") {
        gestureStart = scaleRef.current;
      } else if (gestureStart !== undefined && pointers.current.size < 2) {
        const gesture = event as MouseEvent & { scale: number };
        const positioned = Number.isFinite(gesture.clientX) && Number.isFinite(gesture.clientY);
        zoomTo(gestureStart * gesture.scale, positioned ? gesture : undefined);
      }
    }
    stage.addEventListener("wheel", onWheel, { passive: false });
    const gestures = ["gesturestart", "gesturechange", "gestureend"];
    for (const type of gestures) stage.addEventListener(type, onGesture, { passive: false });
    return () => {
      stage.removeEventListener("wheel", onWheel);
      for (const type of gestures) stage.removeEventListener(type, onGesture);
    };
  }, [zoomTo, panTo]);

  function onPointerDown(event: PointerEvent<HTMLDivElement>) {
    if (event.pointerType === "mouse" && event.button !== 0) return;
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      /* synthetic events may not support capture */
    }
    pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
    if (pointers.current.size === 2) {
      const [first, second] = [...pointers.current.values()];
      const distance = Math.hypot(first.x - second.x, first.y - second.y);
      pinchState.current = { startDistance: Math.max(1, distance), startScale: scaleRef.current };
      dragState.current = null;
      setDragging(false);
      return;
    }
    if (pointers.current.size === 1) {
      dragState.current = {
        pointerId: event.pointerId,
        startX: event.clientX,
        startY: event.clientY,
        originX: offsetRef.current.x,
        originY: offsetRef.current.y,
        moved: false,
        onBackdrop: event.target === event.currentTarget,
      };
      if (scaleRef.current > 1 && event.target !== event.currentTarget) setDragging(true);
    }
  }

  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    if (!pointers.current.has(event.pointerId)) return;
    pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
    if (pointers.current.size === 2 && pinchState.current) {
      const [first, second] = [...pointers.current.values()];
      const distance = Math.hypot(first.x - second.x, first.y - second.y);
      zoomTo(pinchState.current.startScale * (distance / pinchState.current.startDistance), {
        clientX: (first.x + second.x) / 2,
        clientY: (first.y + second.y) / 2,
      });
      return;
    }
    const active = dragState.current;
    if (!active || active.pointerId !== event.pointerId) return;
    const dx = event.clientX - active.startX;
    const dy = event.clientY - active.startY;
    if (Math.hypot(dx, dy) > 4) active.moved = true;
    if (scaleRef.current > 1) {
      setDragging(true);
      panTo(active.originX + dx, active.originY + dy);
    }
  }

  function endPointer(event: PointerEvent<HTMLDivElement>, cancelled: boolean) {
    pointers.current.delete(event.pointerId);
    const active = dragState.current;
    if (active && active.pointerId === event.pointerId) {
      dragState.current = null;
      setDragging(false);
      if (!cancelled && active.onBackdrop && !active.moved) onClose();
    }
    if (pointers.current.size < 2) pinchState.current = null;
  }

  const percent = Math.round(scale * 100);

  return createPortal(
    <div
      ref={dialogRef}
      className="ch-lightbox"
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The lightbox manages its own fullscreen layer and restores focus to the attachment.
      role="dialog"
      aria-modal="true"
      aria-label={t("chat.media.imageViewer", { name })}
      data-zoom={percent}
      data-gallery={gallery ? "" : undefined}
    >
      <header className="ch-lightbox-bar">
        <span className="ch-lightbox-title" title={name}>
          {name}
        </span>
        {gallery && (
          <span className="ch-lightbox-position" aria-live="polite">
            {gallery.index + 1} / {gallery.count}
          </span>
        )}
        <div className="ch-lightbox-controls">
          <div className="ch-lightbox-scale">
            <button
              type="button"
              className="ch-lightbox-btn"
              aria-label={t("chat.media.zoomOut")}
              title={t("chat.media.zoomOut")}
              disabled={scale <= ZOOM_MIN}
              onClick={() => zoomOut()}
            >
              <ZoomOut size={20} aria-hidden="true" />
            </button>
            <span className="ch-lightbox-zoom" aria-live="polite" data-testid="lightbox-zoom-level">
              {percent}%
            </span>
            <button
              type="button"
              className="ch-lightbox-btn"
              aria-label={t("chat.media.zoomIn")}
              title={t("chat.media.zoomIn")}
              disabled={scale >= ZOOM_MAX}
              onClick={() => zoomIn()}
            >
              <ZoomIn size={20} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="ch-lightbox-btn ch-lightbox-reset"
              aria-label={t("chat.media.reset")}
              title={t("chat.media.reset")}
              onClick={resetView}
            >
              <Fit size={18} aria-hidden="true" />
            </button>
          </div>
          <CopyImage key={picture} fileId={fileId} image={failed ? undefined : loaded} />
          {onEdit && (
            <button
              type="button"
              className="ch-lightbox-btn"
              aria-label={t("chat.media.edit")}
              title={t("chat.capture.editPicture", { name })}
              disabled={!loaded || failed}
              onClick={() => loaded && onEdit(loaded)}
            >
              <Crop size={18} aria-hidden="true" />
            </button>
          )}
          {driveHref && (
            <a
              className="ch-lightbox-btn ch-lightbox-drive"
              href={driveHref}
              target="_blank"
              rel="noopener noreferrer"
              aria-label={t("chat.media.openInDrive")}
              title={t("chat.media.openInDrive")}
              onClick={onClose}
            >
              <ExternalLink size={18} aria-hidden="true" />
            </a>
          )}
          <button
            ref={closeRef}
            type="button"
            className="ch-lightbox-btn ch-lightbox-close"
            aria-label={t("chat.media.closeViewer")}
            title={t("chat.media.closeViewer")}
            onClick={onClose}
          >
            <X size={20} aria-hidden="true" />
          </button>
        </div>
      </header>
      <div
        ref={stageRef}
        className={`ch-lightbox-stage ${scale > 1 ? "zoomed" : ""} ${dragging ? "dragging" : ""}`}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={(event) => endPointer(event, false)}
        onPointerCancel={(event) => endPointer(event, true)}
      >
        {!loaded && !failed && <LoadingBar placement="overlay" label={t("chat.loading")} />}
        {failed ? (
          <div className="ch-lightbox-error" role="alert">
            <p>{t("chat.media.imageError")}</p>
            {driveHref && (
              <a
                className="ch-lightbox-btn ch-lightbox-drive"
                href={driveHref}
                target="_blank"
                rel="noopener noreferrer"
                onClick={onClose}
              >
                <ExternalLink size={18} aria-hidden="true" />
                <span>{t("chat.media.openInDrive")}</span>
              </a>
            )}
          </div>
        ) : (
          // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Double-click is a pointer shortcut for the separate keyboard-accessible zoom controls.
          <img
            key={picture}
            className="ch-lightbox-image"
            src={src}
            onLoad={(event) => setLoaded(event.currentTarget)}
            alt={name}
            draggable={false}
            data-scale={scale}
            data-pan-x={Math.round(offset.x)}
            data-pan-y={Math.round(offset.y)}
            style={{ transform: `translate3d(${offset.x}px, ${offset.y}px, 0) scale(${scale})` }}
            onDoubleClick={() => {
              if (scale !== 1 || offset.x !== 0 || offset.y !== 0) resetView();
              else zoomTo(2);
            }}
            onError={() => setFailed(true)}
          />
        )}
      </div>
      {gallery && (
        <>
          <button
            type="button"
            className="ch-lightbox-btn ch-lightbox-prev"
            aria-label={t("chat.media.previousImage")}
            title={t("chat.media.previousImage")}
            disabled={gallery.index === 0}
            onClick={() => gallery.go(gallery.index - 1)}
          >
            <ChevronLeft size={24} aria-hidden="true" />
          </button>
          <button
            type="button"
            className="ch-lightbox-btn ch-lightbox-next"
            aria-label={t("chat.media.nextImage")}
            title={t("chat.media.nextImage")}
            disabled={gallery.index === gallery.count - 1}
            onClick={() => gallery.go(gallery.index + 1)}
          >
            <ChevronRight size={24} aria-hidden="true" />
          </button>
        </>
      )}
    </div>,
    document.body,
  );
}

export function InlineVideoCard({
  card,
  driveHref,
}: {
  card: Pick<FileCard, "id" | "name" | "preview" | "size">;
  driveHref: string;
}) {
  const t = useT();
  const [playing, setPlaying] = useState(false);
  const [metadataReady, setMetadataReady] = useState(false);
  // Whether the file could not be played; the text is chosen when it is drawn, so that nothing here depends on `t`.
  const [playbackError, setPlaybackError] = useState(false);
  const [rangeUnsupported, setRangeUnsupported] = useState(false);
  const videoRef = useRef<HTMLVideoElement>(null);
  const contentUrl = routes.fileContent(card.id);
  const name = card.name ?? "";

  useEffect(() => {
    if (!playing) return;
    let live = true;
    const controller = new AbortController();
    // Probe whether the video source supports HTTP byte ranges only after the user clicks Play.
    void fetch(contentUrl, { headers: { Range: "bytes=0-0" }, signal: controller.signal })
      .then((response) => {
        const acceptRanges = (response.headers.get("accept-ranges") ?? "").toLowerCase();
        const supportsRange = response.status === 206 || acceptRanges.includes("bytes");
        controller.abort();
        if (!live) return;
        if (!response.ok && response.status !== 206) {
          setPlaybackError(true);
        } else if (!supportsRange) {
          setRangeUnsupported(true);
        }
      })
      .catch(() => {
        // Aborted after headers or network error; media errors are handled by <video onError>.
      });
    const element = videoRef.current;
    return () => {
      live = false;
      controller.abort();
      releaseMediaElement(element ?? videoRef.current);
    };
    // Only what the player plays is named here. `useT` answers a new function each time the bubble is drawn, and with it
    // among these every new drawing, a message arriving is enough, ended the effect and emptied the player mid-play.
  }, [playing, contentUrl]);

  function startPlayback() {
    setMetadataReady(false);
    setPlaybackError(false);
    setRangeUnsupported(false);
    setPlaying(true);
  }

  function closePlayback() {
    releaseMediaElement(videoRef.current);
    setPlaying(false);
    setPlaybackError(false);
    setRangeUnsupported(false);
  }

  return (
    <div
      className="ch-video-card"
      data-video-state={playing ? (playbackError ? "error" : "playing") : "poster"}
      data-range-supported={rangeUnsupported ? "false" : "true"}
    >
      {!playing ? (
        <button
          type="button"
          className="ch-video-poster"
          aria-label={t("chat.media.playVideo", { name })}
          onClick={startPlayback}
        >
          {card.preview && (
            <img className="ch-video-thumb" src={card.preview} alt="" loading="lazy" draggable={false} />
          )}
          <span className="ch-video-play">
            <Play size={24} filled aria-hidden="true" />
          </span>
          {card.size !== undefined && <span className="ch-video-size">{formatBytes(card.size)}</span>}
        </button>
      ) : (
        <div className="ch-video-stage">
          <button
            type="button"
            className="ch-video-close"
            aria-label={t("chat.media.closeVideo")}
            title={t("chat.media.closeVideo")}
            onClick={closePlayback}
          >
            <X size={18} aria-hidden="true" />
          </button>
          {playbackError ? (
            <div className="ch-video-error" role="alert">
              <p>{t("chat.media.videoError")}</p>
              <div className="ch-video-error-actions">
                <a className="text-button" href={driveHref} target="_blank" rel="noopener noreferrer">
                  {t("chat.media.openInDrive")}
                </a>
                <a className="text-button" href={contentUrl} download={name}>
                  {t("chat.media.download")}
                </a>
              </div>
            </div>
          ) : (
            <>
              {!metadataReady && <LoadingBar placement="overlay" label={t("chat.loading")} />}
              {/* oxlint-disable-next-line jsx-a11y/media-has-caption -- The player previews a user-provided video without an associated caption track. */}
              <video
                ref={videoRef}
                className="ch-video-player"
                src={contentUrl}
                poster={card.preview}
                controls
                preload="metadata"
                playsInline
                autoPlay
                onLoadedMetadata={(event) => {
                  setMetadataReady(true);
                  const element = event.currentTarget;
                  if (
                    element.seekable.length === 0 ||
                    (Number.isFinite(element.duration) &&
                      element.duration > 0 &&
                      element.seekable.end(element.seekable.length - 1) <= 0)
                  ) {
                    setRangeUnsupported(true);
                  }
                }}
                onError={() => {
                  releaseMediaElement(videoRef.current);
                  setPlaybackError(true);
                }}
              />
              {rangeUnsupported && (
                <p className="ch-video-notice">
                  <output>
                    {t("chat.media.videoNoRange")}{" "}
                    <a href={driveHref} target="_blank" rel="noopener noreferrer">
                      {t("chat.media.openInDrive")}
                    </a>
                  </output>
                </p>
              )}
            </>
          )}
        </div>
      )}
    </div>
  );
}

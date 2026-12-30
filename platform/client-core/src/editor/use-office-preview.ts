import type { KnowledgePassage } from "@open-workspace/core/knowledge";
import { useLayoutEffect, useEffect, useRef, useState } from "react";
import { kindById } from "../apps";
import { formFactor as currentFormFactor } from "../formFactor";
import { getLocale, loadLocale } from "../i18n";
import type { Kind, WorkspaceFile } from "../model";
import { serverStatus } from "../server";
import { errorText } from "../shell";
import { scheduleLoad } from "../ui/lifecycle";
import { officeImportName } from "../uploads";
import { convertFile } from "./convert-file";
import type { EditorSession, MountEditor } from "./session";

type PreviewSession = Omit<EditorSession, "watch">;
type PreviewState = "loading" | "ready" | "error";

/** Mount original Office bytes or an existing document snapshot read-only, without creating a file in Drive. */
export function useOfficePreview(
  file: WorkspaceFile,
  source: Blob | { snapshot: unknown; localMount?: MountEditor<PreviewSession> },
  editorKind: Kind,
  unavailable: string,
  onSnapshot?: (snapshot: unknown) => void,
  passage?: KnowledgePassage,
  review = false,
) {
  const hostRef = useRef<HTMLDivElement>(null);
  const activeViewer = useRef<PreviewSession | undefined>(undefined);
  const [passageStatus, setPassageStatus] = useState<"focused" | "unavailable">();
  const onSnapshotRef = useRef(onSnapshot);
  useLayoutEffect(() => {
    onSnapshotRef.current = onSnapshot;
  });

  const [state, setState] = useState<PreviewState>("loading");
  const [offline, setOffline] = useState(false);
  const [errorDetail, setErrorDetail] = useState("");
  const [page, setPage] = useState(0);
  const [pageCount, setPageCount] = useState(0);
  const fit = useRef<(() => void) | undefined>(undefined);
  function showPage(index: number) {
    const pages = activeViewer.current?.previewPages;
    if (!pages || index < 0 || index >= pages.count || index === page) return;
    pages.show(index);
    setPage(index);
    fit.current?.();
  }

  const [attempt, setAttempt] = useState(0);

  useEffect(
    () =>
      scheduleLoad(() => {
        let alive = true;
        let session: PreviewSession | undefined;
        const host = hostRef.current;
        let observer: ResizeObserver | undefined;
        let frame = 0;
        let generation = 0;

        setPage(0);
        setPageCount(0);

        setState("loading");
        setOffline(false);
        setErrorDetail("");

        void (async () => {
          try {
            // An isolated desktop viewer already has both the document and its editor.
            const local = source instanceof Blob ? undefined : source.localMount;
            const status = local ? undefined : await serverStatus(true);
            if (!alive) return;
            if (!local && !status?.ok) {
              setOffline(true);
              setState("error");
              return;
            }

            const mod = local ? undefined : await kindById(editorKind)?.editor?.();
            if (!alive) return;
            const mount = local ?? mod?.mount;
            if (!mount) throw new Error(unavailable);
            await loadLocale();
            if (!alive) return;

            const previewFile: WorkspaceFile = { ...file, kind: editorKind, id: `preview:${file.id}` };
            const locale = getLocale();
            const form = currentFormFactor();

            let snapshot: unknown;
            if (source instanceof Blob) {
              if (!mod) throw new Error(unavailable);
              snapshot = await convertFile(mod, previewFile, new File([source], officeImportName(file)));
              if (!alive) return;
              if (!snapshot) throw new Error(unavailable);
            } else {
              snapshot = source.snapshot;
            }

            onSnapshotRef.current?.(snapshot);

            if (!host) return;
            const mountNode = document.createElement("div");
            mountNode.className = "univer-mount";
            host.replaceChildren(mountNode);

            const viewer = await mount(mountNode, previewFile, snapshot, {
              locale,
              formFactor: form,
              readOnly: true,
              review,
            });
            if (!alive) {
              try {
                viewer.dispose();
              } finally {
                mountNode.remove();
              }
              return;
            }

            session = viewer;
            activeViewer.current = viewer;
            await viewer.readOnly?.(true);
            if (!alive) return;
            const fitPreview = viewer.fitPreview;
            if (!review || !fitPreview) {
              setState("ready");
              return;
            }
            setPageCount(viewer.previewPages?.count ?? 0);
            // A phone tab may be hidden for an arbitrary time. Start only once it has a real viewport.
            const schedule = () => {
              const current = ++generation;
              cancelAnimationFrame(frame);
              if (!host.clientWidth || !host.clientHeight) return;
              let attempts = 0;
              const resize = async () => {
                try {
                  const fitted = await fitPreview();
                  if (!alive || current !== generation) return;
                  if (!fitted && ++attempts < 120) {
                    frame = requestAnimationFrame(resize);
                    return;
                  }
                  if (!fitted) throw new Error(unavailable);
                  // Give the renderer a paint at its target size before revealing the first frame.
                  frame = requestAnimationFrame(() => {
                    frame = requestAnimationFrame(() => setState("ready"));
                  });
                } catch (error) {
                  if (!alive || current !== generation) return;
                  observer?.disconnect();
                  setErrorDetail(errorText(error));
                  setState("error");
                }
              };
              // ResizeObserver runs before paint. Apply a new viewport immediately on rotation or expansion.
              void resize();
            };
            fit.current = schedule;
            observer = new ResizeObserver(schedule);
            observer.observe(host);
          } catch (error) {
            if (!alive) return;
            setErrorDetail(errorText(error));
            setState("error");
          }
        })();

        return () => {
          alive = false;
          observer?.disconnect();
          cancelAnimationFrame(frame);
          fit.current = undefined;
          activeViewer.current = undefined;
          const active = session;
          session = undefined;
          try {
            active?.dispose();
          } catch {
            // Ignore cleanup errors on unmount.
          }
          host?.replaceChildren();
        };
        // Only a change to the original file, conversion, or reader locale needs a new viewer.
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [
      file.id,
      file.name,
      file.savedAt,
      file.importName,
      file.mediaType,
      source,
      editorKind,
      attempt,
      unavailable,
      review,
    ],
  );

  // Resolving a new citation must not import the original again or recreate the viewer.
  const [passageSource, setPassageSource] = useState({ state, id: file.id, passage });
  if (passageSource.state !== state || passageSource.id !== file.id || passageSource.passage !== passage) {
    setPassageSource({ state, id: file.id, passage });
    setPassageStatus(undefined);
  }
  useEffect(() => {
    const viewer = activeViewer.current;
    if (state !== "ready" || !viewer || !passage || passage.resource.id !== file.id || passage.anchor.kind === "file")
      return;
    let live = true;
    const frame = requestAnimationFrame(async () => {
      try {
        const focused = await viewer.focusPassage?.(passage);
        if (live) setPassageStatus(focused ? "focused" : "unavailable");
      } catch {
        if (live) setPassageStatus("unavailable");
      }
    });
    return () => {
      live = false;
      cancelAnimationFrame(frame);
    };
  }, [state, file.id, passage]);

  return {
    hostRef,
    state,
    offline,
    errorDetail,
    passageStatus,
    page,
    pageCount,
    showPage,
    fitContent: () => fit.current?.(),
    retry: () => setAttempt((value) => value + 1),
  };
}

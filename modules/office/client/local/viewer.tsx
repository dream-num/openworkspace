import { useOfficePreview } from "@open-workspace/client-core/editor/office-preview";
import { applyLocale, locales, translate, useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ChevronLeft, ChevronRight } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import {
  transformSnapshotToDocumentData,
  transformSnapshotToSlideData,
  transformSnapshotToWorkbookData,
} from "@univerjs-pro/collaboration";
import { createRoot } from "react-dom/client";
import { readFrame } from "./frame";
import "../editor.css";
import "../review.css";
import "./viewer.css";

async function documentOf(buffer: ArrayBuffer) {
  const { kind, snapshot, blocks } = readFrame(buffer);
  const file: WorkspaceFile = { id: snapshot.unitID, kind, name: "", parentId: null, createdAt: 0, modifiedAt: 0 };
  const localMount =
    kind === "sheet"
      ? await import("../sheet").then((m) => m.mount)
      : kind === "doc"
        ? await import("../doc").then((m) => m.mount)
        : await import("../slide").then((m) => m.mount);
  const data =
    kind === "sheet"
      ? await transformSnapshotToWorkbookData(snapshot, blocks)
      : kind === "doc"
        ? transformSnapshotToDocumentData(snapshot)
        : transformSnapshotToSlideData(snapshot);
  return { file, source: { snapshot: data, localMount } };
}

function Viewer({ file, source }: Awaited<ReturnType<typeof documentOf>>) {
  const t = useT();
  const { hostRef, state, page, pageCount, showPage } = useOfficePreview(
    file,
    source,
    file.kind,
    t("workspace.pageLoadFailed"),
    undefined,
    undefined,
    true,
  );
  return (
    <main data-state={state}>
      {state === "loading" && <LoadingBar />}
      {state === "error" && <p role="alert">{t("workspace.pageLoadFailed")}</p>}
      <div className="local-stage" ref={hostRef} data-office-review={file.kind} />
      {pageCount > 1 && (
        <footer>
          <IconButton
            icon={ChevronLeft}
            label={t("workspace.back")}
            disabled={!page}
            onClick={() => showPage(page - 1)}
          />
          <span>
            {displayNumber(page + 1)} / {displayNumber(pageCount)}
          </span>
          <IconButton
            icon={ChevronRight}
            label={t("workspace.next")}
            disabled={page + 1 === pageCount}
            onClick={() => showPage(page + 1)}
          />
        </footer>
      )}
    </main>
  );
}

export async function openLocalPreview(host: HTMLElement) {
  const root = createRoot(host);
  const language = new URLSearchParams(location.search).get("language");
  const id = location.pathname.split("/")[1];
  try {
    if (!/^[a-f0-9]{32}$/.test(id) || location.hostname !== "127.0.0.1") throw new Error("Only on the desktop");
    const [response] = await Promise.all([
      fetch("/client/local/" + id, { cache: "no-store", credentials: "omit", redirect: "error" }),
      applyLocale(locales.find((locale) => locale === language) ?? "en-US"),
    ]);
    if (!response.ok) throw new Error("No local file");
    root.render(<Viewer {...await documentOf(await response.arrayBuffer())} />);
  } catch {
    root.render(
      <main data-state="error" role="alert">
        {translate("workspace.pageLoadFailed")}
      </main>,
    );
  }
}

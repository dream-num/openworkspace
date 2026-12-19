import { lazy, Suspense, useEffect, useState } from "react";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { download } from "@open-workspace/client-core/shell";
import { readUpload } from "@open-workspace/client-core/storage";
import { UserText } from "@open-workspace/client-core/text";
import { editorsFor, isOfficePreviewable, viewerFor } from "@open-workspace/client-core/uploads";

const OfficePreview = lazy(() => import("./OfficePreview"));
const ignoreSnapshot = () => {};

interface Sheet {
  sheet: string;
  sheets: { name: string }[];
  values: unknown[][];
}

interface SmartTable {
  table: string;
  tables: { name: string }[];
  fields: { name: string }[];
  records: { values: Record<string, unknown> }[];
}

interface Presentation {
  slides: { id: string; number: number; elements: { text?: string }[] }[];
}

function SheetGrid({ sheet, select }: { sheet: Sheet; select: (name: string) => void }) {
  let rows = 6, columns = 3;
  sheet.values.forEach((row, i) => row.forEach((value, j) => {
    if (value == null || value === "") return;
    rows = Math.max(rows, i + 1);
    columns = Math.max(columns, j + 1);
  }));
  const letters = Array.from({ length: columns }, (_, i) => String.fromCharCode(65 + i));
  return <>
    <div className="dr-review-grid" tabIndex={0}>
      <table aria-label={sheet.sheet}>
        <thead><tr><th/>{letters.map(letter => <th scope="col" key={letter}>{letter}</th>)}</tr></thead>
        <tbody>{Array.from({ length: rows }, (_, i) => (
          <tr key={i}>
            <th scope="row">{i + 1}</th>
            {letters.map((letter, j) => {
              const value = sheet.values[i]?.[j];
              const text = String(value ?? "");
              return <td key={letter} title={text} data-number={typeof value === "number" || undefined}><UserText>{text}</UserText></td>;
            })}
          </tr>
        ))}</tbody>
      </table>
    </div>
    <div className="dr-review-tabs">
      {sheet.sheets.map(({ name }) => <button key={name} type="button" aria-pressed={sheet.sheet === name}
        onClick={() => select(name)}><UserText>{name}</UserText></button>)}
    </div>
  </>;
}

/** Read current content with the viewer's own access. Never launch an editable session from a review. */
export function ReviewPreview({ file }: { file: WorkspaceFile }) {
  const t = useT();
  const [sheet, setSheet] = useState<string>();
  const [content, setContent] = useState<string | Sheet | Presentation | Blob | null>();
  const [url, setUrl] = useState<string>();
  const viewer = viewerFor(file);
  const editor = isOfficePreviewable(file) && editorsFor(file)[0];
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    const { id } = file;
    let objectUrl: string | undefined;
    async function read() {
      if (file.protected || file.source) return null;
      switch (file.kind) {
        case "sheet":
          return callCapability<Sheet>("office.sheet.read", { id, sheet, range: "A1:H30" }, { signal });
        case "base": {
          const table = await callCapability<SmartTable>("office.base.read", { id, table: sheet, limit: 30 }, { signal });
          const fields = table.fields.slice(0, 8).map(field => field.name);
          return {
            sheet: table.table, sheets: table.tables,
            values: [fields, ...table.records.map(row => fields.map(name => row.values[name]))],
          };
        }
        case "board": {
          const board = await callCapability<{ elements: { text?: string }[] }>("office.board.read", { id }, { signal });
          return board.elements.map(item => item.text).filter(Boolean).join("\n");
        }
        case "doc":
        case "smartdoc":
          return callCapability<string>("office.doc.read", { id }, { signal });
        case "slide":
          return callCapability<Presentation>("office.slide.read", { id }, { signal });
        case "upload": {
          if (viewer === "none" && !editor) return null;
          const blob = await readUpload(id);
          if (!blob || signal.aborted) return null;
          if (viewer === "text" || viewer === "markdown") return blob.slice(0, 128 * 1024).text();
          if (!editor) {
            objectUrl = URL.createObjectURL(viewer === "pdf" ? blob.slice(0, blob.size, "application/pdf") : blob);
            setUrl(objectUrl);
          }
          return blob;
        }
        default: return null;
      }
    }
    setContent(undefined);
    void read().catch(() => null).then(result => { if (!signal.aborted) setContent(result); });
    return () => {
      controller.abort();
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [file.id, file.savedAt, file.kind, file.protected, file.source, sheet, editor, viewer]);

  const loading = <span role="status">{t("drive.review.loading")}</span>;
  if (content === undefined) return loading;
  if (content === null || content === "") return <span>{t("drive.noPreviewAvailable")}</span>;
  if (typeof content === "string") return <pre><UserText>{content.slice(0, 128 * 1024)}</UserText></pre>;
  if ("values" in content) return <SheetGrid sheet={content} select={setSheet}/>;
  if ("slides" in content) return <div className="dr-review-slides">
    {content.slides.map(slide => <section key={slide.id}>
      <small>{slide.number}</small>
      <pre><UserText>{slide.elements.map(element => element.text).filter(Boolean).join("\n") || t("drive.noPreviewAvailable")}</UserText></pre>
    </section>)}
  </div>;
  if (editor) return <Suspense fallback={loading}>
    <OfficePreview file={file} blob={content} editorKind={editor} onSnapshot={ignoreSnapshot}
      onDownload={() => download(content, file.name)}/>
  </Suspense>;
  if (viewer === "image") return <img src={url} alt={file.name} onError={() => setContent(null)}/>;
  if (viewer === "audio") return <audio src={url} controls/>;
  if (viewer === "video") return <video src={url} controls/>;
  return <iframe src={url} title={file.name}/>;
}

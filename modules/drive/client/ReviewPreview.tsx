import { lazy, Suspense, useEffect, useState } from "react";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { can, type WorkspaceFile } from "@open-workspace/client-core/model";
import { download } from "@open-workspace/client-core/shell";
import { readUpload } from "@open-workspace/client-core/storage";
import { ChevronLeft, ChevronRight } from "@open-workspace/client-core/ui/icons";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { UserText } from "@open-workspace/client-core/text";
import { editorsFor, isOfficePreviewable, viewerFor } from "@open-workspace/client-core/uploads";

const OfficePreview = lazy(() => import("./OfficePreview"));
const ignoreSnapshot = () => {};

interface Sheet {
  sheet: string;
  sheets: { name: string; rows: number; columns: number }[];
  headers?: string[];
  values: unknown[][];
}

interface SmartTable {
  table: string;
  total: number;
  tables: { name: string }[];
  fields: { name: string }[];
  records: { values: Record<string, unknown> }[];
}

interface Presentation {
  slides: { id: string; number: number; elements: { text?: string }[] }[];
}

const rowPage = 60;
const columnPage = 24;

function letter(index: number): string {
  return (index < 26 ? "" : letter(Math.floor(index / 26) - 1)) + String.fromCharCode(65 + index % 26);
}

function SheetGrid({ sheet, select, row, column, move }: {
  sheet: Sheet; select: (name: string) => void; row: number; column: number; move: (row: number, column: number) => void;
}) {
  const t = useT();
  const size = sheet.sheets.find(item => item.name === sheet.sheet);
  const totalRows = size?.rows ?? sheet.values.length;
  const totalColumns = size?.columns ?? sheet.headers?.length ?? 0;
  const rows = Math.max(row ? 0 : 6, Math.min(rowPage, totalRows - row));
  const columns = Math.max(column ? 0 : 3, Math.min(columnPage, totalColumns - column));
  const letters = Array.from({ length: columns }, (_, i) => letter(column + i));
  return <>
    {(totalRows > rowPage || totalColumns > columnPage) && <div className="dr-grid-paging">
      {totalRows > rowPage && <div>
        <IconButton icon={ChevronLeft} label={t("drive.review.previousRows")} disabled={!row} onClick={() => move(row - rowPage, column)}/>
        <span>{t("drive.review.rows", { start: row + 1, end: Math.min(row + rowPage, totalRows), total: totalRows })}</span>
        <IconButton icon={ChevronRight} label={t("drive.review.nextRows")} disabled={row + rowPage >= totalRows} onClick={() => move(row + rowPage, column)}/>
      </div>}
      {totalColumns > columnPage && <div>
        <IconButton icon={ChevronLeft} label={t("drive.review.previousColumns")} disabled={!column} onClick={() => move(row, column - columnPage)}/>
        <span>{letters[0]}–{letters.at(-1)} / {letter(totalColumns - 1)}</span>
        <IconButton icon={ChevronRight} label={t("drive.review.nextColumns")} disabled={column + columnPage >= totalColumns} onClick={() => move(row, column + columnPage)}/>
      </div>}
    </div>}
    <div className="dr-review-grid" tabIndex={0}>
      <table aria-label={sheet.sheet}>
        <thead><tr><th/>{letters.map((name, i) => <th scope="col" key={name}>{sheet.headers?.[column + i] ?? name}</th>)}</tr></thead>
        <tbody>{Array.from({ length: rows }, (_, i) => (
          <tr key={i}>
            <th scope="row">{row + i + 1}</th>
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
export function ReviewPreview({ file, zoom }: { file: WorkspaceFile; zoom: number }) {
  const t = useT();
  const [{ row, column }, setPage] = useState({ row: 0, column: 0 });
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
          return callCapability<Sheet>("office.sheet.read", { id, sheet, range: letter(column) + (row + 1) + ":" + letter(column + columnPage - 1) + (row + rowPage) }, { signal });
        case "base": {
          const table = await callCapability<SmartTable>("office.base.read", { id, table: sheet, offset: row, limit: rowPage }, { signal });
          const headers = table.fields.map(field => field.name);
          const fields = headers.slice(column, column + columnPage);
          return {
            sheet: table.table, headers,
            sheets: table.tables.map(item => ({ name: item.name, rows: table.total, columns: headers.length })),
            values: table.records.map(record => fields.map(name => record.values[name])),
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
          if (viewer === "text" || viewer === "markdown") return blob.text();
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
  }, [file.id, file.savedAt, file.kind, file.protected, file.source, sheet, row, column, editor, viewer]);

  const loading = <span role="status">{t("drive.review.loading")}</span>;
  if (content === undefined) return loading;
  if (content === null || content === "") return <span>{t("drive.noPreviewAvailable")}</span>;
  if (typeof content === "string") return <pre><UserText>{content}</UserText></pre>;
  if ("values" in content) return <SheetGrid sheet={content} row={row} column={column}
    move={(row, column) => setPage({ row, column })}
    select={name => { setSheet(name); setPage({ row: 0, column: 0 }); }}/>;
  if ("slides" in content) return <div className="dr-review-slides">
    {content.slides.map(slide => <section key={slide.id}>
      <small>{slide.number}</small>
      <pre><UserText>{slide.elements.map(element => element.text).filter(Boolean).join("\n") || t("drive.noPreviewAvailable")}</UserText></pre>
    </section>)}
  </div>;
  if (editor) return <Suspense fallback={loading}>
    <OfficePreview file={file} blob={content} editorKind={editor} onSnapshot={ignoreSnapshot}
      onDownload={can(file, "canDownload") ? () => download(content, file.name) : undefined}/>
  </Suspense>;
  if (viewer === "image") return <img src={url} alt={file.name} style={{ width: zoom + "%", height: zoom + "%", flex: "none", margin: "auto" }} onError={() => setContent(null)}/>;
  if (viewer === "audio") return <audio src={url} controls/>;
  if (viewer === "video") return <video src={url} controls/>;
  return <iframe src={url} title={file.name}/>;
}

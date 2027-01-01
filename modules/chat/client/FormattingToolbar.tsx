import { namedLinks, textColors } from "@open-workspace/chat-contracts/text";
import type { InlineMark } from "@open-workspace/chat-contracts/text";
import { useT } from "@open-workspace/client-core/i18n";
import { Popover } from "@open-workspace/client-core/shell";
import {
  Baseline,
  Bold,
  Code,
  FileCode,
  FormatQuote,
  Italic,
  Link,
  List,
  ListOrdered,
  Strikethrough,
  Table,
  Underline,
} from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { shortcutText } from "@open-workspace/client-core/ui/menu";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { useState } from "react";
import { Dialog } from "./Dialogs";
import type { LineFormat } from "./rich-lines";
import { formatting } from "./shortcuts";

export function Formatting({
  id,
  markdown,
  style,
  line,
  wrap,
  format,
  link,
  table,
  inTable,
}: {
  id: string;
  markdown: boolean;
  style: string;
  line?: LineFormat;
  wrap(mark: InlineMark): void;
  format(type: LineFormat): void;
  link(): void;
  table(): void;
  inTable: boolean;
}) {
  const t = useT();
  const literal = line === "pre";
  function tool(
    label: string,
    Icon: typeof Bold,
    apply: () => void,
    pressed?: boolean,
    key?: string,
    disabled = literal,
  ) {
    return (
      <button
        type="button"
        aria-label={label}
        aria-keyshortcuts={key ? `Control+${key} Meta+${key}` : undefined}
        title={key ? `${label} (${shortcutText("Mod+" + key)})` : label}
        disabled={disabled}
        aria-pressed={pressed}
        onClick={apply}
      >
        <Icon size={20} />
      </button>
    );
  }
  return (
    <div
      tabIndex={-1}
      id={id}
      className="ch-format"
      onMouseDown={(event) => event.preventDefault()}
      role="toolbar"
      aria-label={t("chat.formatting")}
    >
      {tool(t("chat.bold"), Bold, () => wrap("*"), style.includes("*"), formatting.bold.key)}
      {tool(t("chat.italic"), Italic, () => wrap("_"), style.includes("_"), formatting.italic.key)}
      {!markdown &&
        tool(t("chat.underline"), Underline, () => wrap("U"), style.includes("U"), formatting.underline.key)}
      {!markdown && (
        <Popover className="ch-ink" label={t("chat.textColor")} icon={<Baseline size={20} />}>
          {Object.entries(textColors).map(([mark, color]) => (
            <button
              type="button"
              key={mark}
              disabled={literal}
              aria-label={t(`chat.color.${color}`)}
              title={t(`chat.color.${color}`)}
              aria-pressed={style.includes(mark)}
              onClick={() => wrap(mark as InlineMark)}
            >
              <span data-chat-color={color} />
            </button>
          ))}
        </Popover>
      )}
      {tool(t("chat.strikethrough"), Strikethrough, () => wrap("~"), style.includes("~"), formatting.strikethrough.key)}
      <hr />
      {tool(t("chat.bulletedList"), List, () => format("bullet"), line === "bullet", formatting.bulletedList.key)}
      {tool(
        t("chat.numberedList"),
        ListOrdered,
        () => format("number"),
        line === "number",
        formatting.numberedList.key,
      )}
      <hr />
      {tool(t("chat.blockQuote"), FormatQuote, () => format("quote"), line === "quote", formatting.blockQuote.key)}
      {tool(t("chat.insertLink"), Link, link, undefined, formatting.insertLink.key)}
      {tool(t(inTable ? "chat.resizeTable" : "chat.insertTable"), Table, table)}
      <hr />
      {tool(t("chat.code"), Code, () => wrap("`"), style.includes("`"), formatting.code.key)}
      {tool(t("chat.codeBlock"), FileCode, () => format("pre"), literal, undefined, false)}
    </div>
  );
}

export function TableSize({
  initial,
  onClose,
  onInsert,
}: {
  initial?: [number, number];
  onClose(): void;
  onInsert(rows: number, columns: number): boolean;
}) {
  const t = useT();
  const [rows, setRows] = useState(String(initial?.[0] ?? 3));
  const [columns, setColumns] = useState(String(initial?.[1] ?? 3));
  const [invalid, setInvalid] = useState(false);
  return (
    <Dialog title={t(initial ? "chat.resizeTable" : "chat.insertTable")} onClose={onClose}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          setInvalid(!onInsert(Number(rows), Number(columns)));
        }}
      >
        <div className="ch-table-size">
          <label className="ch-label">
            {t("chat.tableRows")}
            <TextField
              type="number"
              min={1}
              required
              inputRef={focusOnMount}
              value={rows}
              onChange={(event) => setRows(event.target.value)}
            />
          </label>
          <span aria-hidden="true">×</span>
          <label className="ch-label">
            {t("chat.tableColumns")}
            <TextField
              type="number"
              min={1}
              required
              value={columns}
              onChange={(event) => setColumns(event.target.value)}
            />
          </label>
        </div>
        {invalid && <p role="alert">{t("chat.tableSizeError")}</p>}
        <div className="dialog-actions">
          <button type="button" className="text-button" onClick={onClose}>
            {t("chat.cancel")}
          </button>
          <button className="text-button">{t(initial ? "chat.resizeTable" : "chat.insert")}</button>
        </div>
      </form>
    </Dialog>
  );
}

export function InsertLink({
  initial,
  onClose,
  onInsert,
}: {
  initial: string;
  onClose(): void;
  onInsert(url: string): void;
}) {
  const t = useT();
  const found = namedLinks(initial).next().value;
  const match = found?.[0] === initial ? found : undefined;
  const address = /^https?:\/\/\S+$/i.test(initial) ? initial : "";
  const [label, setLabel] = useState(match?.[1] ?? (address ? "" : initial));
  const [value, setValue] = useState(match?.[2] ?? address);
  const url = value.trim();
  const valid = /^https?:\/\/[^\s<>"`]+$/i.test(url) && URL.canParse(url) && !/[[\]\n]/.test(label);
  return (
    <Dialog title={t("chat.insertLink")} onClose={onClose}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (valid)
            onInsert(label.trim() ? `[${label.trim()}](${url.replaceAll("(", "%28").replaceAll(")", "%29")})` : url);
        }}
      >
        <label className="ch-label">
          {t("chat.linkText")}
          <TextField value={label} onChange={(event) => setLabel(event.target.value)} />
        </label>
        <label className="ch-label">
          {t("chat.webAddress")}
          <TextField
            inputRef={focusOnMount}
            type="url"
            value={value}
            onChange={(event) => setValue(event.target.value)}
          />
        </label>
        <div className="dialog-actions">
          <button type="button" className="text-button" onClick={onClose}>
            {t("chat.cancel")}
          </button>
          <button className="text-button" disabled={!valid}>
            {t("chat.insert")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

import { useId, useLayoutEffect, useRef, useState } from "react";
import { useT } from "../i18n";
import { Modal } from "../shell";
import { Bold, Heading2, Italic, List, ListOrdered, Maximize, Minimize, RemoveFormatting, Underline } from "./icons";
import "./formatted-text.css";

// The storage format is readable in plain-text clients. Build only known elements,
// never interpret pasted HTML, URLs, scripts or attributes from stored answers.
const marks: Record<string, string> = { "**": "strong", _: "em", "++": "u" };

function populate(root: HTMLElement, text: string) {
  root.replaceChildren();
  if (!text) return;
  let list: HTMLElement | undefined;
  for (const line of text.split("\n")) {
    const prefix = /^(## |- |\d+\. )/.exec(line)?.[0];
    const kind = prefix && prefix !== "## " ? (prefix === "- " ? "ul" : "ol") : undefined;
    if (!kind) list = undefined;
    else if (list?.localName !== kind) list = root.appendChild(document.createElement(kind));
    const block = document.createElement(list ? "li" : prefix ? "h2" : "div");
    (list ?? root).append(block);
    const body = line.slice(prefix?.length ?? 0);
    if (!body) block.append(document.createElement("br"));
    const open: HTMLElement[] = [block];
    let start = 0;
    for (const match of body.matchAll(/\\[\\*_+]|\*\*|\+\+|_/g)) {
      const token = match[0];
      const index = match.index;
      const parent = open[open.length - 1];
      parent.append(body.slice(start, index));
      if (token.startsWith("\\")) parent.append(token.slice(1));
      else if (parent.localName === marks[token]) open.pop();
      else if (
        open.length <= 3 &&
        body.indexOf(token, index + token.length) >= 0 &&
        (token !== "_" || index === 0 || /[\s*+]/.test(body[index - 1]))
      ) {
        open.push(parent.appendChild(document.createElement(marks[token])));
      } else parent.append(token);
      start = index + token.length;
    }
    open[open.length - 1].append(body.slice(start));
  }
}

function serialize(root: HTMLElement) {
  if (!root.querySelector("strong,b,em,i,u,h2,ol,ul")) return root.innerText;
  function inline(node: Node): string {
    if (node.nodeType === Node.TEXT_NODE) return (node.textContent ?? "").replace(/[\\*_+]/g, "\\$&");
    const tag = node.nodeName;
    if (tag === "BR") return node.parentElement?.childNodes.length === 1 ? "" : "\n";
    const mark = tag === "B" || tag === "STRONG" ? "**" : tag === "I" || tag === "EM" ? "_" : tag === "U" ? "++" : "";
    const body = Array.from(node.childNodes, inline).join("");
    return body && mark ? mark + body + mark : body;
  }
  // Browsers can wrap a new list in a paragraph, especially after pressing Enter.
  // Walk block boundaries before flattening inline runs or adjacent list items merge.
  const lines: string[] = [];
  function blocks(parent: Node, prefix = "") {
    let line = "";
    let emitted = false;
    for (const child of parent.childNodes) {
      const tag = child.nodeName;
      const isList = tag === "UL" || tag === "OL";
      if (!isList && !/^(DIV|P|H2)$/.test(tag)) {
        line += inline(child);
        continue;
      }
      if (line) lines.push(prefix + line);
      line = "";
      emitted = true;
      if (isList) {
        Array.from(child.childNodes).forEach((item, i) => blocks(item, tag === "OL" ? i + 1 + ". " : "- "));
      } else blocks(child, tag === "H2" ? "## " : prefix);
    }
    if (line || !emitted) lines.push(prefix + line);
  }
  blocks(root);
  return lines.join("\n");
}

export function FormattedText({ value }: { value: string }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (ref.current) populate(ref.current, value);
  }, [value]);
  return <div ref={ref} dir="auto" className="ow-prose" />;
}

const tools = [
  ["formatBlock", Heading2, "workspace.prose.heading"],
  ["bold", Bold, "workspace.prose.bold"],
  ["italic", Italic, "workspace.prose.italic"],
  ["underline", Underline, "workspace.prose.underline"],
  ["insertUnorderedList", List, "workspace.prose.bullets"],
  ["insertOrderedList", ListOrdered, "workspace.prose.numbers"],
  ["removeFormat", RemoveFormatting, "workspace.prose.clear"],
] as const;

interface EditorProps {
  value: string;
  label: string;
  placeholder?: string;
  disabled?: boolean;
  onChange: (value: string) => void;
}

function Editor({
  value,
  label,
  placeholder,
  disabled,
  onChange,
  expanded,
  toggle,
}: EditorProps & { expanded: boolean; toggle: () => void }) {
  const t = useT();
  const ref = useRef<HTMLDivElement>(null);
  const last = useRef<string | null>(null);
  const [active, setActive] = useState<string[]>([]);
  useLayoutEffect(() => {
    if (!ref.current || last.current === value) return;
    populate(ref.current, value);
    last.current = value;
  }, [value]);
  function update() {
    setActive(
      tools
        .filter(([cmd]) =>
          cmd === "formatBlock"
            ? document.queryCommandValue(cmd).toLowerCase() === "h2"
            : document.queryCommandState(cmd),
        )
        .map(([cmd]) => cmd),
    );
  }
  function save() {
    const el = ref.current!;
    last.current = el.innerText.trim() ? serialize(el) : "";
    onChange(last.current);
    update();
  }
  const Size = expanded ? Minimize : Maximize;
  const sizeLabel = t(expanded ? "workspace.prose.collapse" : "workspace.prose.expand");
  return (
    <div className="ow-prose-editor">
      <fieldset className="ow-group ow-prose-tools" aria-label={t("workspace.prose.format")}>
        {tools.map(([cmd, Icon, key]) => (
          <button
            type="button"
            key={cmd}
            disabled={disabled}
            aria-label={t(key)}
            title={t(key)}
            aria-pressed={cmd === "removeFormat" ? undefined : active.includes(cmd)}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => {
              ref.current?.focus();
              document.execCommand(
                cmd,
                false,
                cmd === "formatBlock" ? (active.includes(cmd) ? "div" : "h2") : undefined,
              );
              if (cmd === "removeFormat") document.execCommand("formatBlock", false, "div");
              save();
            }}
          >
            <Icon size={18} />
          </button>
        ))}
        <button type="button" aria-label={sizeLabel} title={sizeLabel} onClick={toggle}>
          <Size size={18} />
        </button>
      </fieldset>
      <div
        tabIndex={disabled ? -1 : 0}
        className="ow-prose"
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Inline formatting and selection ranges need a contenteditable host with textbox semantics.
        role="textbox"
        ref={ref}
        contentEditable={!disabled}
        aria-disabled={disabled}
        aria-multiline="true"
        aria-label={label}
        dir="auto"
        data-placeholder={placeholder}
        onInput={save}
        onMouseUp={update}
        onKeyUp={update}
        onFocus={update}
        onDrop={(event) => event.preventDefault()}
        onPaste={(event) => {
          event.preventDefault();
          document.execCommand("insertText", false, event.clipboardData.getData("text/plain"));
        }}
      />
    </div>
  );
}

export function FormattedTextEditor(props: EditorProps) {
  const [expanded, setExpanded] = useState(false);
  const id = useId();
  return (
    <>
      <Editor {...props} expanded={false} toggle={() => setExpanded(true)} />
      {expanded && (
        <Modal labelledBy={id} className="ow-prose-dialog" onClose={() => setExpanded(false)}>
          <h2 id={id}>{props.label}</h2>
          <Editor {...props} expanded toggle={() => setExpanded(false)} />
        </Modal>
      )}
    </>
  );
}

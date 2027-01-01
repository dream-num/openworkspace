import { Fragment } from "react";
import { DraftTable } from "./DraftTable";
import { bounds, literal } from "./markdown-edit";
import type { MarkdownNode } from "./markdown-edit";

// Editable leaves refer to the draft, not to offsets in the rendered DOM.
// Links are inert and HTML remains text, just as in the message reader.
export function MarkdownEditor({
  root,
  text,
  editing = false,
}: {
  root: MarkdownNode;
  text: string;
  editing?: boolean;
}) {
  function render(node: MarkdownNode, index: number): React.ReactNode {
    const { start, end } = bounds(node);
    function leaf() {
      const span = literal(text, node);
      if (node.type === "text" && span.value.includes("\\")) {
        return Array.from(span.value.matchAll(/\\[!-/:-@[-`{-~]|[^\\]+|\\/g), (match) => {
          const escaped = match[0].startsWith("\\") && match[0].length === 2;
          const at = start + match.index + Number(escaped);
          return (
            <span key={at} data-at={at} data-end={start + match.index + match[0].length}>
              {escaped ? match[0][1] : match[0]}
            </span>
          );
        });
      }
      return (
        <span data-at={span.start} data-end={span.end}>
          {span.value || <br />}
        </span>
      );
    }
    if (node.type === "table") {
      const [header, ...rows] = node.children;
      const body = rows.map((row, at) => <Fragment key={bounds(row).start}>{render(row, at + 1)}</Fragment>);
      if (editing) return <DraftTable headers={header.children.map(render)}>{body}</DraftTable>;
      return (
        <div className="ch-table">
          <table>
            <thead>{render(header, 0)}</thead>
            <tbody>{body}</tbody>
          </table>
        </div>
      );
    }
    const children =
      "children" in node && node.type !== "tableRow" && node.children.length
        ? node.children.map((child, at) => <Fragment key={bounds(child).start}>{render(child, at)}</Fragment>)
        : leaf();
    switch (node.type) {
      case "root":
        return (
          <div className="ch-markdown">
            {text.startsWith("\n") && (
              <div data-at={0} data-end={0}>
                <br />
              </div>
            )}
            {children}
            {text.endsWith("\n") && (
              <div data-at={end} data-end={end}>
                <br />
              </div>
            )}
          </div>
        );
      case "heading": {
        const Heading = ("h" + node.depth) as "h1" | "h2" | "h3" | "h4" | "h5" | "h6";
        return <Heading>{children}</Heading>;
      }
      case "paragraph":
        return <div>{children}</div>;
      case "strong":
        return <strong>{children}</strong>;
      case "emphasis":
        return <em>{children}</em>;
      case "delete":
        return <s>{children}</s>;
      case "link":
        return <span className="ch-draft-link">{children}</span>;
      case "code":
        return (
          <pre className="ch-code-block">
            <code>{children}</code>
          </pre>
        );
      case "inlineCode":
        return <code>{children}</code>;
      case "blockquote":
        return <blockquote>{children}</blockquote>;
      case "list":
        return node.ordered ? <ol start={node.start ?? 1}>{children}</ol> : <ul>{children}</ul>;
      case "listItem":
        return <li>{children}</li>;
      case "thematicBreak":
        return <hr />;
      case "tableRow":
        return (
          <tr>
            {node.children.map((cell, column) => {
              const Cell = index ? "td" : "th";
              return <Cell key={bounds(cell).start}>{render(cell, column)}</Cell>;
            })}
          </tr>
        );
      default:
        return children;
    }
  }
  return render(root, 0);
}

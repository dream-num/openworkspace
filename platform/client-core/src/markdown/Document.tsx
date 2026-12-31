import { memo, Suspense, useEffect, useRef } from "react";
import ReactMarkdown from "react-markdown";
import type { Components, ExtraProps } from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import { closedFence, CodeBlock, Diagram, Formula, inlineMath } from "./blocks";

type Element = NonNullable<ExtraProps["node"]>;

/** Locate the innermost rendered block by its source position, even if multiple paragraphs have identical text. */
function markPassage(children: Element["children"], offset: number): boolean {
  for (const child of children) {
    if (child.type !== "element" || !child.position) continue;
    const { start, end } = child.position;
    if (start.offset === undefined || end.offset === undefined || start.offset > offset || end.offset <= offset)
      continue;
    if (markPassage(child.children, offset)) return true;
    if (!/^(p|h[1-6]|li|tr|pre|blockquote|hr)$/.test(child.tagName)) continue;
    child.properties.dataPassage = "focused";
    return true;
  }
  return false;
}

function renderers(source: string, images?: boolean): Components {
  return {
    // Attachment previews must not fetch tracking pixels from the sender.
    ...(!images && { img: ({ alt }: { alt?: string }) => <span>{alt}</span> }),
    code: ({ children, className }) =>
      className?.includes("math-inline") && typeof children === "string" ? (
        inlineMath(children)
      ) : (
        <code>{children}</code>
      ),
    pre: ({ node, children }) => {
      const code = node?.children[0];
      if (code?.type !== "element" || code.tagName !== "code") return <pre>{children}</pre>;
      const body = code.children[0];
      const text = body?.type === "text" ? body.value.replace(/\n$/, "") : "";
      const classes = code.properties.className;
      const language = Array.isArray(classes) ? String(classes[0]).replace(/^language-/, "") : "";
      const fallback = <CodeBlock language={language} source={text} complete />;
      const position = node?.position;
      const original = position && source.slice(position.start.offset, position.end.offset);
      const focused = node?.properties.dataPassage === "focused";
      let block = fallback;
      if (language.toLowerCase() === "mermaid" && original && closedFence(original)) {
        block = (
          <Suspense fallback={fallback}>
            <Diagram source={text} fallback={fallback} />
          </Suspense>
        );
      } else if (Array.isArray(classes) && classes.includes("math-display")) {
        block = (
          <Suspense fallback={fallback}>
            <Formula expression={text} display />
          </Suspense>
        );
      }
      return focused ? <div data-passage="focused">{block}</div> : block;
    },
    // Links leave the workspace in a new tab.
    a: ({ node: _node, ...properties }) => (
      <a {...properties} target="_blank" rel="noreferrer noopener">
        {properties.children}
      </a>
    ),
  };
}

function Document({
  source,
  offset,
  images,
  centerPassage,
}: {
  source: string;
  offset?: number;
  images?: boolean;
  centerPassage: (passage: HTMLElement) => void;
}) {
  const article = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (offset === undefined) return;
    const passage = article.current?.querySelector<HTMLElement>('[data-passage="focused"]');
    if (passage) centerPassage(passage);
  }, [source, offset, centerPassage]);
  const focus = () => (tree: Pick<Element, "children">) => {
    if (offset !== undefined) markPassage(tree.children, offset);
  };
  return (
    <div ref={article} className="ow-markdown-body">
      <ReactMarkdown
        remarkPlugins={[remarkGfm, remarkMath]}
        rehypePlugins={[focus]}
        components={renderers(source, images)}
      >
        {source}
      </ReactMarkdown>
    </div>
  );
}

export default memo(Document);

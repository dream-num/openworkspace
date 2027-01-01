import { CodeBlock } from "@open-workspace/client-core/markdown/blocks";
import Markdown from "react-markdown";
import type { Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { chatBold } from "./markdown-edit";
import type { Root } from "./markdown-edit";

// A message never loads a remote image or runs the sender's HTML. Use the same code
// control as the document reader, including keyboard scrolling and copying the source.
const components: Components = {
  a({ href, children }) {
    if (!href || !/^(?:https?:\/\/|mailto:)/i.test(href)) return <>{children}</>;
    return (
      <a href={href} target="_blank" rel="noopener noreferrer nofollow" title={href}>
        {children}
      </a>
    );
  },
  img({ alt }) {
    return <>{alt}</>;
  },
  table({ children }) {
    return (
      <div className="ch-table">
        <table>{children}</table>
      </div>
    );
  },
  pre({ node, children }) {
    const code = node?.children[0];
    if (code?.type !== "element" || code.tagName !== "code") return <pre>{children}</pre>;
    const language = /language-(\S+)/.exec(String(code.properties.className ?? ""))?.[1] ?? "";
    const source = code.children.map((child) => (child.type === "text" ? child.value : "")).join("");
    return <CodeBlock language={language} source={source.replace(/\n$/, "")} complete />;
  },
};

export default function MarkdownMessage({ text }: { text: string }) {
  return (
    <div className="ch-text ch-markdown">
      <Markdown remarkPlugins={[remarkGfm, () => (root: Root) => chatBold(text, root)]} components={components}>
        {text}
      </Markdown>
    </div>
  );
}

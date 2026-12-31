import { lazy, Suspense, useEffect, useState } from "react";
import { useT } from "../i18n";
import { Button } from "../ui/Button";
import { Check, Copy } from "../ui/icons";
import "./blocks.css";

export const Formula = lazy(() =>
  import("./Formula").catch(() => ({ default: ({ expression }: { expression: string }) => <>{expression}</> })),
);
export const Diagram = lazy(() =>
  import("./Diagram").catch(() => ({ default: ({ fallback }: { fallback: React.ReactNode }) => <>{fallback}</> })),
);

export function inlineMath(expression: string) {
  // Currency ranges like "$5 to $9" must keep both signs.
  if (!expression || /\s$/.test(expression)) return "$" + expression + "$";
  return (
    <Suspense fallback={expression}>
      <Formula expression={expression} />
    </Suspense>
  );
}

/** Require a matching closer before drawing a diagram from a file or streamed answer. */
export function closedFence(source: string) {
  const mark = /^ {0,3}(\x60{3,}|~{3,})/.exec(source)?.[1];
  const end = source.slice(source.lastIndexOf("\n") + 1).trim();
  return Boolean(mark && end.startsWith(mark) && /^(?:\x60+|~+)$/.test(end));
}

export function useCopyText(text: () => string, onCopy?: () => void) {
  const [state, setState] = useState<"copied" | "failed">();
  useEffect(() => {
    if (!state) return;
    const timer = window.setTimeout(() => setState(undefined), 2000);
    return () => window.clearTimeout(timer);
  }, [state]);
  async function copy() {
    try {
      await navigator.clipboard.writeText(text());
      setState("copied");
      onCopy?.();
    } catch {
      setState("failed");
    }
  }
  return { state, copy };
}

function CopyCode({ text }: { text: string }) {
  const t = useT();
  const { state, copy } = useCopyText(() => text);
  const label = t(
    state === "copied"
      ? "workspace.markdown.copied"
      : state === "failed"
        ? "workspace.markdown.copyFailed"
        : "workspace.markdown.copyCode",
  );
  return (
    <Button
      size="sm"
      icon={state === "copied" ? Check : Copy}
      disabled={!text.trim()}
      aria-live="polite"
      onClick={() => void copy()}
    >
      {label}
    </Button>
  );
}

const CodeSyntax = lazy(() => import("./CodeSyntax").catch(() => ({ default: ({ text }: { text: string }) => text })));
const languageNames = new Map([
  ["ts", "TypeScript"],
  ["typescript", "TypeScript"],
  ["js", "JavaScript"],
  ["javascript", "JavaScript"],
  ["json", "JSON"],
  ["html", "HTML"],
  ["xml", "XML"],
  ["yaml", "YAML"],
  ["yml", "YAML"],
  ["css", "CSS"],
  ["tsx", "TSX"],
  ["jsx", "JSX"],
  ["sql", "SQL"],
  ["python", "Python"],
  ["py", "Python"],
  ["go", "Go"],
  ["java", "Java"],
  ["rust", "Rust"],
  ["cpp", "C++"],
  ["csharp", "C#"],
  ["bash", "Bash"],
  ["shell", "Shell"],
]);

export function CodeBlock({
  language,
  source,
  complete,
  text = source,
}: {
  language: string;
  source: string;
  complete: boolean;
  text?: string;
}) {
  const t = useT();
  const syntax = language.toLowerCase();
  const label = languageNames.get(syntax) ?? (language || t("workspace.markdown.code"));
  // Avoid tokenizing a partial stream or locking up the thread on a large generated file.
  const highlight = complete && syntax && text.length <= 32_000;
  return (
    <div className="cp-code" dir="ltr">
      <div className="cp-code-bar">
        <span>{label}</span>
        {complete && <CopyCode text={source} />}
      </div>
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- The overflow area must be reachable for keyboard scrolling. */}
      <pre tabIndex={0}>
        <code>
          {highlight ? (
            <Suspense fallback={text}>
              <CodeSyntax language={syntax} text={text} />
            </Suspense>
          ) : (
            text
          )}
        </code>
      </pre>
    </div>
  );
}

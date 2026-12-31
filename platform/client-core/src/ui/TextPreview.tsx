import { Component, lazy, Suspense, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useT } from "../i18n";
import { textReader } from "../markdown/pages";
import type { TextSource } from "../markdown/pages";
import { Button } from "./Button";
import { LoadingBar } from "./LoadingBar";
import "../markdown/document.css";

const Document = lazy(() => import("../markdown/Document"));

/** One broken block must not take down the enclosing file viewer. */
class BlockBoundary extends Component<{ source: string; children: ReactNode }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    return this.state.failed ? <pre>{this.props.source}</pre> : this.props.children;
  }
}

interface Props {
  source: Blob | TextSource;
  markdown: boolean;
  offset?: number;
  className?: string;
  images?: boolean;
}

// Measured positions of blocks already visited. The rest get an estimate until they approach the viewport.
function layout() {
  const tops = [0];
  const sizes: number[] = [];
  function measure(index: number, size: number) {
    if (sizes[index] === size) return;
    sizes[index] = size;
    tops.length = Math.min(tops.length, index + 1);
  }
  function top(index: number) {
    while (tops.length <= index) {
      const previous = tops.length - 1;
      tops.push(tops[previous] + (sizes[previous] ?? 1000));
    }
    return tops[index];
  }
  function find(y: number, count: number) {
    let lo = 0,
      hi = count;
    while (lo + 1 < hi) {
      const mid = (lo + hi) >>> 1;
      if (top(mid) <= y) lo = mid;
      else hi = mid;
    }
    return lo;
  }
  return { measure, top, find };
}

export function TextPreview({ source, markdown, className, offset, images }: Props) {
  const t = useT();
  const host = useRef<HTMLElement>(null);
  const { reader, positions } = useMemo(
    () => ({ reader: textReader(source, markdown), positions: layout() }),
    [source, markdown],
  );
  const [visible, show] = useState({ start: 0, end: 0 });
  const [failed, fail] = useState(false);
  const [previous, remember] = useState(reader);
  if (previous !== reader) {
    remember(reader);
    fail(false);
    show({ start: 0, end: 0 });
  }
  const [, refresh] = useState(0);
  const focus = useRef<number | undefined>(undefined);
  const update = useRef<() => void>(() => {});
  const count = reader.count;
  const { start, end } = visible;
  const seeking = offset !== undefined && reader.characters <= offset && !reader.done;
  const rows = [];
  let missing: number | undefined;
  const limit = seeking ? 0 : Math.min(end, count);
  for (let i = start; i < limit; i++) {
    const block = reader.block(i);
    if (!block) missing ??= i;
    const at = offset === undefined ? undefined : offset - reader.offset(i);
    rows.push(
      <div
        key={i}
        className="ow-text-block"
        data-block={i}
        style={block ? undefined : { height: positions.top(i + 1) - positions.top(i) }}
      >
        {!block ? (
          <LoadingBar />
        ) : block.literal ? (
          <pre dir="auto">{block.text.replace(/\r?\n$/, "")}</pre>
        ) : (
          <BlockBoundary source={block.text}>
            <Suspense fallback={<LoadingBar />}>
              <Document
                source={block.text}
                images={images}
                offset={at !== undefined && at >= 0 && at < block.text.length ? at : undefined}
              />
            </Suspense>
          </BlockBoundary>
        )}
      </div>,
    );
  }
  // A deep citation walks only the byte index. Intermediate blocks never mount.
  const want = seeking ? count : (missing ?? (!reader.done && end >= count ? count : undefined));
  useEffect(() => {
    if (want === undefined || failed) return;
    const controller = new AbortController();
    void reader.load(want, controller.signal, seeking ? undefined : visible).then(
      () => {
        if (!controller.signal.aborted) refresh((n) => n + 1);
      },
      () => {
        if (!controller.signal.aborted) fail(true);
      },
    );
    return () => controller.abort();
  }, [reader, want, failed, seeking, visible]);

  useLayoutEffect(() => {
    const el = host.current!;
    el.scrollTop = 0;
    focus.current = undefined;
  }, [reader, offset]);

  useLayoutEffect(() => {
    const el = host.current!;
    function windowChanged() {
      const y = el.scrollTop;
      const first = positions.find(Math.max(0, y - 700), count);
      const last = Math.min(count, positions.find(y + el.clientHeight + 700, count) + 1);
      show((current) => (current.start === first && current.end === last ? current : { start: first, end: last }));
    }
    update.current = windowChanged;
    if (offset !== undefined && !seeking && focus.current !== offset && count) {
      let row = count - 1;
      while (row && reader.offset(row) > offset) row--;
      el.scrollTop = positions.top(row);
      focus.current = offset;
    }
    const observer = new ResizeObserver((entries) => {
      const anchor = positions.find(el.scrollTop, count);
      const before = positions.top(anchor);
      let changed = false;
      for (const { target } of entries) {
        if (target === el) continue;
        const row = Number((target as HTMLElement).dataset.block);
        const height = target.getBoundingClientRect().height;
        if (height && Math.abs(height - (positions.top(row + 1) - positions.top(row))) > 0.01) {
          positions.measure(row, height);
          changed = true;
        }
      }
      if (changed) {
        el.scrollTop += positions.top(anchor) - before;
        refresh((n) => n + 1);
      }
      windowChanged();
    });
    observer.observe(el);
    for (const element of el.querySelectorAll(".ow-text-block")) observer.observe(element);
    windowChanged();
    return () => observer.disconnect();
  }, [positions, reader, count, start, end, offset, seeking]);

  return (
    <article
      ref={host}
      className={["ow-text-reader", markdown && "ow-markdown", className].filter(Boolean).join(" ")}
      onScroll={() => update.current()}
    >
      <div style={{ height: positions.top(Math.min(start, count)) }} />
      {rows}
      <div style={{ height: positions.top(count) - positions.top(Math.min(end, count)) }} />
      {failed ? (
        <div role="alert">
          {t("workspace.resourceCard.error")}{" "}
          <Button size="sm" onClick={() => fail(false)}>
            {t("workspace.tryAgain")}
          </Button>
        </div>
      ) : (
        !reader.done && <LoadingBar />
      )}
    </article>
  );
}

import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useLocale, useT } from "../i18n";
import { displayDate } from "../model";
import { ChevronDown } from "./icons";
import { LoadingBar } from "./LoadingBar";
import "./change-history.css";

// The creator stays available even when the history has not been requested or cannot be read.
export function ChangeHistory<T extends { at: string }>({
  className,
  creator,
  label,
  entries,
  load,
  describe,
  details,
}: {
  className: string;
  creator: ReactNode;
  label: string;
  entries?: T[];
  load?: (signal: AbortSignal) => Promise<T[]>;
  describe: (entry: T) => ReactNode;
  details: (entry: T) => ReactNode;
}) {
  const t = useT(),
    locale = useLocale(),
    id = useId();
  const [open, setOpen] = useState(false);
  const [loaded, setLoaded] = useState<T[]>();
  const [failed, setFailed] = useState(false);
  const request = useRef<AbortController | null>(null);
  useEffect(() => () => request.current?.abort(), []);
  const rows = entries ?? loaded;
  const section = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (open) section.current?.scrollIntoView({ block: "nearest" });
  }, [open, rows, failed]);
  function read() {
    if (rows || request.current || !load) return;
    setFailed(false);
    const controller = new AbortController();
    request.current = controller;
    void load(controller.signal)
      .then(
        (result) => {
          if (!controller.signal.aborted) setLoaded(result);
        },
        () => {
          if (!controller.signal.aborted) setFailed(true);
        },
      )
      .finally(() => {
        request.current = null;
      });
  }
  return (
    <section ref={section} className={`ow-change-history ${className}`}>
      <div className="ow-history-heading">
        <span>{creator}</span>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={id}
          onClick={() => {
            if (!open) read();
            setOpen(!open);
          }}
        >
          {label}
          <ChevronDown size={16} aria-hidden />
        </button>
      </div>
      <div id={id} className="ow-history-list" hidden={!open}>
        {open &&
          (failed ? (
            <div role="alert">
              {t("workspace.history.failed")}{" "}
              <button type="button" onClick={read}>
                {t("workspace.history.retry")}
              </button>
            </div>
          ) : !rows ? (
            <LoadingBar placement="list" label={t("workspace.history.loading")} />
          ) : !rows.length ? (
            <div>{t("workspace.history.empty")}</div>
          ) : (
            rows
              .slice()
              .reverse()
              .map((entry, index) => (
                <div key={index}>
                  <div className="ow-history-heading">
                    <span>{describe(entry)}</span>
                    <time dateTime={entry.at}>
                      {displayDate(Date.parse(entry.at), locale, {
                        month: "short",
                        day: "numeric",
                        hour: "numeric",
                        minute: "2-digit",
                      })}
                    </time>
                  </div>
                  {details(entry)}
                </div>
              ))
          ))}
      </div>
    </section>
  );
}

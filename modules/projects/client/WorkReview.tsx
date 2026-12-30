import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { displayNumber, displayTimeZone } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText } from "@open-workspace/client-core/shell";
import { ArrowLeft, ChevronRight, Copy } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { PROJECT_CAPABILITIES, PROJECT_EVENTS } from "@open-workspace/core/projects";
import type { ProjectWorkQuery, ProjectWorkResult } from "@open-workspace/core/projects";
import { calendarDays } from "@open-workspace/intl/time";
import { useEffect, useState } from "react";
import { projectApi } from "./project-api";
import { sourceKind } from "./project-sources";

type Project = { id: string; title: string };
type Filter = "mine" | "open" | "waiting" | "late" | "blocked" | "unscheduled" | "workload";
const filters = ["mine", "waiting", "open", "late", "blocked", "unscheduled", "workload"] as const;
const labels = {
  mine: "work.mine",
  waiting: "pulse.waiting",
  open: "work.open",
  late: "work.late",
  blocked: "work.blocked",
  unscheduled: "plan.unscheduled",
  workload: "pulse.workload",
};

export function WorkReview({ projects, personal = false }: { projects: Project[]; personal?: boolean }) {
  const locale = useLocale(),
    t = useT();
  const [filter, select] = useState<Filter>(personal ? "mine" : "open");
  const [owner, setOwner] = useState("");
  const [offset, change] = useState(0);
  const [revision, refresh] = useState(0);
  const [failure, fail] = useState("");
  const [loaded, set] = useState<{ key: string; result: ProjectWorkResult }>();
  const days = calendarDays(displayTimeZone());
  const query: ProjectWorkQuery = {
    projectIds: projects.map((p) => p.id),
    offset,
    limit: 12,
    owner: filter === "mine" ? "@me" : owner || undefined,
    filter: filter === "mine" || filter === "workload" ? "open" : filter,
  };
  const key = JSON.stringify(query);
  const result = loaded?.key === key ? loaded.result : undefined;
  const reload = () => refresh((value) => value + 1);
  const reset = () => {
    set(undefined);
    reload();
  };
  useLiveEvents(["authorization.access.changed", "projects.project.*", "todos.item.*"], reset, reset);
  useEffect(
    () =>
      scheduleLoad(() => {
        const controller = new AbortController();
        fail("");
        const timer = setTimeout(() => {
          void callCapability<ProjectWorkResult>(PROJECT_CAPABILITIES.workQuery, JSON.parse(key), {
            signal: controller.signal,
          }).then(
            (result) => {
              if (!controller.signal.aborted) set({ result, key });
            },
            (error) => {
              if (!controller.signal.aborted) fail(errorText(error));
            },
          );
        }, 100);
        return () => {
          clearTimeout(timer);
          controller.abort();
        };
      }),
    [key, revision],
  );
  const maximum = Math.max(1, ...(result?.workload.map((row) => row.plannedMinutes) ?? []));
  return (
    <section className="pr-focus" aria-label={t("projects.pulse.work")}>
      <div className="pr-focus-tools">
        {filters.map((id) => (
          <button
            key={id}
            type="button"
            aria-pressed={filter === id}
            onClick={() => {
              select(id);
              change(0);
              setOwner("");
            }}
          >
            {t("projects." + labels[id])}
            {filter === id && result && (
              <span>{displayNumber(id === "workload" ? result.workload.length : result.total)}</span>
            )}
          </button>
        ))}
      </div>
      {owner && (
        <div className="pw-inline">
          <PersonChip id={owner} name={result?.items[0]?.owner} size={22} />
          <button
            type="button"
            className="text-button"
            onClick={() => {
              setOwner("");
              change(0);
            }}
          >
            {t("projects.work.clear")}
          </button>
        </div>
      )}
      {failure ? (
        <div role="alert">
          {failure}{" "}
          <button type="button" onClick={reset}>
            {t("workspace.tryAgain")}
          </button>
        </div>
      ) : !result ? (
        <LoadingBar placement="list" label={t("projects.loading")} />
      ) : (
        <>
          {result.partial && (
            <small>
              <output>{t("projects.summary.unavailable")}</output>
            </small>
          )}
          {filter === "workload" ? (
            <div className="pr-load">
              <small>{t("projects.pulse.loadHelp")}</small>
              {result.workload.map((entry) => (
                <div key={entry.ownerId ?? ""} className="pr-load-row">
                  {entry.ownerId ? (
                    <PersonChip id={entry.ownerId} name={entry.owner} size={24} />
                  ) : (
                    t("projects.pulse.unassigned")
                  )}
                  <div>
                    <strong>
                      {t("projects.pulse.duration")} ·{" "}
                      {displayNumber(entry.plannedMinutes / 60, { maximumFractionDigits: 2 })}
                    </strong>
                    <progress aria-label={t("projects.pulse.duration")} max={maximum} value={entry.plannedMinutes} />
                    <small className="pr-load-counts">
                      <span>
                        {t("projects.plan.unscheduled")} · {displayNumber(entry.unscheduled)}
                      </span>
                      <span>
                        {t("projects.pulse.overlap")} · {displayNumber(entry.overlaps)}
                      </span>
                    </small>
                  </div>
                  {entry.ownerId && (
                    <button
                      type="button"
                      onClick={() => {
                        setOwner(entry.ownerId!);
                        select("open");
                        change(0);
                      }}
                    >
                      {t("projects.pulse.details")} · {displayNumber(entry.count)}
                      <ChevronRight size={16} />
                    </button>
                  )}
                </div>
              ))}
            </div>
          ) : (
            <>
              {result.items.map((item) => (
                <div key={item.taskId} className="pr-focus-row">
                  <div>
                    <a
                      dir="auto"
                      href={
                        "#/projects/p/" +
                        encodeURIComponent(item.projectId) +
                        "?section=progress&task=" +
                        encodeURIComponent(item.taskId)
                      }
                    >
                      {item.title}
                    </a>
                    <small>
                      {projects.find((p) => p.id === item.projectId)?.title}
                      {!!item.blockedBy.length && (
                        <>
                          {" "}
                          · {t("projects.work.blocked")} ({displayNumber(item.blockedBy.length)})
                        </>
                      )}
                      {!!item.downstream && (
                        <>
                          {" "}
                          · {t("projects.pulse.downstream")} ({displayNumber(item.downstream)})
                        </>
                      )}
                    </small>
                  </div>
                  {item.ownerId ? (
                    <PersonChip id={item.ownerId} name={item.owner} size={20} />
                  ) : (
                    <span>{t("projects.pulse.unassigned")}</span>
                  )}
                  <span data-late={item.overdue}>
                    {item.overdue && <>{t("projects.work.late")} · </>}
                    {item.due
                      ? t("projects.plan.due", {
                          date: displayDate(days.start(item.due), locale, { month: "short", day: "numeric" }),
                        })
                      : item.plannedStart
                        ? displayDate(Date.parse(item.plannedStart), locale, {
                            month: "short",
                            day: "numeric",
                            hour: "numeric",
                            minute: "2-digit",
                          })
                        : t("projects.plan.unscheduled")}
                  </span>
                </div>
              ))}
              {(offset > 0 || result.total > 12) && (
                <div className="prj-actions">
                  <button type="button" disabled={!offset} onClick={() => change(Math.max(0, offset - 12))}>
                    {t("projects.graph.previous")}
                  </button>
                  <button type="button" disabled={offset + 12 >= result.total} onClick={() => change(offset + 12)}>
                    {t("projects.graph.next")}
                  </button>
                </div>
              )}
            </>
          )}
          {!result.total && <p className="prj-muted">{t("projects.pulse.empty")}</p>}
          {projects.length > 1 && <small>{t("projects.pulse.unique")}</small>}
        </>
      )}
    </section>
  );
}

// A team overview reads the hub's live relationships. Sending its link never publishes the sender's personal selection.
export function FocusPage({ hub }: { hub?: string }) {
  const t = useT();
  const [group, setGroup] = useState(0);
  const [data, setData] = useState<Project[]>();
  const [error, fail] = useState("");
  const [copied, copy] = useState(false);
  const [rev, reload] = useState(0);
  const refresh = () => {
    setData(undefined);
    reload((n) => n + 1);
  };
  useLiveEvents(
    [
      "authorization.access.changed",
      PROJECT_EVENTS.goalRemoved,
      PROJECT_EVENTS.resourceBound,
      PROJECT_EVENTS.goalUpdated,
    ],
    refresh,
    refresh,
  );
  useEffect(
    () =>
      scheduleLoad(() => {
        let active = true;
        fail("");
        async function load() {
          if (hub) {
            const goal = await projectApi.getGoal(hub);
            return [
              { id: goal.id, title: goal.title },
              ...goal.bindings.flatMap((b) =>
                sourceKind(b) === "dependency" && b.title ? [{ id: b.resource.id, title: b.title }] : [],
              ),
            ];
          }
          const items: Project[] = [];
          let cursor;
          do {
            const result = await projectApi.listCards({
              state: "active",
              scope: "all",
              limit: 100,
              suggestionCursor: cursor,
            });
            items.push(...result.cards);
            cursor = result.nextCursor;
          } while (active && cursor);
          return items;
        }
        void load().then(
          (rows) => {
            if (active) setData(rows);
          },
          (reason) => {
            if (active) fail(errorText(reason));
          },
        );
        return () => {
          active = false;
        };
      }),
    [hub, rev],
  );
  const title = hub ? t("projects.pulse.link") : t("projects.pulse.focus");
  const offset = Math.max(0, Math.min(group, Math.ceil((data?.length ?? 0) / 50) - 1)) * 50;
  return (
    <section className="pd-portfolios">
      <a
        className="prj-back"
        href={hub ? "#/projects/p/" + encodeURIComponent(hub) + "?section=related" : "#/projects"}
      >
        <ArrowLeft size={16} />
        {t("projects.back")}
      </a>
      <header className="prj-heading">
        <h1>
          {title}
          {hub && data?.[0] && <> · {data[0].title}</>}
        </h1>
        {hub && (
          <button
            type="button"
            onClick={() => {
              void navigator.clipboard.writeText(location.href).then(
                () => copy(true),
                (reason) => fail(errorText(reason)),
              );
            }}
          >
            <Copy size={16} />
            {t(copied ? "projects.pulse.copied" : "projects.pulse.copy")}
          </button>
        )}
      </header>
      {hub && <p className="prj-muted">{t("projects.pulse.shared")}</p>}
      {error ? (
        <p role="alert">
          {error}{" "}
          <button type="button" onClick={refresh}>
            {t("workspace.tryAgain")}
          </button>
        </p>
      ) : !data ? (
        <LoadingBar label={t("projects.loading")} />
      ) : !data.length ? (
        <p>{t("projects.pulse.empty")}</p>
      ) : (
        <>
          {data.length > 50 && (
            <SelectControl
              aria-label={t("projects.pulse.scope")}
              value={offset / 50}
              onChange={(e) => setGroup(Number(e.target.value))}
            >
              {data.map(
                (_, i) =>
                  i % 50 === 0 && (
                    <option key={i} value={i / 50}>
                      {t("projects.pulse.range", { start: i + 1, end: Math.min(i + 50, data.length) })}
                    </option>
                  ),
              )}
            </SelectControl>
          )}
          <WorkReview key={offset} projects={data.slice(offset, offset + 50)} personal={!hub} />
        </>
      )}
    </section>
  );
}

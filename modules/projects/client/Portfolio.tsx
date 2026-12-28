import { useMinute } from "@open-workspace/client-core/desk";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { displayTimeZone, displayNumber } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { errorText } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { PROJECT_EVENTS } from "@open-workspace/core/projects";
import type { ProjectPreferences, ProjectRecord } from "@open-workspace/core/projects";
import { createTimeService } from "@open-workspace/intl/time";
import { useEffect, useState } from "react";
import { projectApi } from "./project-api";
import { useApprovalRows } from "./ProjectApprovals";
import { useProjectPreferences } from "./use-project-preferences";
import { WorkReview } from "./WorkReview";

type Collection = NonNullable<ProjectPreferences["portfolios"]>[number];
type Follows = NonNullable<ProjectPreferences["follows"]>;

function ChooseProjects({
  initial,
  close,
  save,
  busy,
}: {
  initial: Collection;
  close(): void;
  save(next: Collection): Promise<void>;
  busy: boolean;
}) {
  const t = useT();
  const [name, rename] = useState(initial.name);
  const [ids, select] = useState(initial.projects);
  const [query, search] = useState("");
  const [choices, setChoices] = useState<Awaited<ReturnType<typeof projectApi.listCards>>>();
  const [error, setError] = useState("");
  useEffect(() => {
    let active = true;
    const timer = setTimeout(() => {
      void projectApi.listCards({ state: "active", scope: "all", limit: 50, query: query.trim() || undefined }).then(
        (rows) => {
          if (active) setChoices(rows);
        },
        (reason) => {
          if (active) setError(errorText(reason));
        },
      );
    }, 160);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [query]);
  return (
    <div className="pd-card pw-stack">
      <label>
        {t("projects.updates.portfolio")}
        <input ref={focusOnMount} value={name} maxLength={100} onChange={(e) => rename(e.target.value)} />
      </label>
      <input
        type="search"
        value={query}
        aria-label={t("projects.search")}
        placeholder={t("projects.search")}
        onChange={(e) => search(e.target.value)}
      />
      {error && <p role="alert">{error}</p>}
      <div className="pd-choices">
        {choices?.cards.map((card) => (
          <label className="pw-inline" key={card.id}>
            <Checkbox
              checked={ids.includes(card.id)}
              onChange={(e) => select(e.target.checked ? [...ids, card.id] : ids.filter((id) => id !== card.id))}
            />
            <bdi>{card.title}</bdi>
          </label>
        ))}
        {choices && !choices.cards.length && <span>{t("projects.work.none")}</span>}
      </div>
      <div className="prj-actions">
        <button
          type="button"
          disabled={busy || !name.trim() || !ids.length}
          className="primary"
          onClick={() =>
            void save({
              ...initial,
              name: name.trim(),
              projects: ids,
            })
          }
        >
          {t("projects.work.save")} · {displayNumber(ids.length)}
        </button>
        <button type="button" onClick={close}>
          {t("projects.work.cancel")}
        </button>
      </div>
    </div>
  );
}

function Summary({ goal, follows, clock }: { clock: number; goal: ProjectRecord; follows?: Follows }) {
  const t = useT(),
    locale = useLocale();
  const [requests] = useApprovalRows(goal);
  const base = "#/projects/p/" + encodeURIComponent(goal.id);
  const time = createTimeService();
  const zone = displayTimeZone();
  const today = time.today(zone);
  const health = goal.progress?.updates.at(-1);
  const milestone = goal.plan?.milestones.filter((m) => !m.done).sort((a, b) => a.date.localeCompare(b.date))[0];
  const tasks = goal.bindings.filter((b) => b.taskSchedule && b.taskSchedule.state !== "dismissed");
  const marks = goal.plan?.milestones ?? [];
  const open = tasks.filter((b) => b.taskSchedule?.state !== "done" && b.taskSchedule?.state !== "dismissed");
  const ids = new Set(open.map((b) => b.resource.id));
  const blocked = new Set(
    goal.plan?.dependencies.filter((d) => ids.has(d.before) && ids.has(d.after)).map((d) => d.after),
  );
  const found = (kind: string, id: string) => follows?.some((f) => f.kind === kind && f.id === id);
  const approvals = requests?.flatMap((row) => (row.request ? [row.request] : []));
  const tracked = tasks.filter((b) => found("task", b.resource.id));
  const reviews = approvals?.filter((r) => found("approval", r.id));
  if (follows && !found("project", goal.id) && !tracked.length && !reviews?.length) return null;
  return (
    <article className="pd-card pd-summary">
      <header className="prj-bar">
        <a href={base}>
          <bdi>{goal.title}</bdi>
        </a>
        {health && (
          <a href={base + "?section=overview"} className="pd-health" data-health={health.health}>
            {t(`projects.updates.${health.health}`)}
          </a>
        )}
      </header>
      <small>
        {t("projects.links.owner")} · {goal.participants.find((p) => p.userId === goal.ownerId)?.name || goal.ownerId}
      </small>
      {goal.deadlineAt && (
        <small>
          {t("projects.panel.deadline", {
            date: displayDate(Date.parse(goal.deadlineAt), locale, { dateStyle: "medium" }),
          })}
        </small>
      )}
      {health && (
        <small>
          {t("projects.work.updated")} · {displayDate(Date.parse(health.at), locale, { dateStyle: "medium" })}
        </small>
      )}
      {(!health || Date.parse(health.at) < clock - 7 * 86400000) && <small>{t("projects.brief.noneProgress")}</small>}
      {health && <p dir="auto">{health.text}</p>}
      {health?.next && (
        <p dir="auto">
          <strong>{t("projects.summary.next")}</strong> · {health.next}
        </p>
      )}
      {health?.help && (
        <p dir="auto">
          <strong>{t("projects.updates.help")}</strong> · {health.help}
        </p>
      )}
      {!!marks.length && (
        <a href={base + "?section=progress"}>
          {t("projects.plan.milestones")} · {displayNumber(marks.filter((m) => m.done).length)} /{" "}
          {displayNumber(marks.length)}
        </a>
      )}
      <a href={base + "?section=progress"}>
        {t("projects.plan.completedCount", {
          done: tasks.filter((b) => b.taskSchedule?.state === "done").length,
          count: tasks.length,
        })}
      </a>
      <progress
        max={tasks.length || 1}
        value={tasks.filter((b) => b.taskSchedule?.state === "done").length}
        aria-label={goal.title}
      />
      <div className="pd-metrics">
        <span>
          {t("projects.work.late")} · {displayNumber(open.filter((b) => b.taskSchedule?.overdue).length)}
        </span>
        <span>
          {t("projects.work.blocked")} · {displayNumber(blocked.size)}
        </span>
        {approvals && (
          <a href={base + "?section=approvals"}>
            {t("projects.nav.approvals")} · {displayNumber(approvals.filter((r) => r.status === "pending").length)}
          </a>
        )}
      </div>
      {milestone && (
        <a href={base + "?section=progress"}>
          {milestone.date < today && (
            <b className="pd-health" data-health="offTrack">
              {t("projects.work.late")}
            </b>
          )}
          {t("projects.work.milestone")} · {milestone.title} ·{" "}
          {displayDate(time.dayBounds(milestone.date, zone).start, locale, { dateStyle: "medium" })}
        </a>
      )}
      {tracked.map((row) => (
        <a key={row.id} href={base + "?section=progress&task=" + encodeURIComponent(row.resource.id)}>
          {row.title} ·{" "}
          {t(
            `projects.work.${row.taskSchedule?.overdue ? "late" : row.taskSchedule?.state === "dismissed" ? "none" : row.taskSchedule?.state}`,
          )}
        </a>
      ))}
      {reviews?.map((r) => (
        <a key={r.id} href={base + "?section=approvals"}>
          {r.title} · {t(`projects.approval.state.${r.status}`)}
        </a>
      ))}
    </article>
  );
}

export function Portfolio() {
  const clock = useMinute();
  const t = useT();
  const prefs = useProjectPreferences("home");
  const [id, choose] = useState("");
  const [editing, edit] = useState<Collection>();
  const [confirm, setConfirm] = useState(false);
  const list = prefs.value?.portfolios ?? [];
  const current = list.find((item) => item.id === id);
  const follows = prefs.value?.follows ?? [];
  const projects = current?.projects ?? [...new Set(follows.map((f) => f.projectId))];
  const [page, setPage] = useState(0);
  const offset = Math.min(page, Math.max(0, Math.ceil(projects.length / 12) - 1)) * 12;
  const ids = JSON.stringify(projects.slice(offset, offset + 12));
  const [loaded, setLoaded] = useState<{ ids: string; goals: ProjectRecord[]; partial: boolean }>();
  const [revision, refresh] = useState(0);
  const reload = () => refresh((v) => v + 1);
  const clear = () => {
    setLoaded(undefined);
    reload();
  };
  useLiveEvents(
    ["authorization.access.changed", PROJECT_EVENTS.goalRemoved, PROJECT_EVENTS.resourceBound],
    clear,
    clear,
  );
  useLiveEvents([PROJECT_EVENTS.goalUpdated, "todos.item.*", "approvals.request.*"], reload, clear);
  useEffect(() => {
    let live = true;
    const pending: string[] = JSON.parse(ids);
    const goals: ProjectRecord[] = [];
    async function load() {
      for (let i = 0; live && i < pending.length; i += 3) {
        const batch = await Promise.all(
          pending.slice(i, i + 3).map((key) => projectApi.getGoal(key, displayTimeZone()).catch(() => undefined)),
        );
        for (const goal of batch) if (goal) goals.push(goal);
      }
      if (live) setLoaded({ ids, goals, partial: goals.length < pending.length });
    }
    const timer = setTimeout(() => void load(), 100);
    window.addEventListener("focus", reload);
    return () => {
      live = false;
      clearTimeout(timer);
      window.removeEventListener("focus", reload);
    };
  }, [ids, revision]);
  const goals = loaded?.ids === ids ? loaded.goals : undefined;
  return (
    <section className="pd-portfolios">
      <a className="prj-back" href="#/projects">
        {t("projects.back")}
      </a>
      <header className="prj-heading">
        <h1>{t("projects.updates.portfolio")}</h1>
        <small>{t("projects.brief.private")}</small>
      </header>
      <div className="prj-actions">
        <SelectControl
          aria-label={t("projects.updates.portfolio")}
          value={current?.id ?? ""}
          onChange={(e) => {
            choose(e.target.value);
            setPage(0);
            edit(undefined);
            setConfirm(false);
          }}
        >
          <option value="">{t("projects.updates.following")}</option>
          {list.map((entry) => (
            <option key={entry.id} value={entry.id}>
              {entry.name}
            </option>
          ))}
        </SelectControl>
        <button
          type="button"
          disabled={!prefs.value}
          onClick={() => edit({ id: crypto.randomUUID(), name: "", projects: [] })}
        >
          {t("projects.plan.create")}
        </button>
        {current && (
          <>
            <button type="button" onClick={() => edit(current)}>
              {t("projects.work.edit")}
            </button>
            <button
              type="button"
              disabled={prefs.busy}
              onClick={async () => {
                if (!confirm) {
                  setConfirm(true);
                  return;
                }
                if (await prefs.save({ ...prefs.value, portfolios: list.filter((item) => item !== current) })) {
                  choose("");
                  setConfirm(false);
                  edit(undefined);
                }
              }}
            >
              {t(confirm ? "projects.work.confirm" : "projects.work.delete")}
            </button>
          </>
        )}
      </div>
      {loaded?.ids === ids && loaded.partial && (
        <p>
          <output>{t("projects.summary.unavailable")}</output>
        </p>
      )}
      {prefs.error && <p role="alert">{prefs.error}</p>}
      {editing && (
        <ChooseProjects
          key={editing.id}
          initial={editing}
          close={() => edit(undefined)}
          busy={prefs.busy}
          save={async (next) => {
            if (await prefs.save({ ...prefs.value, portfolios: [...list.filter((p) => p.id !== next.id), next] })) {
              choose(next.id);
              edit(undefined);
            }
          }}
        />
      )}
      {!!goals?.length && !editing && (
        <details className="pr-inspect" key={ids}>
          <summary>
            {t("projects.pulse.workload")} · {t("projects.pulse.details")} ({displayNumber(goals.length)})
          </summary>
          <WorkReview projects={goals} />
        </details>
      )}
      {!goals ? (
        <LoadingBar label={t("projects.loading")} />
      ) : (
        <div className="pd-grid">
          {goals.map((goal) => (
            <Summary
              clock={clock}
              key={goal.id}
              goal={goal}
              follows={current ? undefined : follows.filter((f) => f.projectId === goal.id)}
            />
          ))}
          {!goals.length && !editing && <p>{t("projects.updates.empty")}</p>}
        </div>
      )}
      {projects.length > 12 && (
        <div className="prj-actions">
          <button type="button" disabled={!offset} onClick={() => setPage(offset / 12 - 1)}>
            {t("projects.graph.previous")}
          </button>
          <span>
            {displayNumber(offset + 1)}–{displayNumber(Math.min(projects.length, offset + 12))} /{" "}
            {displayNumber(projects.length)}
          </span>
          <button type="button" disabled={offset + 12 >= projects.length} onClick={() => setPage(offset / 12 + 1)}>
            {t("projects.graph.next")}
          </button>
        </div>
      )}
    </section>
  );
}

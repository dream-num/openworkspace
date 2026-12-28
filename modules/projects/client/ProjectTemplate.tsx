import { useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { errorText } from "@open-workspace/client-core/shell";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import type { ProjectPlan, ProjectRecord } from "@open-workspace/core/projects";
import { addDays, daysBetween, isPlainDate } from "@open-workspace/intl/time";
import { useEffect, useState } from "react";
import { projectApi } from "./project-api";
import { useDay } from "./use-day";

// References and saved filter values belong to the source project, even when a viewer can read them.
export function templateFor(plan: ProjectPlan, end: string): ProjectPlan {
  const last = plan.milestones
    .map((mark) => mark.date)
    .sort()
    .at(-1);
  const delta = last && isPlainDate(end) ? daysBetween(last, end) : 0;
  const milestones = plan.milestones.map((mark) => ({
    id: mark.id,
    title: mark.title,
    done: false,
    date: addDays(mark.date, delta),
    taskIds: [],
  }));
  const work = plan.work;
  if (!work) return { milestones, dependencies: [] };
  return {
    milestones,
    dependencies: [],
    work: {
      stages: work.stages,
      defaultView: work.defaultView,
      rows: [],
      fields: work.fields.map(({ defaults: _defaults, required: _required, ...field }) => field),
      views: work.views.map((view) => ({ ...view, filters: [], query: "", hidden: [] })),
    },
  };
}

type Props = {
  selected?: ProjectRecord;
  select(project?: ProjectRecord): void;
  end: string;
  shift(value: string): void;
  pending(value: boolean): void;
};
export function ProjectTemplate({ selected, select, end, shift, pending }: Props) {
  const t = useT();
  const day = useDay();
  const [source, setSource] = useState(selected?.id ?? "");
  const [expanded, expand] = useState(false);
  const [query, search] = useState("");
  const [choices, set] = useState<{ id: string; title: string }[]>();
  const [error, fail] = useState("");
  useEffect(() => {
    if (!expanded) return;
    let current = true;
    const timer = setTimeout(() => {
      void projectApi.listCards({ state: "active", scope: "all", query: query.trim() || undefined, limit: 50 }).then(
        (result) => {
          if (current) set(result.cards);
        },
        (reason) => {
          if (current) fail(errorText(reason));
        },
      );
    }, 150);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [expanded, query]);
  useEffect(() => {
    if (!source) return;
    let current = true;
    void projectApi.getGoal(source).then(
      (goal) => {
        if (!current) return;
        select(goal);
        pending(false);
      },
      (reason) => {
        if (!current) return;
        fail(errorText(reason));
        pending(false);
        setSource("");
      },
    );
    return () => {
      current = false;
    };
  }, [source, select, pending]);
  const preview = selected?.plan && templateFor(selected.plan, end);
  return (
    <details className="pr-template" open={expanded} onToggle={(e) => expand(e.currentTarget.open)}>
      <summary>
        {t("projects.pulse.structure")}
        {selected && <> · {selected.title}</>}
      </summary>
      {expanded && (
        <div className="pw-stack">
          <small>{t("projects.pulse.structureHelp")}</small>
          <input
            type="search"
            value={query}
            onChange={(e) => search(e.target.value)}
            aria-label={t("projects.pulse.search")}
            placeholder={t("projects.search")}
          />
          <SelectControl
            aria-label={t("projects.pulse.select")}
            value={source}
            onChange={(e) => {
              select(undefined);
              pending(!!e.target.value);
              setSource(e.target.value);
              fail("");
            }}
          >
            <option value="">{t("projects.pulse.blank")}</option>
            {selected && !choices?.some((p) => p.id === selected.id) && (
              <option value={selected.id}>{selected.title}</option>
            )}
            {choices?.map((row) => (
              <option key={row.id} value={row.id}>
                {row.title}
              </option>
            ))}
          </SelectControl>
          {error && <small role="alert">{error}</small>}
          {source && !selected && <LoadingBar label={t("projects.loading")} />}
          {selected && !preview?.work && !preview?.milestones.length && <small>{t("projects.pulse.noPlan")}</small>}
          {preview?.work && (
            <div className="pr-template-info">
              {t("projects.work.fields")} · {displayNumber(preview.work.fields.length)}
              {" / "}
              {t("projects.work.views")} · {displayNumber(preview.work.views.length)}
              <div>
                {preview.work.stages.map((stage) => (
                  <span key={stage.id}>
                    <span className="pw-dot" data-tone={stage.color} />
                    {stage.name}
                  </span>
                ))}
              </div>
            </div>
          )}
          {!!preview?.milestones.length && (
            <>
              <label>
                {t("projects.pulse.relative")}
                <LocalDateField type="date" value={end} onChange={(e) => shift(e.target.value)} />
              </label>
              {preview.milestones.map((mark) => (
                <div className="prj-bar" key={mark.id}>
                  <bdi>{mark.title}</bdi>
                  <time dateTime={mark.date}>{day(mark.date)}</time>
                </div>
              ))}
            </>
          )}
        </div>
      )}
    </details>
  );
}

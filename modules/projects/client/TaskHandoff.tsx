import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText } from "@open-workspace/client-core/shell";
import { Check, Copy } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { PROJECT_CAPABILITIES } from "@open-workspace/core/projects";
import type { HandoffCheck, ProjectWorkResult, ProjectRecord } from "@open-workspace/core/projects";
import { createTimeService, icalendarDstPolicy } from "@open-workspace/intl/time";
import { useEffect, useState } from "react";
import type { ProjectItem } from "./project-sources";
import type { Work } from "./use-work";

export function taskUrl(goalId: string, taskId: string) {
  const href = "#/projects/p/" + encodeURIComponent(goalId) + "?section=progress&task=" + encodeURIComponent(taskId);
  return new URL(href, location.href).href;
}

export function TaskLink({ goalId, taskId }: { goalId: string; taskId: string }) {
  const t = useT();
  const [copied, set] = useState(false);
  const [error, fail] = useState("");
  return (
    <>
      <button
        type="button"
        onClick={() =>
          void navigator.clipboard.writeText(taskUrl(goalId, taskId)).then(
            () => {
              fail("");
              set(true);
            },
            (reason) => fail(errorText(reason)),
          )
        }
      >
        {copied ? <Check size={16} /> : <Copy size={16} />}
        {t(copied ? "projects.pulse.copied" : "projects.work.link")}
      </button>
      {error && <small role="alert">{error}</small>}
    </>
  );
}

const reasons = {
  path: "path",
  fields: "fieldsNeeded",
  file: "fileNeeded",
  approval: "approvalNeeded",
  dependencies: "dependenciesNeeded",
  version: "versionNeeded",
  restricted: "restricted",
};

export function TaskHandoff({ w, item }: { w: Work; item: ProjectItem }) {
  const t = useT();
  const [choice, select] = useState("");
  const [loaded, set] = useState<{ key: string; result: HandoffCheck }>();
  const [error, fail] = useState("");
  const [attempt, retry] = useState(0);
  const current = w.model.values(item, "stage")[0];
  const gates = w.work.gates?.filter((rule) => !rule.taskId || rule.taskId === item.id) ?? [];
  const stages = w.work.stages.filter((s) => s.id !== current && gates.some((rule) => rule.stage === s.id));
  const stage = stages.find((s) => s.id === choice)?.id ?? stages[0]?.id;
  const key = JSON.stringify([w.goal.id, item.id, stage, w.current.version, attempt]);
  const result = loaded?.key === key ? loaded.result : undefined;
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!stage) return;
        fail("");
        const controller = new AbortController();
        void callCapability<HandoffCheck>(
          PROJECT_CAPABILITIES.workCheck,
          {
            projectId: w.goal.id,
            taskId: item.id,
            stage,
          },
          { signal: controller.signal },
        ).then(
          (check) => {
            if (!controller.signal.aborted) set({ key, result: check });
          },
          (reason) => {
            if (!controller.signal.aborted) fail(errorText(reason));
          },
        );
        return () => controller.abort();
      }),
    [key, stage, w.goal.id, item.id],
  );
  if (!stage) return null;
  const fieldIds = new Set(result?.fields);
  const approvals = new Set<string>();
  for (const gate of gates.filter((g) => g.stage === stage)) {
    if (gate.field && result?.reasons.includes("file")) fieldIds.add(gate.field);
    if (gate.approval && gate.approval !== "unavailable") approvals.add(gate.approval);
  }
  return (
    <div className="pr-check">
      <div className="prj-bar">
        <strong>{t("projects.work.check")}</strong>
        {stages.length === 1 ? (
          <span className="pw-inline">
            <span className="pw-dot" data-tone={stages[0].color} />
            {stages[0].name}
          </span>
        ) : (
          <SelectControl value={stage} aria-label={t("projects.work.check")} onChange={(e) => select(e.target.value)}>
            {stages.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name}
              </option>
            ))}
          </SelectControl>
        )}
      </div>
      {error ? (
        <small role="alert">{error}</small>
      ) : !result ? (
        <LoadingBar label={t("projects.loading")} />
      ) : (
        <>
          {result.owner && <PersonChip id={result.owner} name={w.model.people.get(result.owner)} size={20} />}
          {result.reasons.map((reason) => (
            <div key={reason}>
              {w.label(reasons[reason])}
              {(reason === "fields" || reason === "file") && !!fieldIds.size && (
                <strong> {Array.from(fieldIds, (id) => w.model.names.get(id)).join(" · ")}</strong>
              )}
            </div>
          ))}
          {result.blocking.map((id) => (
            <a key={id} href={"#/tasks/item/" + encodeURIComponent(id)}>
              {w.goal.bindings.find((b) => b.resource.id === id)?.title}
            </a>
          ))}
          {[...approvals].map((id) => (
            <a key={id} href={"#/approvals/" + encodeURIComponent(id)}>
              {w.goal.bindings.find((b) => b.resource.id === id)?.title || t("projects.nav.approvals")}
            </a>
          ))}
          {!result.reasons.length && (
            <div className="pw-inline">
              <Check size={16} />
              {t("projects.work.moveReady")}
              {w.canEdit && (
                <button type="button" disabled={w.busy} onClick={() => void w.change([item.id], "stage", [stage])}>
                  {t("projects.work.move")}
                </button>
              )}
            </div>
          )}
        </>
      )}
      {(error || !!result?.reasons.length) && (
        <button type="button" className="text-button" onClick={() => retry((n) => n + 1)}>
          {t("workspace.tryAgain")}
        </button>
      )}
    </div>
  );
}

export function DependencyPreview({
  goal,
  taskId,
  end,
  zone,
}: {
  goal: ProjectRecord;
  taskId: string;
  end: string;
  zone: string;
}) {
  const t = useT(),
    locale = useLocale();
  const [expanded, expand] = useState(false);
  const [offset, page] = useState(0);
  const [result, set] = useState<ProjectWorkResult>();
  const [error, fail] = useState("");
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!expanded) return;
        const controller = new AbortController();
        set(undefined);
        fail("");
        const timer = setTimeout(() => {
          async function run() {
            const finishAt = end ? createTimeService().toInstant(end, zone, icalendarDstPolicy).instant : undefined;
            return callCapability<ProjectWorkResult>(
              PROJECT_CAPABILITIES.workQuery,
              {
                projectIds: [goal.id],
                downstreamOf: taskId,
                finishAt,
                offset,
                limit: 6,
              },
              { signal: controller.signal },
            );
          }
          void run().then(
            (value) => {
              if (!controller.signal.aborted) set(value);
            },
            (reason) => {
              if (!controller.signal.aborted) fail(errorText(reason));
            },
          );
        }, 140);
        return () => {
          clearTimeout(timer);
          controller.abort();
        };
      }),
    [taskId, expanded, offset, goal.id, goal.version, end, zone],
  );
  if (!goal.plan?.dependencies.some((edge) => edge.before === taskId)) return null;
  const milestones = new Map(goal.plan.milestones.map((mark) => [mark.id, mark.title]));
  return (
    <details className="pr-impact" open={expanded} onToggle={(event) => expand(event.currentTarget.open)}>
      <summary>
        {t("projects.pulse.downstream")} · {t("projects.work.preview")}
        {result && " (" + displayNumber(result.total) + ")"}
      </summary>
      {error ? (
        <small role="alert">{error}</small>
      ) : !result ? (
        <LoadingBar label={t("projects.loading")} />
      ) : (
        <>
          {!result.total && <small>{t("projects.pulse.empty")}</small>}
          {result.items.map((row) => (
            <div key={row.taskId}>
              <strong>{row.title}</strong>
              <span>
                {row.projectedEnd
                  ? t("projects.plan.estimate", {
                      date: displayDate(Date.parse(row.projectedEnd), locale, {
                        month: "short",
                        day: "numeric",
                        hour: "numeric",
                        minute: "2-digit",
                        timeZoneName: "short",
                      }),
                    })
                  : t("projects.plan.noBlock")}
              </span>
              {!!row.milestones?.length && (
                <span>
                  {t("projects.plan.milestones")} · {row.milestones.map((id) => milestones.get(id)).join(" · ")}
                </span>
              )}
            </div>
          ))}
          {(offset > 0 || result.total > 6) && (
            <div className="pw-inline">
              <button type="button" disabled={offset === 0} onClick={() => page(offset - 6)}>
                {t("projects.graph.previous")}
              </button>
              <button type="button" disabled={offset + 6 >= result.total} onClick={() => page(offset + 6)}>
                {t("projects.graph.next")}
              </button>
            </div>
          )}
        </>
      )}
    </details>
  );
}

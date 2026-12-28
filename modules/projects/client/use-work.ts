import { useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { errorText } from "@open-workspace/client-core/shell";
import { useInputsChanged } from "@open-workspace/client-core/ui/lifecycle";
import { defaultProjectWork, isWorkNumber, PROJECT_CAPABILITIES } from "@open-workspace/core/projects";
import type {
  ProjectCellChange,
  ProjectRecord,
  ProjectWork,
  WorkLayout,
  WorkView,
} from "@open-workspace/core/projects";
import { createTimeService } from "@open-workspace/intl/time";
import { useEffect, useMemo, useRef, useState } from "react";
import { projectApi } from "./project-api";
import { createProjectTask, task } from "./project-sources";
import type { ProjectItem, Task } from "./project-sources";
import { useCurrentProjectPreferences } from "./use-project-preferences";
import { changeRows, emptyView, workModel, withoutField } from "./work-model";

interface Preferences {
  views: WorkView[];
  defaultView?: string;
}

export function initialWork(t: ReturnType<typeof useT>): ProjectWork {
  return defaultProjectWork({
    planned: t("projects.work.planned"),
    active: t("projects.work.active"),
    review: t("projects.work.review"),
    ready: t("projects.work.ready"),
  });
}

export function useWork(
  goal: ProjectRecord,
  tasks: ProjectItem[],
  initial: WorkLayout | undefined,
  reload: () => void,
  saved: (item: ProjectItem) => void,
) {
  const t = useT(),
    locale = useLocale();
  const session = useSession();
  const me = session?.principal?.user.id;
  const label = (id: string) => t(`projects.work.${id}`);
  const remote = useCurrentProjectPreferences();
  const local: Preferences = { views: remote.value?.views ?? [], defaultView: remote.value?.defaultView };
  const [latest, setLatest] = useState<ProjectRecord>();
  const current = latest && latest.version > goal.version ? latest : goal;
  const work = useMemo(() => current.plan?.work ?? initialWork(t), [current, t]);
  const today = createTimeService().today(displayTimeZone());
  const model = useMemo(
    () =>
      workModel(
        current,
        work,
        tasks,
        (id) => (id === "createdAt" ? t("workspace.created") : t(`projects.work.${id}`)),
        locale,
        me,
        today,
      ),
    [current, work, tasks, t, locale, me, today],
  );
  const views = [...local.views, ...work.views];
  // The account may become available after the project on a cold navigation.
  const [custom, setView] = useState<WorkView>();
  const preferred =
    local.views.find((v) => v.id === local.defaultView) ?? work.views.find((v) => v.id === work.defaultView);
  const draft = useMemo(
    () => custom ?? (initial && initial !== preferred?.layout ? emptyView(initial) : (preferred ?? emptyView("list"))),
    [custom, initial, preferred],
  );
  const view = useMemo(() => {
    let result = draft;
    for (const { field } of [...draft.columns, ...draft.filters, ...draft.sorts, { field: draft.group }]) {
      if (field && !model.names.has(field)) result = withoutField(result, field);
    }
    return result;
  }, [model, draft]);
  const group = view.group || (view.layout === "board" ? "stage" : "");
  const update = (patch: Partial<WorkView>) => setView({ ...view, ...patch });
  const [undo, setUndo] = useState<{ work: ProjectWork; version: number }>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const [selected, select] = useState<string[]>([]);
  const [collapsed, collapse] = useState<string[]>([]);
  const canEdit = !!goal.canEdit && goal.state === "active";
  if (useInputsChanged(view.id, group, view.layout, view.scope, view.query, view.filters)) {
    select([]);
    collapse([]);
  }
  useEffect(() => {
    if (!undo) return;
    const timer = window.setTimeout(() => setUndo(undefined), 9000);
    return () => window.clearTimeout(timer);
  }, [undo]);
  async function run(action: () => Promise<void>) {
    if (running.current) return false;
    running.current = true;
    setBusy(true);
    setError("");
    try {
      await action();
      return true;
    } catch (reason) {
      setError(errorText(reason));
      reload();
      return false;
    } finally {
      running.current = false;
      setBusy(false);
    }
  }
  async function persist(next: ProjectWork, base = current, reversible = true) {
    const result = await projectApi.updateGoal({ projectId: goal.id, expectedVersion: base.version, work: next });
    setLatest(result);
    setUndo(reversible ? { version: result.version, work } : undefined);
    reload();
  }
  const write = (next: ProjectWork) => run(() => persist(next));
  async function personal(next: Preferences) {
    if (!remote.value) {
      setError(remote.error || t("projects.loading"));
      return false;
    }
    return remote.save({ ...remote.value, ...next });
  }
  const ordered = model.sorted(tasks, emptyView("list")).map((item) => item.id);
  async function patch(item: ProjectItem, changes: { projectAssignee?: string; title?: string; due?: string | null }) {
    // Moving a deadline to a different day keeps the original local time, including across DST.
    const due =
      changes.due && item.dueAt && item.dueZone
        ? {
            due: changes.due + createTimeService().toLocal(item.dueAt, item.dueZone).slice(10),
            dueTimeZone: item.dueZone,
          }
        : undefined;
    const result = await callCapability<Task>("todos.item.update", {
      item: item.id,
      expectedVersion: item.version,
      ...changes,
      ...due,
    });
    saved(task(result));
    return task(result);
  }
  const edit = (item: ProjectItem, changes: Parameters<typeof patch>[1]) =>
    run(async () => {
      await patch(item, changes);
      reload();
    });
  async function changeCells(changes: ProjectCellChange[]) {
    const rows = new Map(work.rows.map((row) => [row.taskId, row]));
    const checked = changes.map((change) => {
      const { taskId, field, values } = change;
      const row = rows.get(taskId) ?? { taskId, values: [] };
      const previous =
        field === "stage" || field === "priority"
          ? row[field]
            ? [row[field]]
            : []
          : (row.values.find((cell) => cell.fieldId === field)?.values ?? []);
      const next = changeRows({ ...work, rows: [row] }, [taskId], [taskId], field, values);
      rows.set(taskId, next.rows[0]);
      return { ...change, previous };
    });
    if (!current.plan?.work) {
      await persist({ ...work, rows: [...rows.values()] });
      return;
    }
    const result = await callCapability<{ version: number }>(PROJECT_CAPABILITIES.workChange, {
      projectId: goal.id,
      expectedVersion: current.version,
      changes: checked,
    });
    // A merged edit must never make Undo replace an intervening change.
    if (result.version === current.version + 1) {
      setLatest({
        ...current,
        version: result.version,
        plan: { ...current.plan, work: { ...work, rows: [...rows.values()] } },
      });
      setUndo({ work, version: result.version });
    } else setUndo(undefined);
    reload();
  }
  function change(ids: string[], field: string, values: string[], before?: string | null) {
    return run(async () => {
      if (field === "owner") {
        const item = tasks.find((task) => task.id === ids[0]);
        if (!item || !values[0] || ids.length !== 1 || !goal.scheduleId || item.projectList !== goal.scheduleId)
          throw new Error(label("sharedOnly"));
        if (item.assigneeId !== values[0]) {
          await patch(item, { projectAssignee: values[0] });
          setUndo(undefined);
          reload();
          return;
        }
        if (before === undefined) return;
      }
      if (before === undefined && ids.length <= 500)
        await changeCells(ids.map((taskId) => ({ taskId, field, values })));
      else await persist(changeRows(work, ordered, ids, field, values, before));
    });
  }
  function paste(targets: ProjectItem[], fields: string[], text: string) {
    const lines =
      model.fields.get(fields[0])?.kind === "longText" && !text.includes("\t")
        ? [text]
        : text.replace(/\r?\n$/, "").split(/\r?\n/);
    const changes: ProjectCellChange[] = [];
    function invalid(row: number, column: number) {
      setError(t("projects.work.pasteInvalid", { row: row + 1, column: column + 1 }));
    }
    for (const [index, line] of lines.entries()) {
      const target = targets[index];
      if (!target || target.kind !== "task") return invalid(index, 0);
      for (const [column, raw] of line.split("\t").entries()) {
        const field = fields[column];
        const kind = model.fields.get(field)?.kind;
        if ((!kind && field !== "stage" && field !== "priority") || changes.length >= 500)
          return invalid(index, column);
        if (raw && kind && ["number", "currency", "percent"].includes(kind) && !isWorkNumber(raw, kind))
          return invalid(index, column);
        const cells = !raw
          ? []
          : kind === "range"
            ? raw.split(" – ")
            : kind === "people" || kind === "multiple" || kind === "file"
              ? raw.split(", ")
              : [raw];
        const values: string[] = [];
        const choices = model.options.get(field);
        for (const cell of cells) {
          if (!choices) {
            values.push(cell);
            continue;
          }
          const candidates = choices.filter((option) => option.name === cell || option.id === cell);
          if (candidates.length !== 1) return invalid(index, column);
          values.push(candidates[0].id);
        }
        changes.push({ taskId: target.id, field, values });
      }
    }
    void run(() => changeCells(changes));
  }
  function create(title: string, destination: string, before?: string) {
    let created = false;
    return run(async () => {
      if (!goal.scheduleId) throw new Error(label("sharedOnly"));
      const item = await createProjectTask(title, goal.scheduleId, group === "owner" ? destination : "", false);
      created = true;
      try {
        if (
          before ||
          (destination && group !== "owner") ||
          (group !== "owner" && model.fields.get(group)?.defaults?.length)
        ) {
          const fresh = await projectApi.getGoal(goal.id, displayTimeZone());
          const base = fresh.plan?.work ?? work;
          // A second quick entry can arrive before the previous task has appeared in the schedule.
          const ids = [...new Set([...ordered, ...base.rows.map((row) => row.taskId), item.id])];
          await persist(
            changeRows(base, ids, [item.id], group, destination ? [destination] : [], before),
            fresh,
            false,
          );
        } else reload();
      } catch (reason) {
        throw new Error(label("created") + " " + errorText(reason));
      }
    }).then(() => created);
  }
  const respond = (item: ProjectItem, accept: boolean) =>
    run(async () => {
      const result = accept
        ? await callCapability<Task>("todos.item.confirm", { item: item.id, expectedVersion: item.version })
        : await callCapability<Task>("todos.item.dismiss", { item: item.id });
      saved(task(result));
      reload();
    });
  const complete = (item: ProjectItem) =>
    run(async () => {
      if (item.status === "done") saved(task(await callCapability<Task>("todos.item.reopen", { item: item.id })));
      else
        saved(
          task((await callCapability<{ item: Task }>("todos.item.complete", { item: item.id, steps: "leave" })).item),
        );
      reload();
    });
  return {
    goal,
    current,
    work,
    model,
    view,
    group,
    views,
    local,
    label,
    busy: busy || remote.busy,
    canEdit,
    error: error || remote.error,
    setError,
    selected,
    select,
    collapsed,
    collapse,
    update,
    setView,
    write,
    personal,
    change,
    edit,
    create,
    paste,
    complete,
    respond,
    reload,
    me,
    undo: undo?.version === current.version ? () => run(() => persist(undo.work, current, false)) : undefined,
  };
}
export type Work = ReturnType<typeof useWork>;

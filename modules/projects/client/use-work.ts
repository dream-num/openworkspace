import { useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { errorText } from "@open-workspace/client-core/shell";
import type { GridMemory } from "@open-workspace/client-core/ui/DataGrid";
import { useInputsChanged } from "@open-workspace/client-core/ui/lifecycle";
import {
  defaultProjectWork,
  maxWorkGroupLevels,
  PROJECT_CAPABILITIES,
  storedWorkValues,
} from "@open-workspace/core/projects";
import type {
  ProjectCellChange,
  ProjectRecord,
  ProjectWork,
  WorkLayout,
  WorkView,
} from "@open-workspace/core/projects";
import { createTimeService } from "@open-workspace/intl/time";
import { useMemo, useRef, useState } from "react";
import { projectApi } from "./project-api";
import { createProjectTask, task } from "./project-sources";
import type { ProjectItem, Task } from "./project-sources";
import { useCurrentProjectPreferences } from "./use-project-preferences";
import { parseCell, parseGrid, validInput, writableCell } from "./work-grid";
import type { GridArea } from "./work-grid";
import type { GroupPath } from "./work-groups";
import { changeRows, emptyView, groupFields, grouping, workModel, withoutField } from "./work-model";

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

function positionKey(view: WorkView, key: string, levels: string[], slice?: string) {
  return JSON.stringify([key, view.scope, view.query, levels, slice, view.filters, view.sorts, view.any, view.hidden]);
}

function useWorkModel(
  current: ProjectRecord,
  work: ProjectWork,
  tasks: ProjectItem[],
  draft: WorkView,
  me: string | undefined,
  today: string,
) {
  const t = useT(),
    locale = useLocale();
  const { columnNames } = draft;
  const model = useMemo(
    () =>
      workModel(
        current,
        work,
        tasks,
        (id) => {
          if (id === "createdAt") return t("workspace.created");
          if (id === "due") return t("projects.plan.dates");
          return t(`projects.work.${id}`);
        },
        locale,
        me,
        today,
        columnNames,
      ),
    [current, work, tasks, t, locale, me, today, columnNames],
  );
  const view = useMemo(() => {
    let result = draft;
    for (const { field } of [
      ...draft.columns,
      ...(draft.columnNames ?? []),
      ...draft.filters,
      ...draft.sorts,
      ...groupFields(draft).map((field) => ({ field })),
      { field: draft.swimlane },
      { field: draft.sliceBy },
      { field: draft.measure },
      { field: draft.colorBy },
    ]) {
      if (field && !model.names.has(field)) result = withoutField(result, field);
    }
    // Personal views can outlive a field or its old type.
    const fields = groupFields(result);
    const valid = fields
      .filter((field, i) => model.grouped.includes(field) && fields.indexOf(field) === i)
      .slice(0, maxWorkGroupLevels);
    return valid.length === fields.length ? result : { ...result, ...grouping(result, valid) };
  }, [model, draft]);

  return { model, view };
}

export function useWork(
  goal: ProjectRecord,
  tasks: ProjectItem[],
  initial: WorkLayout | undefined,
  reload: () => void,
  saved: (item: ProjectItem) => void,
) {
  const t = useT();
  const session = useSession();
  const me = session?.principal?.user.id;
  const label = (id: string) => t(`projects.work.${id}`);
  const remote = useCurrentProjectPreferences();
  const local: Preferences = { views: remote.value?.views ?? [], defaultView: remote.value?.defaultView };
  const [latest, setLatest] = useState<ProjectRecord>();
  const current = latest && latest.version > goal.version ? latest : goal;
  const work = useMemo(() => current.plan?.work ?? initialWork(t), [current, t]);
  const today = createTimeService().today(displayTimeZone());
  const [filterField, showFilters] = useState<string>();
  const [slice, setSlice] = useState<string>();
  const [drafts, setDrafts] = useState(() => new Map<string, { base: WorkView; value: WorkView }>());
  const [selection, choose] = useState<{ personal?: string }>();
  const [feedback, notify] = useState<{ text: string; taskId?: string }>();
  const linked = new URLSearchParams(location.hash.split("?")[1]).get("view");
  const shared = work.views.find((v) => v.id === linked);
  const preferred =
    local.views.find((v) => v.id === local.defaultView) ?? work.views.find((v) => v.id === work.defaultView);
  const start = useMemo(() => emptyView(initial ?? "list"), [initial]);
  const savedView =
    shared ??
    (selection !== undefined
      ? local.views.find((v) => v.id === selection.personal)
      : initial && initial !== preferred?.layout
        ? undefined
        : preferred);
  const team = !!savedView && work.views.includes(savedView);
  const viewKey = (entry?: WorkView, sharedView = false) => (entry ? (sharedView ? "team:" : "mine:") + entry.id : "");
  const key = viewKey(savedView, team);
  const pending = drafts.get(key);
  const base = savedView ?? start;
  const draft = pending?.value ?? base;
  const stale = !!pending && JSON.stringify(pending.base) !== JSON.stringify(base);
  const dirty = !!pending;
  function discard() {
    setDrafts((previous) => {
      const next = new Map(previous);
      next.delete(key);
      return next;
    });
    setSlice(undefined);
  }
  function setView(next?: WorkView, sharedView = false) {
    const params = new URLSearchParams(location.hash.split("?")[1]);
    if (next && sharedView) params.set("view", next.id);
    else params.delete("view");
    history.replaceState(history.state, "", location.hash.split("?")[0] + (params.size ? "?" + params : ""));
    // replaceState does not emit a navigation event when switching between team views.
    choose({ personal: !sharedView ? next?.id : undefined });
    setSlice(undefined);
    showFilters(undefined);
    notify(undefined);
    setError("");
  }
  const { model, view } = useWorkModel(current, work, tasks, draft, me, today);
  const group = view.group || (view.layout === "board" ? "stage" : "");
  const levels = groupFields(view);
  function setGroups(fields: string[]) {
    update({
      ...grouping(view, fields),
      ...(!view.group && fields.length && view.layout === "list" && !view.aggregate && { aggregate: "completion" }),
      ...(!fields.length && !base.aggregate && view.aggregate === "completion" && { aggregate: undefined }),
    });
  }
  function update(patch: Partial<WorkView>) {
    const next = { ...view, ...patch };
    if (next.sliceBy !== view.sliceBy) setSlice(undefined);
    if (next.swimlane === (next.group || "stage")) next.swimlane = undefined;
    setDrafts((previous) => {
      const result = new Map(previous);
      if (JSON.stringify(next) === JSON.stringify(base)) result.delete(key);
      else result.set(key, { value: next, base: pending?.base ?? base });
      return result;
    });
  }
  // A history entry is valid only for the exact project revision that produced it.
  const [edits, setEdits] = useState<{ past: ProjectWork[]; future: ProjectWork[]; version: number }>();
  const active = edits?.version === current.version ? edits : undefined;
  function remember(version: number) {
    setEdits({ version, past: [...(active?.past.slice(-9) ?? []), work], future: [] });
  }
  function restore(direction: "past" | "future") {
    const target = active?.[direction].at(-1);
    if (!active || !target) return;
    return () =>
      run(async () => {
        const version = await persist(target, current, false);
        setEdits({
          version,
          past: direction === "past" ? active.past.slice(0, -1) : [...active.past, work],
          future: direction === "future" ? active.future.slice(0, -1) : [...active.future, work],
        });
      });
  }
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const [selected, select] = useState<string[]>([]);
  const [positions] = useState<GridMemory>(() => new Map());
  const [folds, setFolds] = useState(() => new Map<string, string[]>());
  // A temporary search should not destroy the user's outline.
  const outlineKey = JSON.stringify([key, view.layout, levels, group, !!view.query.trim()]);
  const collapsed = folds.get(outlineKey) ?? [];
  function collapse(keys: string[]) {
    setFolds((old) => new Map(old).set(outlineKey, keys));
    if (keys.length > collapsed.length) select([]);
  }
  const viewportKey = positionKey(view, key, levels, slice);
  const canEdit = !!goal.canEdit && goal.state === "active";
  if (useInputsChanged(viewportKey, view.layout, group)) select([]);
  if (useInputsChanged(key)) setSlice(undefined);
  async function run(action: () => Promise<void>) {
    if (running.current) {
      setError(t("projects.plan.saving"));
      return false;
    }
    running.current = true;
    setBusy(true);
    notify(undefined);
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
    if (reversible) remember(result.version);
    else setEdits(undefined);
    reload();
    return result.version;
  }
  const write = (next: ProjectWork) =>
    run(async () => {
      await persist(next);
    });
  const saveTeam = (next: ProjectWork) =>
    run(async () => {
      await persist(next, current, false);
    });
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
  const schedule = (item: ProjectItem, start: string, end: string, timeZone: string) =>
    run(async () => {
      const result = await callCapability<Task>(start ? "todos.item.schedule" : "todos.item.unschedule", {
        item: item.id,
        expectedVersion: item.version,
        ...(start && { start, end, timeZone }),
      });
      saved(task(result));
      reload();
    });
  async function changeCells(changes: ProjectCellChange[]) {
    if (!changes.length) return;
    const report = () => {
      if (changes.length > 1)
        notify({
          text: t("projects.work.changedCells", {
            cells: changes.length,
            tasks: new Set(changes.map((c) => c.taskId)).size,
          }),
        });
    };
    const rows = new Map(work.rows.map((row) => [row.taskId, row]));
    const checked = changes.map((change) => {
      const { taskId, field, values } = change;
      const row = rows.get(taskId) ?? { taskId, values: [] };
      const previous = storedWorkValues(row, field);
      const next = changeRows({ ...work, rows: [row] }, [taskId], [taskId], field, values);
      rows.set(taskId, next.rows[0]);
      return { ...change, previous };
    });
    if (!current.plan?.work) {
      await persist({ ...work, rows: [...rows.values()] });
      report();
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
      remember(result.version);
    } else setEdits(undefined);
    report();
    reload();
  }
  function change(ids: string[], field: string, values: string[], before?: string | null, lane?: string) {
    return run(async () => {
      if (lane !== undefined && view.swimlane) {
        const moved = changeRows(work, ordered, ids, field, values, before);
        const next = changeRows(
          moved,
          moved.rows.map((row) => row.taskId),
          ids,
          view.swimlane,
          lane ? [lane] : [],
        );
        await persist(next);
        return;
      }
      if (field === "owner") {
        const item = tasks.find((task) => task.id === ids[0]);
        if (!item || !values[0] || ids.length !== 1 || !goal.scheduleId || item.projectList !== goal.scheduleId)
          throw new Error(label("sharedOnly"));
        if (item.assigneeId !== values[0]) {
          await patch(item, { projectAssignee: values[0] });
          setEdits(undefined);
          reload();
          return;
        }
        if (before === undefined) return;
      }
      if (before === undefined && ids.length <= 500)
        await changeCells(ids.map((taskId) => ({ taskId, field, values })));
      else {
        await persist(changeRows(work, ordered, ids, field, values, before));
        if (ids.length > 1) notify({ text: t("projects.work.changedCells", { cells: ids.length, tasks: ids.length }) });
      }
    });
  }
  function move(ids: string[], path: GroupPath, before: string | null | undefined) {
    const parent = path.find(([field]) => field === "parentTask");
    if (parent?.[1] && ids.some((id) => !model.canParent(id, parent[1]))) return;
    if (path.length <= 1) {
      const [field, value] = path[0] ?? ["", ""];
      return change(ids, field, value ? [value] : [], before);
    }
    const byId = new Map(tasks.map((item) => [item.id, item]));
    if (ids.some((id) => !byId.has(id))) return;
    const changes = path.filter(([field, value]) =>
      ids.some((id) => (model.values(byId.get(id)!, field)[0] ?? "") !== value),
    );
    // A Tasks reassignment cannot be committed atomically with project fields.
    if (changes.some(([field]) => field === "owner")) {
      if (changes.length > 1) return setError(label("reassignFirst"));
      return change(ids, "owner", [changes[0][1]], before);
    }
    if (before === undefined && !changes.length) return;
    let next = changeRows(work, ordered, ids, "", [], before);
    for (const [field, value] of changes) {
      next = changeRows(
        next,
        next.rows.map((row) => row.taskId),
        ids,
        field,
        value ? [value] : [],
      );
    }
    return write(next);
  }
  function paste(targets: ProjectItem[], fields: string[], text: string, areas: GridArea[], groups: readonly number[]) {
    const grid = parseGrid(text);
    if (!grid) return setError(label("rangeLimit"));
    const size = grid[0].length;
    const uneven = grid.findIndex((row) => row.length !== size);
    if (uneven >= 0) {
      return setError(
        t("projects.work.pasteInvalid", { row: uneven + 1, column: Math.min(size, grid[uneven].length) + 1 }),
      );
    }
    const changes: ProjectCellChange[] = [];
    const seen = new Set<string>();
    for (const { top, bottom, left, right } of areas) {
      const height = Math.max(grid.length, bottom - top + 1);
      const width = Math.max(size, right - left + 1);
      if (changes.length + height * width > 500) return setError(label("rangeLimit"));
      if (top + height <= targets.length && groups[top] !== groups[top + height - 1])
        return setError(label("groupBoundary"));
      if (height % grid.length || width % size) return setError(label("pasteError"));
      for (let row = 0; row < height; row++) {
        const target = targets[top + row];
        for (let col = 0; col < width; col++) {
          const key = fields[left + col];
          const field = model.fields.get(key);
          const position = top + row + "-" + (left + col);
          const values = parseCell(grid[row % grid.length][col % size], field, model.options.get(key));
          if (
            !target ||
            target.kind !== "task" ||
            !writableCell(key, field) ||
            !values ||
            seen.has(position) ||
            (key === "parentTask" && values[0] && !model.canParent(target.id, values[0])) ||
            (field?.kind === "relation" && values.includes(target.id))
          ) {
            return setError(t("projects.work.pasteInvalid", { row: row + 1, column: col + 1 }));
          }
          seen.add(position);
          changes.push({ taskId: target.id, field: key, values });
        }
      }
    }
    void run(() => changeCells(changes));
  }
  function defaultsForView() {
    const values = new Map<string, string>();
    // Infer only unambiguous project fields. A filter never assigns, schedules or completes a task.
    if (!view.any || view.filters.length === 1) {
      for (const filter of view.filters) {
        const { field, op, value } = filter;
        if (op !== "is" || !value || view.filters.some((other) => other !== filter && other.field === field)) continue;
        const definition = model.fields.get(field);
        if (!writableCell(field, definition) || field === "parentTask" || definition?.kind === "relation") continue;
        const resolved = model.relative.get(field)?.get(value) ?? value;
        const options = model.options.get(field);
        if (options && !options.some((o) => o.id === resolved)) continue;
        if (definition && !validInput(definition, [resolved])) continue;
        values.set(field, resolved);
      }
    }
    if (view.sliceBy && slice !== undefined && writableCell(view.sliceBy, model.fields.get(view.sliceBy)))
      values.set(view.sliceBy, slice);
    return values;
  }
  async function created(item: ProjectItem, defaults = defaultsForView(), before?: string) {
    const edited = before || defaults.size;
    try {
      if (edited) {
        const fresh = await projectApi.getGoal(goal.id, displayTimeZone());
        const baseWork = fresh.plan?.work ?? work;
        const ids = [...new Set([...ordered, ...baseWork.rows.map((row) => row.taskId), item.id])];
        let next = changeRows(baseWork, ids, [item.id], "", [], before);
        for (const [field, value] of defaults) {
          next = changeRows(
            next,
            next.rows.map((row) => row.taskId),
            [item.id],
            field,
            value ? [value] : [],
          );
        }
        await persist(next, fresh, false);
      } else reload();
      if (
        view.query ||
        view.scope ||
        view.filters.length ||
        slice !== undefined ||
        view.hidden.length ||
        view.layout === "calendar" ||
        view.layout === "gantt"
      ) {
        notify({ text: t("projects.work.addedTask", { title: item.title }), taskId: item.id });
      }
    } catch (reason) {
      reload();
      setError(label("created") + " " + errorText(reason));
      notify({ text: item.title, taskId: item.id });
    }
  }
  function create(title: string, destination: string | GroupPath, before?: string, parent?: string, lane?: string) {
    return run(async () => {
      if (!goal.scheduleId) throw new Error(label("sharedOnly"));
      const defaults = defaultsForView();
      const path = typeof destination === "string" ? [[group, destination]] : destination;
      for (const [field, value] of path) {
        if (field && field !== "state") defaults.set(field, value);
      }
      if (parent) defaults.set("parentTask", parent);
      if (lane !== undefined && view.swimlane) defaults.set(view.swimlane, lane);
      const item = await createProjectTask(title, goal.scheduleId, defaults.get("owner") ?? "", false);
      defaults.delete("owner");
      await created(item, defaults, before);
    });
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
    levels,
    groupLimit:
      levels.length >= maxWorkGroupLevels ? t("projects.work.groupLimit", { count: maxWorkGroupLevels }) : undefined,
    setGroups,
    local,
    label,
    drafts,
    dirty,
    team,
    stale,
    savedView,
    viewKey,
    discard,
    saveTeam,
    created,
    feedback,
    notify,
    tasks,
    busy: busy || remote.busy,
    canEdit,
    error: error || remote.error,
    setError,
    selected,
    select,
    collapsed,
    collapse,
    positions,
    viewportKey,
    update,
    setView,
    write,
    personal,
    change,
    move,
    edit,
    schedule,
    create,
    paste,
    complete,
    respond,
    reload,
    me,
    today,
    filterField,
    showFilters,
    slice,
    setSlice,
    undo: restore("past"),
    redo: restore("future"),
    fill: (changes: ProjectCellChange[]) => run(() => changeCells(changes)),
  };
}
export type Work = ReturnType<typeof useWork>;

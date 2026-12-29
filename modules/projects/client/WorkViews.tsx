import { Autocomplete } from "@base-ui/react/autocomplete";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import {
  ArrowUpDown,
  ListFilter,
  Plus,
  SlidersHorizontal,
  Undo2,
  Redo2,
  Search,
  X,
} from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { computedField, workOperators } from "@open-workspace/core/projects";
import type { WorkView } from "@open-workspace/core/projects";
import { useState } from "react";
import type { ProjectItem } from "./project-sources";
import type { Work } from "./use-work";
import { validInput } from "./work-grid";
import { ValueInput } from "./WorkCells";
import { FieldsDialog } from "./WorkFields";
import { WorkGrouping } from "./WorkGrouping";
import { ViewOptions } from "./WorkOptions";
import { WorkViewTabs } from "./WorkViewTabs";

type Props = { w: Work; close(): void };
function filterOptions(w: Work, field: string) {
  const options = w.model.options.get(field);
  const relative =
    w.model.fields.get(field)?.kind === "cycle"
      ? ["previous", "current", "next"]
      : field === "owner" && w.me
        ? ["me"]
        : [];
  if (!relative.length) return options;
  return [
    ...relative.map((key) => ({ id: "@" + key, name: w.label(key === "me" ? "mine" : key), color: "blue" as const })),
    ...(options ?? []),
  ];
}

// A plain query always searches titles and IDs. Only an explicit selection turns
// the text into a structured condition, including for localized field names.
export function WorkSearch({ w, moveMatch }: { w: Work; moveMatch?: (reverse: boolean) => void }) {
  const t = useT(),
    locale = useLocale();
  const { query, filters } = w.view;
  const [show, set] = useState(false);
  const [expression, preview] = useState<string>();
  const term = (expression ?? query).trim().toLocaleLowerCase(locale);
  const suggestions: { field: string; name: string; choice: string; value: string; color: string }[] = [];
  if (show && term) {
    const colon = term.search(/[:\uFF1A]/);
    const prefix = colon < 0 ? "" : term.slice(0, colon).trim();
    const needle = term.slice(colon + 1).trim();
    for (const [field, name] of w.model.filterable) {
      const key = name.toLocaleLowerCase(locale);
      if (prefix && !key.startsWith(prefix) && !field.startsWith(prefix)) continue;
      const matchName = colon < 0 && key.startsWith(needle);
      for (const option of filterOptions(w, field) ?? []) {
        if (
          !matchName &&
          !option.name.toLocaleLowerCase(locale).includes(needle) &&
          !(needle.startsWith("@") && option.id.startsWith(needle))
        )
          continue;
        if (filters.some((f) => f.field === field && f.value === option.id && f.op === "is")) continue;
        suggestions.push({ field, name, choice: option.name, value: option.id, color: option.color });
        if (suggestions.length === 10) break;
      }
      if (suggestions.length === 10) break;
    }
  }
  return (
    <Autocomplete.Root
      mode="none"
      open={show && !!suggestions.length}
      onOpenChange={(open) => {
        set(open);
        if (!open) preview(undefined);
      }}
      value={expression ?? query}
      onValueChange={(value, details) => {
        if (details.reason === "item-press") {
          const selected = suggestions[Number(value)];
          if (selected)
            w.update({ query: "", filters: [...filters, { field: selected.field, value: selected.value, op: "is" }] });
          preview(undefined);
          set(false);
        } else {
          // Keep the underlying rows visible while choosing a value for a field.
          const prefix = value
            .match(/^([^:\uFF1A]+)[:\uFF1A]/)?.[1]
            .trim()
            .toLocaleLowerCase(locale);
          const fieldQuery =
            prefix &&
            w.model.filterable.some(
              ([field, name]) =>
                (name.toLocaleLowerCase(locale) === prefix || field === prefix) && w.model.options.has(field),
            );
          set(!!value);
          preview(fieldQuery ? value : undefined);
          w.update({ query: fieldQuery ? "" : value });
        }
      }}
    >
      <div className="pt-search">
        <Search size={16} />
        <Autocomplete.Input
          type="search"
          ref={focusOnMount}
          onKeyDown={(event) => {
            if (
              event.key !== "Enter" ||
              event.nativeEvent.isComposing ||
              !query.trim() ||
              !moveMatch ||
              event.currentTarget.getAttribute("aria-activedescendant")
            )
              return;
            event.preventDefault();
            set(false);
            moveMatch(event.shiftKey);
          }}
          aria-label={t("projects.plan.search")}
          placeholder={t("projects.plan.search")}
        />
      </div>
      <Autocomplete.Portal>
        <Autocomplete.Positioner className="ow-ui-menu-positioner" align="start" sideOffset={8} collisionPadding={8}>
          <Autocomplete.Popup className="ow-ui-menu pw-menu pw-suggestions">
            <div className="pw-menu-title">{w.label("addFilter")}</div>
            <Autocomplete.List>
              {suggestions.map(({ field, name, choice, value, color }, index) => (
                <Autocomplete.Item key={field + "/" + value} value={String(index)} className="ow-ui-menu-item">
                  <bdi>{name}</bdi>
                  <span className="pw-dot" data-tone={color} />
                  <bdi>{choice}</bdi>
                </Autocomplete.Item>
              ))}
            </Autocomplete.List>
          </Autocomplete.Popup>
        </Autocomplete.Positioner>
      </Autocomplete.Portal>
    </Autocomplete.Root>
  );
}

type Count = (draft: WorkView) => number;
const noValue = (op: string) => ["empty", "filled", "today", "inWeek"].includes(op);

type Criteria = Pick<WorkView, "scope" | "filters" | "sorts" | "any">;

function CriteriaPopover({
  w,
  count,
  sorting,
  active,
  open,
  setOpen,
}: {
  w: Work;
  count: Count;
  sorting?: boolean;
  active: number;
  open: boolean;
  setOpen(open: boolean): void;
}) {
  const [draft, setDraft] = useState<Criteria>();
  if (!open && draft) setDraft(undefined);
  const Icon = sorting ? ArrowUpDown : ListFilter;
  const title = w.label(sorting ? "sortTool" : "filterTool");
  return (
    <Popover
      className="pw-filter-surface"
      open={open}
      hasUnsavedChanges={!!draft}
      onOpenChange={setOpen}
      triggerClassName={"pw-tool" + (active ? " pw-filter-active" : "")}
      triggerLabel={title}
      trigger={
        <>
          <Icon size={16} />
          <span>{title}</span>
          {!!active && <b>{displayNumber(active)}</b>}
        </>
      }
    >
      {open && (
        <Filters w={w} count={count} sorting={sorting} draft={draft} change={setDraft} close={() => setOpen(false)} />
      )}
    </Popover>
  );
}

function Filters({
  w,
  count,
  sorting,
  draft,
  change,
  close,
}: Props & { count: Count; sorting?: boolean; draft?: Criteria; change(next: Criteria): void }) {
  const t = useT();
  const { view, model, label } = w;
  const [initial] = useState<Criteria>(() => {
    const field = w.filterField;
    const filters =
      field && !view.filters.some((f) => f.field === field)
        ? [...view.filters, { field, op: "is" as const, value: "" }]
        : view.filters;
    return { filters, scope: view.scope, any: view.any, sorts: view.sorts };
  });
  const criteria = draft ?? initial;
  const { filters, sorts, scope, any } = criteria;
  const setFilters = (filters: WorkView["filters"]) => change({ ...criteria, filters });
  const setSorts = (sorts: WorkView["sorts"]) => change({ ...criteria, sorts });
  const choices = model.filterable;
  const patch = (index: number, change: Partial<WorkView["filters"][number]>) =>
    setFilters(filters.map((f, i) => (index === i ? { ...f, ...change } : f)));
  const incomplete = !sorting && filters.some((f) => !noValue(f.op) && !f.value);
  function preset(field: string, value: string, name: string) {
    const existing = filters.find((f) => f.field === field && f.op === "is" && f.value === value);
    return (
      <button
        type="button"
        aria-pressed={!!existing}
        onClick={() =>
          setFilters(existing ? filters.filter((f) => f !== existing) : [...filters, { field, op: "is", value }])
        }
      >
        {name}
      </button>
    );
  }
  return (
    <div className="pw-dialog psect-dialog pw-criteria">
      <div className="pw-criteria-head">
        {sorting ? (
          <>
            <ArrowUpDown size={18} />
            <strong>{label("sort")}</strong>
          </>
        ) : (
          <>
            <ListFilter size={18} />
            <strong>{label("conditions")}</strong>
            <SelectControl
              className="ow-ui-select"
              value={any ? "any" : "all"}
              onChange={(e) => change({ ...criteria, any: e.target.value === "any" })}
              aria-label={label("match")}
            >
              <option value="all">{label("all")}</option>
              <option value="any">{label("any")}</option>
            </SelectControl>
          </>
        )}
        <button type="button" aria-label={t("workspace.close")} onClick={close}>
          <X size={18} />
        </button>
      </div>
      <div className="pw-stack pw-criteria-body">
        {!sorting ? (
          <>
            <label className="pw-scope">
              {t("projects.plan.filter")}
              <SelectControl
                className="ow-ui-select"
                value={scope}
                onChange={(e) => change({ ...criteria, scope: e.target.value })}
              >
                <option value="">{t("projects.plan.all")}</option>
                <option value="open">{t("projects.plan.focus")}</option>
                <option value="task">{t("projects.panel.kind.task")}</option>
                {view.layout !== "board" && <option value="event">{t("projects.panel.kind.event")}</option>}
              </SelectControl>
            </label>
            {filters.map(({ field, op, value }, index) => {
              const definition = model.fields.get(field);
              const options = filterOptions(w, field);
              const date =
                field === "due" ||
                field === "updated" ||
                field === "createdAt" ||
                field === "completedAt" ||
                definition?.kind === "date" ||
                definition?.kind === "range";
              return (
                <div className="pw-filter" data-unary={noValue(op)} key={index}>
                  <SelectControl
                    className="ow-ui-select"
                    aria-label={label("field")}
                    value={field}
                    onChange={(e) => patch(index, { field: e.target.value, op: "is", value: "" })}
                  >
                    {choices.map(([key, name]) => (
                      <option value={key} key={key}>
                        {name}
                      </option>
                    ))}
                  </SelectControl>
                  <SelectControl
                    className="ow-ui-select"
                    aria-label={label("operator")}
                    value={op}
                    onChange={(e) => patch(index, { op: e.target.value as typeof op })}
                  >
                    {workOperators
                      .filter((key) =>
                        ["today", "inWeek"].includes(key)
                          ? date
                          : !options || !["before", "after", "contains"].includes(key),
                      )
                      .map((key) => (
                        <option key={key} value={key}>
                          {label(key)}
                        </option>
                      ))}
                  </SelectControl>
                  {!noValue(op) && (
                    <ValueInput
                      field={
                        date ? { kind: "date", id: field, options: [], name: field } : options ? undefined : definition
                      }
                      value={[value]}
                      options={options}
                      change={(raw) => patch(index, { value: raw[0] ?? "" })}
                      name={label("value")}
                    />
                  )}
                  <button
                    type="button"
                    aria-label={label("removeRule") + " · " + model.names.get(field)}
                    onClick={() => setFilters(filters.filter((_, i) => i !== index))}
                  >
                    <X size={16} />
                  </button>
                </div>
              );
            })}
            <div className="pw-presets pw-inline pw-wrap">
              <button
                type="button"
                onClick={() => setFilters([...filters, { field: "state", op: "is", value: "open" }])}
              >
                <Plus size={16} />
                {label("addFilter")}
              </button>
              {w.me && preset("owner", "@me", label("mine"))}
              {preset("blocked", "yes", label("blocked"))}
            </div>
          </>
        ) : (
          <>
            {!sorts.length && <small>{label(view.layout === "board" ? "laneSort" : "manualSort")}</small>}
            {sorts.map((sort, index) => (
              <div className="pw-filter pw-sort" key={index}>
                <SelectControl
                  className="ow-ui-select"
                  aria-label={label("field")}
                  value={sort.field}
                  onChange={(e) => setSorts(sorts.map((s) => (s === sort ? { ...s, field: e.target.value } : s)))}
                >
                  {choices
                    .filter(([key]) => !sorts.some((s) => s !== sort && s.field === key))
                    .map(([key, name]) => (
                      <option value={key} key={key}>
                        {name}
                      </option>
                    ))}
                </SelectControl>
                <SelectControl
                  className="ow-ui-select"
                  aria-label={label("direction")}
                  value={sort.desc ? "desc" : "asc"}
                  onChange={(e) =>
                    setSorts(sorts.map((s) => (s === sort ? { ...s, desc: e.target.value === "desc" } : s)))
                  }
                >
                  <option value="asc">{label("asc")}</option>
                  <option value="desc">{label("desc")}</option>
                </SelectControl>
                <button
                  type="button"
                  aria-label={label("removeRule") + " · " + model.names.get(sort.field)}
                  onClick={() => setSorts(sorts.filter((s) => s !== sort))}
                >
                  <X size={16} />
                </button>
              </div>
            ))}
            <div className="pw-presets">
              <button
                type="button"
                disabled={sorts.length >= choices.length}
                onClick={() => {
                  const next = choices.find(([key]) => !sorts.some((s) => s.field === key));
                  if (next) setSorts([...sorts, { field: next[0], desc: false }]);
                }}
              >
                <Plus size={16} />
                {label("addSort")}
              </button>
            </div>
          </>
        )}
      </div>
      <div className="pw-criteria-foot">
        <output>
          {label("matches")} <b>{incomplete ? "—" : displayNumber(count({ ...view, ...criteria }))}</b>
        </output>
        <button
          type="button"
          disabled={sorting ? !sorts.length : !filters.length && !scope}
          onClick={() => {
            if (sorting) setSorts([]);
            else change({ ...criteria, filters: [], scope: "", any: false });
          }}
        >
          {label("clear")}
        </button>
        <button
          type="button"
          className="psect-primary"
          disabled={incomplete}
          onClick={() => {
            w.update(sorting ? { sorts } : { any, filters, scope });
            close();
          }}
        >
          {label("apply")}
        </button>
      </div>
    </div>
  );
}

function Batch({ w, items, close }: Props & { items: ProjectItem[] }) {
  const { label, model } = w;
  const t = useT();
  const [id, set] = useState(w.group && !["owner", "state"].includes(w.group) ? w.group : "stage");
  const [values, change] = useState<string[]>([]);
  const [clearing, clear] = useState(false);
  const field = model.fields.get(id);
  const [snapshot] = useState(() => ({ version: w.current.version, ids: items.map((item) => item.id) }));
  const stale =
    snapshot.version !== w.current.version ||
    items.length !== snapshot.ids.length ||
    items.some((item, i) => item.id !== snapshot.ids[i]);
  const ready = clearing ? !field?.required : values.length > 0 && (!field || validInput(field, values));
  return (
    <Dialog
      className="psect-dialog pw-dialog"
      title={label("batch") + " · " + displayNumber(items.length)}
      onClose={close}
    >
      <div className="pw-stack">
        <SelectControl
          className="ow-ui-select"
          aria-label={label("field")}
          value={id}
          onChange={(e) => {
            set(e.target.value);
            change([]);
            clear(false);
          }}
        >
          {[
            "stage",
            "priority",
            "parentTask",
            ...w.work.fields.filter((f) => !computedField(f.kind)).map((f) => f.id),
          ].map((key) => (
            <option key={key} value={key}>
              {model.names.get(key)}
            </option>
          ))}
        </SelectControl>
        <div className="pw-batch-actions">
          <button type="button" aria-pressed={!clearing} onClick={() => clear(false)}>
            {label("value")}
          </button>
          {!field?.required && (
            <button type="button" aria-pressed={clearing} onClick={() => clear(true)}>
              {label("clear")}
            </button>
          )}
        </div>
        {clearing ? (
          <output>{t("projects.work.clearNotice", { field: model.names.get(id) ?? "", count: items.length })}</output>
        ) : (
          <ValueInput
            field={field}
            value={values}
            name={label("value")}
            options={model.options.get(id)}
            change={change}
          />
        )}
        {stale && <small role="alert">{label("unsaved")}</small>}
        {w.error && <small role="alert">{w.error}</small>}
        <div className="dialog-actions pw-foot">
          <button type="button" className="text-button" disabled={w.busy} onClick={close}>
            {label("cancel")}
          </button>
          <button
            type="button"
            className="psect-primary"
            disabled={w.busy || !items.length || !ready || stale}
            onClick={async () => {
              if (
                await w.change(
                  items.map((i) => i.id),
                  id,
                  clearing ? [] : values,
                )
              ) {
                w.select([]);
                close();
              }
            }}
          >
            {label("apply")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}

export function WorkTools({
  w,
  items,
  count,
  total,
  records,
  moveMatch,
  openTask,
}: {
  w: Work;
  items: ProjectItem[];
  count: Count;
  total: number;
  records: ProjectItem[];
  moveMatch?(reverse: boolean): void;
  openTask(item: ProjectItem): void;
}) {
  const { view, label, model, feedback } = w;
  const t = useT();
  const [search, showSearch] = useState(false);
  const [sorting, showSort] = useState(false);
  const [panel, setPanel] = useState("");
  function set(name: string) {
    w.setError("");
    setPanel(name);
  }
  const close = () => set("");
  const grid = view.layout === "list" || view.layout === "board";
  const { grouped } = model;
  const selected = records.filter((i) => i.kind === "task" && w.selected.includes(i.id));
  const filters = view.filters.length + Number(!!view.scope);
  const sorts = grid ? view.sorts.length : 0;
  const latestTask = feedback?.taskId ? w.tasks.find((item) => item.id === feedback.taskId) : undefined;
  const excluded = latestTask && !items.some((item) => item.id === latestTask.id);
  const searching = search || !!view.query;
  const closeSearch = () => {
    showSearch(false);
    if (view.query) w.update({ query: "" });
  };
  return (
    <>
      <div className="pw-tools pw-inline">
        <WorkViewTabs w={w} />
        <div className="pw-commands pw-inline">
          <button
            type="button"
            className="pw-tool"
            title={t("projects.plan.search")}
            aria-label={t("projects.plan.search")}
            aria-expanded={searching}
            onClick={() => (searching ? closeSearch() : showSearch(true))}
          >
            <Search size={18} />
          </button>
          <CriteriaPopover
            w={w}
            count={count}
            active={filters}
            open={w.filterField !== undefined}
            setOpen={(open) => w.showFilters(open ? "" : undefined)}
          />
          {grid && (
            <>
              <CriteriaPopover w={w} count={count} sorting active={sorts} open={sorting} setOpen={showSort} />
              <WorkGrouping w={w} items={items} />
              <button
                type="button"
                className="pw-tool"
                title={label("fields")}
                aria-label={label("fields")}
                onClick={() => set("fields")}
              >
                <SlidersHorizontal size={16} />
                <span>{label("fields")}</span>
              </button>
              <ViewOptions w={w} grouped={grouped} items={items} stages={() => set("stage")} />
            </>
          )}
        </div>
        {(searching || !!(filters + sorts)) && (
          <div className="pw-rules pw-inline">
            {searching && (
              <div className="pw-inline pw-search-box">
                <WorkSearch w={w} moveMatch={moveMatch} />
                <button type="button" aria-label={t("workspace.close")} onClick={closeSearch}>
                  <X size={16} />
                </button>
              </div>
            )}
            {(searching || filters > 0) && (
              <output
                className="pw-search-count"
                aria-label={t("projects.work.showing", { shown: items.length, total })}
              >
                {displayNumber(items.length)} / {displayNumber(total)}
              </output>
            )}
            {view.scope && (
              <span className="pw-rule">
                <button type="button" onClick={() => w.showFilters("")}>
                  {t(
                    view.scope === "open"
                      ? "projects.plan.focus"
                      : view.scope === "event"
                        ? "projects.panel.kind.event"
                        : "projects.panel.kind.task",
                  )}
                </button>
                <button type="button" aria-label={label("removeRule")} onClick={() => w.update({ scope: "" })}>
                  <X size={14} />
                </button>
              </span>
            )}
            {view.filters.map(({ field, op, value }, index) => {
              const option = model.options.get(field)?.find((entry) => entry.id === value);
              const text =
                field === "owner" && value === "@me"
                  ? label("mine")
                  : model.relative.get(field)?.has(value)
                    ? label(value.slice(1))
                    : (option?.name ?? value);
              const summary = model.names.get(field) + " · " + label(op) + (noValue(op) ? "" : " " + text);
              return (
                <span className="pw-rule" key={index}>
                  <button type="button" title={summary} onClick={() => w.showFilters(field)}>
                    <bdi>{summary}</bdi>
                  </button>
                  <button
                    type="button"
                    aria-label={label("removeRule") + " · " + summary}
                    onClick={() => w.update({ filters: view.filters.filter((_, i) => i !== index) })}
                  >
                    <X size={14} />
                  </button>
                </span>
              );
            })}
            {grid &&
              view.sorts.map(({ field, desc }, index) => (
                <span className="pw-rule" key={field}>
                  <button type="button" onClick={() => showSort(true)}>
                    <bdi>
                      {model.names.get(field)} · {label(desc ? "desc" : "asc")}
                    </bdi>
                  </button>
                  <button
                    type="button"
                    aria-label={label("removeRule") + " · " + model.names.get(field)}
                    onClick={() => w.update({ sorts: view.sorts.filter((_, i) => i !== index) })}
                  >
                    <X size={14} />
                  </button>
                </span>
              ))}
          </div>
        )}
        {(w.undo || w.redo || feedback || (grid && selected.length > 0)) && (
          <div className="pw-inline pw-response">
            {grid && !!selected.length && (
              <>
                <button type="button" className="psect-primary" onClick={() => set("batch")}>
                  {label("batch")} · {displayNumber(selected.length)}
                </button>
                <button type="button" aria-label={label("clear")} onClick={() => w.select([])}>
                  <X size={16} />
                </button>
              </>
            )}
            {feedback && (
              <output>
                {feedback.text} {excluded && label("outsideView")}
              </output>
            )}
            {latestTask && (
              <button type="button" onClick={() => openTask(latestTask)}>
                {label("openCreated")}
              </button>
            )}
            {w.undo && (
              <button
                type="button"
                title={label("undo")}
                aria-label={label("undo")}
                disabled={w.busy}
                onClick={() => void w.undo?.()}
              >
                <Undo2 size={16} />
                {label("undo")}
              </button>
            )}
            {w.redo && (
              <button
                type="button"
                title={label("redo")}
                aria-label={label("redo")}
                disabled={w.busy}
                onClick={() => void w.redo?.()}
              >
                <Redo2 size={16} />
              </button>
            )}
            {feedback && (
              <button type="button" aria-label={t("projects.head.dismiss")} onClick={() => w.notify(undefined)}>
                <X size={16} />
              </button>
            )}
          </div>
        )}
      </div>
      {w.error && !panel && (
        <div className="pw-inline pw-failure" role="alert">
          {w.error}
          <button type="button" aria-label={t("workspace.close")} onClick={() => w.setError("")}>
            <X size={16} />
          </button>
        </div>
      )}
      {panel === "batch" && <Batch w={w} items={selected} close={close} />}
      {(panel === "fields" || panel === "stage") && <FieldsDialog w={w} stages={panel === "stage"} close={close} />}
    </>
  );
}

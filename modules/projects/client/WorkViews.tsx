import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { displayNumber } from "@open-workspace/client-core/localization";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import {
  BookmarkAdd,
  Bookmark,
  ChevronDown,
  Columns3,
  ListFilter,
  Plus,
  SlidersHorizontal,
  Trash2,
  Undo2,
  X,
} from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { workOperators } from "@open-workspace/core/projects";
import type { WorkView } from "@open-workspace/core/projects";
import { useState } from "react";
import type { ProjectItem } from "./project-sources";
import type { Work } from "./use-work";
import { emptyView } from "./work-model";
import { ValueInput } from "./WorkCells";
import { FieldsDialog } from "./WorkFields";

type Props = { w: Work; close(): void };
function SaveView({ w, close }: Props) {
  const { work, local, view, label } = w;
  const shared = work.views.some((v) => v.id === view.id);
  const [team, setTeam] = useState(shared && w.canEdit);
  const [copy, setCopy] = useState(!view.id || (shared && !w.canEdit));
  const [name, setName] = useState(view.name);
  const [primary, setPrimary] = useState((shared ? work : local).defaultView === view.id);
  const [confirm, setConfirm] = useState(false);
  const source = team ? work : local;
  const fresh = copy || shared !== team;
  const repeated = source.views.some(
    (v) => (fresh || v.id !== view.id) && v.name.toLowerCase() === name.trim().toLowerCase(),
  );
  async function commit(remove = false) {
    const entry = { ...view, id: fresh ? crypto.randomUUID() : view.id, name: name.trim() };
    const views = remove
      ? source.views.filter((v) => v.id !== view.id)
      : fresh
        ? [...source.views, entry]
        : source.views.map((v) => (v.id === entry.id ? entry : v));
    const defaultView =
      primary && !remove ? entry.id : source.defaultView === entry.id ? undefined : source.defaultView;
    if (team ? await w.write({ ...work, views, defaultView }) : await w.personal({ views, defaultView })) {
      w.setView(remove ? emptyView(view.layout) : entry);
      close();
    }
  }
  return (
    <Dialog title={label("saveView")} className="psect-dialog pw-dialog" onClose={close}>
      <form
        className="pw-stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (!repeated && name.trim() && !confirm) void commit();
        }}
      >
        <label>
          {label("viewName")}
          <input value={name} maxLength={100} ref={focusOnMount} onChange={(e) => setName(e.target.value)} />
        </label>
        {repeated && <small role="alert">{label("duplicate")}</small>}
        <SelectControl
          className="ow-ui-select"
          value={team ? "team" : "personal"}
          onChange={(e) => setTeam(e.target.value === "team")}
          aria-label={label("visibility")}
        >
          <option value="personal">{label("personal")}</option>
          {w.canEdit && <option value="team">{label("team")}</option>}
        </SelectControl>
        {view.id && team === shared && (
          <label className="pw-inline">
            <Checkbox
              checked={copy}
              onChange={(e) => {
                setCopy(e.target.checked);
                setName(view.name + (e.target.checked ? " " + label("copy") : ""));
              }}
            />
            {label("makeCopy")}
          </label>
        )}
        <label className="pw-inline">
          <Checkbox checked={primary} onChange={(e) => setPrimary(e.target.checked)} />
          {label("defaultView")}
        </label>
        {team && <small>{label("sharedHint")}</small>}
        {w.error && <small role="alert">{w.error}</small>}
        <div className="pw-inline pw-foot">
          {!fresh && (
            <button
              type="button"
              className="pw-danger"
              disabled={w.busy}
              onClick={() => (confirm ? void commit(true) : setConfirm(true))}
            >
              <Trash2 size={16} />
              {label(confirm ? "confirm" : "delete")}
            </button>
          )}
          <button type="button" onClick={close}>
            {label("cancel")}
          </button>
          <button type="submit" className="psect-primary" disabled={w.busy || !name.trim() || repeated || confirm}>
            {label("save")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

function Filters({ w, close }: Props) {
  const { view, model, label } = w;
  const [filters, setFilters] = useState(view.filters);
  const [sorts, setSorts] = useState(view.sorts);
  const [any, setAny] = useState(view.any);
  const choices = [...model.names].filter(([key]) => !["file"].includes(model.fields.get(key)?.kind ?? ""));
  const patch = (index: number, change: Partial<WorkView["filters"][number]>) =>
    setFilters(filters.map((f, i) => (index === i ? { ...f, ...change } : f)));
  return (
    <Dialog title={label("filters")} className="psect-dialog pw-dialog" onClose={close}>
      <div className="pw-stack">
        <SelectControl
          className="ow-ui-select"
          value={any ? "any" : "all"}
          onChange={(e) => setAny(e.target.value === "any")}
          aria-label={label("match")}
        >
          <option value="all">{label("all")}</option>
          <option value="any">{label("any")}</option>
        </SelectControl>
        {filters.map(({ field, op, value }, index) => {
          const definition = model.fields.get(field);
          const options =
            field === "owner"
              ? [{ id: "@me", name: label("mine"), color: "blue" as const }, ...(model.options.get(field) ?? [])]
              : model.options.get(field);
          const date =
            field === "due" ||
            field === "updated" ||
            field === "createdAt" ||
            definition?.kind === "date" ||
            definition?.kind === "range";
          return (
            <div className="pw-inline pw-filter" key={index}>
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
              {!["empty", "filled", "today", "inWeek"].includes(op) && (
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
                aria-label={label("delete")}
                onClick={() => setFilters(filters.filter((_, i) => i !== index))}
              >
                <X size={16} />
              </button>
            </div>
          );
        })}
        <div className="pw-inline pw-wrap">
          <button type="button" onClick={() => setFilters([...filters, { field: "state", op: "is", value: "open" }])}>
            <Plus size={16} />
            {label("addFilter")}
          </button>
          {w.me && (
            <button type="button" onClick={() => setFilters([...filters, { field: "owner", op: "is", value: "@me" }])}>
              {label("mine")}
            </button>
          )}
          <button type="button" onClick={() => setFilters([...filters, { field: "blocked", op: "is", value: "yes" }])}>
            {label("blocked")}
          </button>
        </div>
        <strong>{label("sort")}</strong>
        {sorts.map((sort, index) => (
          <div className="pw-inline pw-filter" key={index}>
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
              onChange={(e) => setSorts(sorts.map((s) => (s === sort ? { ...s, desc: e.target.value === "desc" } : s)))}
            >
              <option value="asc">{label("asc")}</option>
              <option value="desc">{label("desc")}</option>
            </SelectControl>
            <button
              type="button"
              aria-label={label("delete")}
              onClick={() => setSorts(sorts.filter((s) => s !== sort))}
            >
              <X size={16} />
            </button>
          </div>
        ))}
        <div>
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
        <div className="pw-inline pw-foot">
          <button
            type="button"
            onClick={() => {
              setFilters([]);
              setSorts([]);
            }}
          >
            {label("clear")}
          </button>
          <button
            type="button"
            className="psect-primary"
            onClick={() => {
              w.update({ any, filters, sorts });
              close();
            }}
          >
            {label("apply")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}

function Batch({ w, items, close }: Props & { items: ProjectItem[] }) {
  const { label, model } = w;
  const [id, set] = useState(w.group && !["owner", "state"].includes(w.group) ? w.group : "stage");
  const [values, change] = useState<string[]>([]);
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
          }}
        >
          {["stage", "priority", ...model.fields.keys()].map((key) => (
            <option key={key} value={key}>
              {model.names.get(key)}
            </option>
          ))}
        </SelectControl>
        <ValueInput
          field={model.fields.get(id)}
          value={values}
          name={label("value")}
          options={model.options.get(id)}
          change={change}
        />
        {w.error && <small role="alert">{w.error}</small>}
        <button
          type="button"
          className="psect-primary"
          disabled={w.busy || !items.length}
          onClick={async () => {
            if (
              await w.change(
                items.map((i) => i.id),
                id,
                values,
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
    </Dialog>
  );
}

export function WorkTools({ w, items }: { w: Work; items: ProjectItem[] }) {
  const { view, label, model, group, work } = w;
  const [panel, setPanel] = useState("");
  function set(name: string) {
    w.setError("");
    setPanel(name);
  }
  const [open, show] = useState(false);
  const close = () => set("");
  const grid = view.layout === "list" || view.layout === "board";
  const grouped = [
    "stage",
    "priority",
    "owner",
    "state",
    ...work.fields.filter((f) => f.kind === "single").map((f) => f.id),
  ];
  const selected = items.filter((i) => i.kind === "task" && w.selected.includes(i.id));
  const changes = view.filters.length + view.sorts.length;
  return (
    <>
      <div className="pw-tools pw-inline pw-wrap">
        <Popover
          open={open}
          onOpenChange={show}
          triggerClassName="pw-view"
          align="start"
          trigger={
            <>
              <Bookmark size={16} />
              <bdi>{view.name || label("views")}</bdi>
              <ChevronDown size={14} />
            </>
          }
        >
          <div className="psect-dialog pw-popup pw-values">
            <button
              type="button"
              onClick={() => {
                w.setView(emptyView(view.layout));
                show(false);
              }}
            >
              {label("reset")}
            </button>
            {[w.local.views, work.views].map(
              (views, i) =>
                views.length > 0 && (
                  <div key={i}>
                    <small>{label(i ? "team" : "personal")}</small>
                    {views.map((v) => (
                      <button
                        type="button"
                        key={v.id}
                        aria-pressed={v.id === view.id}
                        onClick={() => {
                          w.setView(v);
                          show(false);
                        }}
                      >
                        {v.name}
                      </button>
                    ))}
                  </div>
                ),
            )}
          </div>
        </Popover>
        {grid && (
          <SelectControl
            className="ow-ui-select pw-group"
            value={group}
            aria-label={label("group")}
            onChange={(e) => w.update({ group: e.target.value, hidden: [] })}
          >
            {view.layout === "list" && <option value="">{label("group")}</option>}
            {grouped.map((key) => (
              <option value={key} key={key}>
                {model.names.get(key)}
              </option>
            ))}
          </SelectControl>
        )}
        <button
          type="button"
          className="pw-tool"
          aria-label={label("filters")}
          aria-pressed={!!changes}
          onClick={() => set("filters")}
        >
          <ListFilter size={16} />
          <span>{label("filters")}</span>
          {!!changes && displayNumber(changes)}
        </button>
        {grid && (
          <button type="button" className="pw-tool" aria-label={label("fields")} onClick={() => set("fields")}>
            <SlidersHorizontal size={16} />
            <span>{label("fields")}</span>
          </button>
        )}
        {view.layout === "board" && group === "stage" && w.canEdit && (
          <button type="button" className="pw-tool" aria-label={label("stages")} onClick={() => set("stage")}>
            <Columns3 size={16} />
            <span>{label("stages")}</span>
          </button>
        )}
        {!!view.hidden.length && (
          <button type="button" onClick={() => w.update({ hidden: [] })}>
            {label("showAll")}
          </button>
        )}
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
        <button type="button" className="pw-tool pw-save" aria-label={label("saveView")} onClick={() => set("save")}>
          <BookmarkAdd size={16} />
          <span>{label("saveView")}</span>
        </button>
        {w.undo && (
          <button type="button" disabled={w.busy} onClick={() => void w.undo?.()}>
            <Undo2 size={16} />
            {label("undo")}
          </button>
        )}
      </div>
      {!!changes && (
        <div className="pw-rules pw-inline">
          {view.filters.map(({ field, op, value }, index) => {
            const option = model.options.get(field)?.find((entry) => entry.id === value);
            const text = field === "owner" && value === "@me" ? label("mine") : (option?.name ?? value);
            return (
              <button
                type="button"
                key={index}
                onClick={() => w.update({ filters: view.filters.filter((_, i) => i !== index) })}
              >
                <bdi>
                  {model.names.get(field)} · {label(op)}
                  {!["empty", "filled", "today", "inWeek"].includes(op) && " " + text}
                </bdi>
                <X size={14} />
              </button>
            );
          })}
          {view.sorts.map(({ field, desc }, index) => (
            <button
              type="button"
              key={field}
              onClick={() => w.update({ sorts: view.sorts.filter((_, i) => i !== index) })}
            >
              <bdi>
                {model.names.get(field)} · {label(desc ? "desc" : "asc")}
              </bdi>
              <X size={14} />
            </button>
          ))}
          {changes > 1 && (
            <button type="button" onClick={() => w.update({ filters: [], sorts: [] })}>
              {label("clear")}
            </button>
          )}
        </div>
      )}
      {w.error && !panel && (
        <div className="pw-inline" role="alert">
          {w.error}
          <button type="button" onClick={() => w.setError("")}>
            <X size={16} />
          </button>
        </div>
      )}
      {panel === "save" && <SaveView w={w} close={close} />}
      {panel === "filters" && <Filters w={w} close={close} />}
      {panel === "batch" && <Batch w={w} items={selected} close={close} />}
      {(panel === "fields" || panel === "stage") && <FieldsDialog w={w} stages={panel === "stage"} close={close} />}
    </>
  );
}

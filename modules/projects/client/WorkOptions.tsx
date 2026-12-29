import { useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { Ellipsis, SlidersHorizontal, X } from "@open-workspace/client-core/ui/icons";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { aggregateValues, numericField, workAggregates } from "@open-workspace/core/projects";
import type { WorkView } from "@open-workspace/core/projects";
import { useState } from "react";
import type { CSSProperties } from "react";
import type { ProjectItem } from "./project-sources";
import type { Work } from "./use-work";

export function Summary({ w, items }: { w: Work; items: ProjectItem[] }) {
  const t = useT();
  const { aggregate, measure } = w.view;
  const tasks = items.filter((item) => item.kind === "task");
  if (!tasks.length) return null;
  if (aggregate && aggregate !== "completion" && measure) {
    const result = aggregateValues(
      aggregate,
      tasks.flatMap((item) => w.model.values(item, measure).map(Number)),
    );
    const field = w.model.fields.get(measure);
    const value =
      result === undefined || !Number.isFinite(result)
        ? "—"
        : field?.kind === "currency"
          ? displayNumber(result, { style: "currency", currency: field.currency ?? "USD" })
          : field?.kind === "percent"
            ? displayNumber(result / 100, { style: "percent", maximumFractionDigits: 2 })
            : displayNumber(result);
    return (
      <span className="pw-summary">
        <bdi>
          {field?.name} · {w.label(aggregate)}
        </bdi>
        {value}
      </span>
    );
  }
  const done = tasks.filter((task) => task.status === "done").length;
  return (
    <span className="pw-summary" title={t("projects.work.groupCount", { done, total: tasks.length })}>
      <span>
        {displayNumber(done)}/{displayNumber(tasks.length)}
      </span>
      <progress
        max={tasks.length}
        value={done}
        style={{ "--pw-segments": tasks.length < 16 ? tasks.length : 1 } as CSSProperties}
      />
      <span>{displayNumber(done / tasks.length, { style: "percent" })}</span>
    </span>
  );
}

export function ViewOptions({
  w,
  grouped,
  items,
  stages,
}: {
  w: Work;
  grouped: string[];
  items: ProjectItem[];
  stages(): void;
}) {
  const { view, label, work, model } = w;
  const t = useT();
  const [open, show] = useState(false);
  const [cycle, choose] = useState("");
  const measures = work.fields.filter((f) => numericField(f.kind) || f.kind === "rollup" || f.kind === "formula");
  const cycles = work.fields.filter((f) => f.kind === "cycle");
  const target = model.relative.get(cycle);
  const carry =
    target &&
    items.filter(
      (item) =>
        item.status === "open" && item.kind === "task" && model.values(item, cycle)[0] === target.get("@current"),
    );
  function selector(key: "sliceBy" | "colorBy") {
    return (
      <label>
        {label(key)}
        <SelectControl
          className="ow-ui-select"
          value={view[key] ?? ""}
          onChange={(e) => w.update({ [key]: e.target.value || undefined })}
        >
          <option value="">{label("none")}</option>
          {grouped
            .filter(
              (id) =>
                key === "sliceBy" || !["owner", "parentTask", "person"].includes(model.fields.get(id)?.kind ?? id),
            )
            .map((id) => (
              <option value={id} key={id}>
                {model.names.get(id)}
              </option>
            ))}
        </SelectControl>
      </label>
    );
  }
  return (
    <Popover
      className="pw-option-surface"
      open={open}
      onOpenChange={(value) => {
        show(value);
        choose("");
      }}
      triggerLabel={label("viewOptions")}
      trigger={<Ellipsis size={18} />}
    >
      <div className="pw-popup pw-options psect-dialog">
        <div className="pw-criteria-head">
          <SlidersHorizontal size={18} />
          <strong>{label("viewOptions")}</strong>
          <button type="button" onClick={() => show(false)} aria-label={t("workspace.close")}>
            <X size={18} />
          </button>
        </div>
        {view.layout === "list" && (
          <label>
            <Checkbox checked={!!view.compact} onChange={(e) => w.update({ compact: e.target.checked })} />
            {label("compact")}
          </label>
        )}
        {view.layout === "board" && (
          <>
            {w.group === "stage" && w.canEdit && (
              <button
                type="button"
                onClick={() => {
                  show(false);
                  stages();
                }}
              >
                {label("stages")}
              </button>
            )}
            <label>
              {label("columnLimit")}
              <input
                type="number"
                min={1}
                max={9999}
                placeholder="—"
                value={view.columnLimit ?? ""}
                onChange={(e) =>
                  w.update({
                    columnLimit: e.target.value
                      ? Math.round(Math.max(1, Math.min(9999, Number(e.target.value))))
                      : undefined,
                  })
                }
              />
            </label>
            <small>{label("limitHint")}</small>
          </>
        )}
        {selector("sliceBy")}
        {selector("colorBy")}
        <label>
          {label("aggregate")}
          <SelectControl
            className="ow-ui-select"
            value={view.aggregate ?? ""}
            onChange={(e) => {
              const aggregate = e.target.value as WorkView["aggregate"];
              w.update({
                aggregate: aggregate || undefined,
                measure: aggregate && aggregate !== "completion" ? (view.measure ?? measures[0]?.id) : undefined,
              });
            }}
          >
            <option value="">{label("none")}</option>
            <option value="completion">{label("completion")}</option>
            {!!measures.length &&
              workAggregates.map((op) => (
                <option value={op} key={op}>
                  {label(op)}
                </option>
              ))}
          </SelectControl>
        </label>
        {view.aggregate && view.aggregate !== "completion" && (
          <label>
            {label("measure")}
            <SelectControl
              className="ow-ui-select"
              value={view.measure}
              onChange={(e) => w.update({ measure: e.target.value })}
            >
              {measures.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.name}
                </option>
              ))}
            </SelectControl>
          </label>
        )}
        {w.canEdit && !!cycles.length && (
          <>
            <label>
              {label("cycle")}
              <SelectControl className="ow-ui-select" value={cycle} onChange={(e) => choose(e.target.value)}>
                <option value="">{label("none")}</option>
                {cycles.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.name}
                  </option>
                ))}
              </SelectControl>
            </label>
            {carry && <small>{label(carry.length ? "carryHint" : "noCarry")}</small>}
            {!!carry?.length && (
              <button
                type="button"
                disabled={w.busy}
                onClick={async () => {
                  if (
                    await w.change(
                      carry.map((item) => item.id),
                      cycle,
                      [target!.get("@next")!],
                    )
                  )
                    show(false);
                }}
              >
                {label("carry")} · {displayNumber(carry.length)}
              </button>
            )}
          </>
        )}
      </div>
    </Popover>
  );
}

export function Slices({ w, items }: { w: Work; items: ProjectItem[] }) {
  const t = useT();
  const key = w.view.sliceBy;
  if (!key) return null;
  const counts = new Map<string, number>();
  for (const item of items) {
    const id = w.model.values(item, key)[0] ?? "";
    counts.set(id, (counts.get(id) ?? 0) + 1);
  }
  const options = [{ id: "", name: w.label("ungrouped") }, ...(w.model.options.get(key) ?? [])];
  return (
    <fieldset className="pw-slices pw-inline ow-group" aria-label={w.label("sliceBy")}>
      <strong>{w.model.names.get(key)}</strong>
      <button type="button" aria-pressed={w.slice === undefined} onClick={() => w.setSlice(undefined)}>
        {t("projects.plan.all")} · {displayNumber(items.length)}
      </button>
      {options
        .filter((o) => counts.has(o.id) || w.slice === o.id)
        .map((o) => (
          <button
            type="button"
            key={o.id}
            aria-pressed={w.slice === o.id}
            onClick={() => w.setSlice(o.id === w.slice ? undefined : o.id)}
          >
            {o.name} · {displayNumber(counts.get(o.id) ?? 0)}
          </button>
        ))}
    </fieldset>
  );
}

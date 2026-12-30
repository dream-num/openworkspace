import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { ChevronDown, GripVertical, Layers, Plus, X } from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { useRef, useState } from "react";
import type { ProjectItem } from "./project-sources";
import type { Work } from "./use-work";
import { listGroups } from "./work-groups";
import { fieldIcon } from "./WorkCells";
import { ArrowButtons, shifted } from "./WorkFields";

function ShowHidden({ w }: { w: Work }) {
  return (
    <button type="button" onClick={() => w.update({ hidden: [] })}>
      {w.label("showAll")}
    </button>
  );
}

function ListLevels({ w, items }: { w: Work; items: ProjectItem[] }) {
  const { levels, model, label } = w;
  const t = useT();
  const locale = useLocale();
  const [search, find] = useState("");
  // An empty id adds a level. A field id replaces just that level, preserving the rest of the path.
  const [editing, edit] = useState<string>();
  const [drag, setDrag] = useState<string>();
  const [over, setOver] = useState<string>();
  const body = useRef<HTMLDivElement>(null);
  const available = model.grouped.filter((field) => !levels.includes(field));
  const term = search.trim().toLocaleLowerCase(locale);
  const choices = available.filter((field) => model.names.get(field)?.toLocaleLowerCase(locale).includes(term));
  function endDrag() {
    setDrag(undefined);
    setOver(undefined);
  }
  function toggle(id: string) {
    edit(editing === id ? undefined : id);
    find("");
  }
  function change(fields: string[], focus?: number) {
    w.setGroups(fields);
    edit(undefined);
    find("");
    // Removing the focused control can leave focus on the popover itself.
    requestAnimationFrame(() => {
      const panel = body.current;
      if (!panel) return;
      if (focus !== undefined) {
        panel.querySelectorAll<HTMLElement>(".pw-group-field-button")[focus]?.focus({ preventScroll: true });
      } else if (panel.ownerDocument.activeElement?.contains(panel)) {
        panel.querySelector<HTMLElement>(".pw-group-choice, .pw-add-group, .pw-level button:enabled")?.focus();
      }
    });
  }
  const picker = (
    <div className="pw-group-choices">
      {model.grouped.length > 10 && (
        <input
          ref={focusOnMount}
          type="search"
          aria-label={t("projects.panel.search")}
          placeholder={label("fieldName")}
          value={search}
          onChange={(event) => find(event.target.value)}
        />
      )}
      {!choices.length && <small>{t("projects.plan.noResults")}</small>}
      {choices.map((field) => {
        const Icon = fieldIcon(model.fields.get(field)?.kind ?? field);
        const name = model.names.get(field);
        return (
          <button
            type="button"
            className="pw-group-choice"
            key={field}
            onClick={() => {
              const index = editing ? levels.indexOf(editing) : -1;
              if (index >= 0)
                change(
                  levels.map((id, at) => (at === index ? field : id)),
                  index,
                );
              else change([...levels, field], levels.length);
            }}
          >
            <Icon size={16} aria-hidden />
            <bdi title={name}>{name}</bdi>
          </button>
        );
      })}
    </div>
  );
  return (
    <>
      <div ref={body} className="pw-stack pw-criteria-body">
        {!!levels.length && (
          <ol className="pw-levels">
            {levels.map((field, index) => {
              const name = model.names.get(field)!;
              const Icon = fieldIcon(model.fields.get(field)?.kind ?? field);
              const replace = t("projects.work.replaceGroup", { name });
              return (
                <li key={field}>
                  <div
                    className="pw-inline pw-level"
                    data-drop={over === field && drag !== field}
                    draggable={levels.length > 1}
                    onDragStart={(event) => {
                      event.dataTransfer.effectAllowed = "move";
                      event.dataTransfer.setData("application/x-ows-group", field);
                      setDrag(field);
                    }}
                    onDragOver={(event) => {
                      if (!drag) return;
                      event.preventDefault();
                      setOver(field);
                    }}
                    onDrop={(event) => {
                      if (!drag) return;
                      event.preventDefault();
                      endDrag();
                      const from = levels.indexOf(drag);
                      if (from !== index && from >= 0) change(shifted(levels, from, index - from));
                    }}
                    onDragEnd={endDrag}
                  >
                    {levels.length > 1 && <GripVertical size={16} aria-hidden />}
                    <button
                      type="button"
                      className="pw-group-field-button"
                      title={replace}
                      aria-label={replace}
                      aria-expanded={editing === field}
                      disabled={!available.length}
                      onClick={() => toggle(field)}
                    >
                      <Icon size={16} aria-hidden />
                      <bdi>{name}</bdi>
                      {!!available.length && <ChevronDown size={16} aria-hidden />}
                    </button>
                    {levels.length > 1 && (
                      <ArrowButtons
                        w={w}
                        name={name}
                        index={index}
                        count={levels.length}
                        shift={(step) => change(shifted(levels, index, step))}
                      />
                    )}
                    <button
                      type="button"
                      aria-label={label("removeRule") + " · " + name}
                      title={label("removeRule")}
                      onClick={() => change(levels.filter((id) => id !== field))}
                    >
                      <X size={16} />
                    </button>
                  </div>
                  {editing === field && picker}
                </li>
              );
            })}
          </ol>
        )}
        {w.groupLimit && <output>{w.groupLimit}</output>}
        {!w.groupLimit && !!available.length && (
          <>
            {!!levels.length && (
              <button className="pw-add-group" type="button" aria-expanded={editing === ""} onClick={() => toggle("")}>
                <Plus size={16} aria-hidden />
                {label("addSubgroup")}
              </button>
            )}
            {(!levels.length || editing === "") && picker}
          </>
        )}
      </div>
      {!!levels.length && (
        <div className="pw-criteria-foot">
          {items.length > 0 && (
            <button
              type="button"
              onClick={() => w.collapse(w.collapsed.length ? [] : listGroups(w, items).map((group) => group.key))}
            >
              {label(w.collapsed.length ? "expandAll" : "collapseAll")}
            </button>
          )}
          {!!w.view.hidden.length && <ShowHidden w={w} />}
          <button type="button" onClick={() => change([])}>
            {label("clearGroups")}
          </button>
        </div>
      )}
    </>
  );
}

function BoardGroups({ w }: { w: Work }) {
  const { group, levels, view, model, label } = w;
  function columns(field: string) {
    // Changing the board columns must preserve any other levels used by the list.
    const rest = levels.slice(1).map((id) => (id === field ? group : id));
    w.setGroups([field, ...rest]);
  }
  return (
    <div className="pw-stack pw-criteria-body">
      <label>
        {label("group")}
        <SelectControl className="ow-ui-select" value={group} onChange={(e) => columns(e.target.value)}>
          {model.grouped.map((id) => (
            <option value={id} key={id}>
              {model.names.get(id)}
            </option>
          ))}
        </SelectControl>
      </label>
      <label>
        {label("swimlane")}
        <SelectControl
          className="ow-ui-select"
          value={view.swimlane ?? ""}
          onChange={(e) => w.update({ swimlane: e.target.value || undefined })}
        >
          <option value="">{label("none")}</option>
          {model.grouped
            .filter((id) => id !== group && id !== "parentTask")
            .map((id) => (
              <option value={id} key={id}>
                {model.names.get(id)}
              </option>
            ))}
        </SelectControl>
      </label>
    </div>
  );
}

export function WorkGrouping({ w, items }: { w: Work; items: ProjectItem[] }) {
  const t = useT();
  const { view, levels, label } = w;
  const [open, show] = useState(false);
  const list = view.layout === "list";
  const count = list ? levels.length : 1 + Number(!!view.swimlane);
  return (
    <Popover
      className="pw-option-surface"
      open={open}
      onOpenChange={show}
      triggerClassName={"pw-tool pw-group-button" + (count ? " pw-filter-active" : "")}
      triggerLabel={label("groupTool")}
      trigger={
        <>
          <Layers size={16} />
          <span>{label("groupTool")}</span>
          {!!count && <b>{displayNumber(count)}</b>}
        </>
      }
    >
      {open && (
        <div className="pw-dialog psect-dialog pw-criteria pw-grouping">
          <div className="pw-criteria-head">
            <Layers size={18} />
            <strong>{label("groupTool")}</strong>
            <button type="button" aria-label={t("workspace.close")} onClick={() => show(false)}>
              <X size={18} />
            </button>
          </div>
          {list ? <ListLevels w={w} items={items} /> : <BoardGroups w={w} />}
          {!list && !!view.hidden.length && (
            <div className="pw-criteria-foot">
              <ShowHidden w={w} />
            </div>
          )}
        </div>
      )}
    </Popover>
  );
}

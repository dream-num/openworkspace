import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import {
  Bookmark,
  CalendarDays,
  ChartColumn,
  Check,
  ChevronDown,
  Columns3,
  Copy,
  Link,
  Lock,
  Plus,
  RefreshCw,
  Table,
  Trash2,
  Undo2,
  Users,
} from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import type { WorkLayout, WorkView } from "@open-workspace/core/projects";
import { useState } from "react";
import type { Work } from "./use-work";
import { emptyView } from "./work-model";

const layouts = { list: Table, board: Columns3, gantt: ChartColumn, calendar: CalendarDays };
const names = {
  list: "projects.plan.list",
  board: "projects.work.board",
  gantt: "projects.panel.gantt",
  calendar: "projects.panel.kind.calendar",
};

type Intent = "edit" | "copy" | WorkLayout;

function SaveView({ w, intent, close }: { w: Work; intent: Intent; close(): void }) {
  const { label, local, work, view, savedView } = w;
  const editing = intent === "edit" && savedView && !w.stale && (!w.team || w.canEdit);
  const [team, setTeam] = useState(!!editing && w.team);
  const [name, setName] = useState(
    intent === "copy" && view.name
      ? (view.name.slice(0, 80) + " " + label("copy")).slice(0, 100)
      : intent === "edit"
        ? view.name
        : "",
  );
  const [primary, setPrimary] = useState(!!editing && (w.team ? work : local).defaultView === view.id);
  const [confirm, setConfirm] = useState<"delete" | "publish">();
  const source = team ? work : local;
  const replace = editing && team === w.team;
  const repeated = source.views.some(
    (v) => (!replace || v.id !== view.id) && v.name.toLowerCase() === name.trim().toLowerCase(),
  );
  const invalid = w.busy || !name.trim() || repeated || (team && !w.canEdit);
  async function commit() {
    const remove = confirm === "delete";
    if (w.busy || (remove ? !replace : invalid)) return;
    if (team && !confirm) {
      setConfirm("publish");
      return;
    }
    const config = intent === "edit" || intent === "copy" ? view : emptyView(intent);
    const entry = { ...config, id: replace ? view.id : crypto.randomUUID(), name: name.trim() };
    const views = remove
      ? source.views.filter((v) => v.id !== entry.id)
      : replace
        ? source.views.map((v) => (v.id === entry.id ? entry : v))
        : [...source.views, entry];
    const defaultView =
      primary && !remove ? entry.id : source.defaultView === entry.id ? undefined : source.defaultView;
    const ok = team ? await w.saveTeam({ ...work, views, defaultView }) : await w.personal({ views, defaultView });
    if (!ok) return;
    if (replace || (!savedView && intent === "edit")) w.discard();
    w.setView(remove ? undefined : entry, team);
    close();
  }
  return (
    <Dialog
      title={label(intent === "copy" ? "duplicateView" : intent === "edit" ? "saveView" : "newView")}
      className="psect-dialog pw-dialog"
      onClose={close}
    >
      <form
        className="pw-stack"
        onSubmit={(event) => {
          event.preventDefault();
          void commit();
        }}
      >
        <label>
          {label("viewName")}
          <TextField
            value={name}
            maxLength={100}
            inputRef={focusOnMount}
            error={repeated ? label("duplicate") : undefined}
            disabled={!!confirm}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
        <label>
          {label("visibility")}
          <SelectControl
            className="ow-ui-select"
            value={team ? "team" : "personal"}
            disabled={!!confirm}
            onChange={(e) => {
              setTeam(e.target.value === "team");
              setPrimary(false);
            }}
          >
            <option value="personal">{label("personal")}</option>
            {w.canEdit && <option value="team">{label("team")}</option>}
          </SelectControl>
        </label>
        <label className="pw-inline">
          <Checkbox disabled={!!confirm} checked={primary} onChange={(e) => setPrimary(e.target.checked)} />
          {label("defaultView")}
        </label>
        {team && <small>{label("sharedHint")}</small>}
        {w.stale && intent === "edit" && <small role="alert">{label("viewConflict")}</small>}
        {confirm && (
          <strong>
            {label(confirm === "delete" ? "confirmRemoveView" : primary ? "confirmDefault" : "confirmTeam")}
          </strong>
        )}
        {w.error && <small role="alert">{w.error}</small>}
        <div className="pw-inline pw-foot pw-wrap">
          {replace && !confirm && (
            <button type="button" className="pw-danger" disabled={w.busy} onClick={() => setConfirm("delete")}>
              <Trash2 size={16} />
              {label("delete")}
            </button>
          )}
          <button type="button" onClick={() => (confirm ? setConfirm(undefined) : close())}>
            {label("cancel")}
          </button>
          <button
            type="submit"
            className="psect-primary"
            disabled={confirm === "delete" ? w.busy || !replace : invalid}
          >
            {label(confirm === "publish" ? "saveForTeam" : confirm === "delete" ? "confirm" : "save")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

export function WorkViewTabs({ w }: { w: Work }) {
  const t = useT();
  const { view, label, work, local, savedView } = w;
  const [menu, show] = useState("");
  const [intent, save] = useState<Intent>();
  const open = (name: string) => ({ open: menu === name, onOpenChange: (on: boolean) => show(on ? name : "") });
  const edit = (mode: Intent) => {
    show("");
    w.setError("");
    save(mode);
  };
  const choices = (create: boolean) => (
    <div className="pt-switch">
      {(Object.keys(layouts) as WorkLayout[]).map((mode) => {
        const Icon = layouts[mode];
        return (
          <button
            type="button"
            key={mode}
            aria-pressed={create ? undefined : view.layout === mode}
            onClick={() => {
              if (create) edit(mode);
              else {
                w.update({ layout: mode });
                show("");
              }
            }}
          >
            <Icon size={16} />
            {t(names[mode])}
            {!create && view.layout === mode && <Check size={16} />}
          </button>
        );
      })}
    </div>
  );
  async function copyLink() {
    if (!w.team || !savedView) return;
    const url = new URL(
      "#/projects/p/" + encodeURIComponent(w.goal.id) + "?section=progress&view=" + encodeURIComponent(savedView.id),
      location.href,
    );
    show("");
    try {
      await navigator.clipboard.writeText(url.href);
      w.notify({ text: t("projects.pulse.copied") });
    } catch (reason) {
      w.setError(errorText(reason));
    }
  }
  const entries = [...local.views, ...work.views];
  function tab(entry?: WorkView, inMenu = false) {
    const shared = !!entry && work.views.includes(entry);
    const key = w.viewKey(entry, shared);
    const pending = w.drafts.get(key);
    const active = entry === savedView;
    const layout = active ? view.layout : (pending?.value.layout ?? entry?.layout ?? "list");
    const Icon = layouts[layout];
    const name = entry?.name || t(names[layout]);
    const title = entry ? name + " · " + label(shared ? "team" : "personal") : name;
    const content = (
      <>
        <Icon size={16} />
        <bdi>{name}</bdi>
        {entry && !shared && <Lock size={14} />}
        {pending && <span className="pw-dot" data-tone="blue" />}
      </>
    );
    if (!active || inMenu)
      return (
        <button
          type="button"
          key={key}
          title={title}
          aria-pressed={active}
          onClick={() => {
            w.setView(entry, shared);
            show("");
          }}
        >
          {content}
        </button>
      );
    return (
      <Popover
        key={key}
        {...open("current")}
        className="pw-value-surface"
        triggerClassName="pw-view"
        align="start"
        triggerLabel={title + (pending ? " · " + label("draftView") : "")}
        trigger={
          <>
            {content}
            <ChevronDown size={16} />
          </>
        }
      >
        <div className="psect-dialog pw-popup pw-values pw-view-menu">
          <small>{label("layout")}</small>
          {choices(false)}
          <hr />
          <button type="button" onClick={() => edit("edit")}>
            <Bookmark size={16} />
            {label("saveView")}
          </button>
          <button type="button" onClick={() => edit("copy")}>
            <Copy size={16} />
            {label("duplicateView")}
          </button>
          {w.team && (
            <button type="button" onClick={() => void copyLink()}>
              <Link size={16} />
              {label(w.dirty ? "copySaved" : "copyView")}
            </button>
          )}
          {w.dirty && (
            <button
              type="button"
              onClick={() => {
                w.discard();
                show("");
              }}
            >
              <Undo2 size={16} />
              {label("restoreView")}
            </button>
          )}
          <button
            type="button"
            onClick={() => {
              w.reload();
              show("");
            }}
          >
            <RefreshCw size={16} />
            {t("projects.panel.refresh")}
          </button>
        </div>
      </Popover>
    );
  }
  const visible = entries.slice(0, 3);
  if (savedView && !visible.includes(savedView)) visible[2] = savedView;
  return (
    <div className="pw-views pw-inline">
      <fieldset className="pw-tabs pw-inline ow-group" aria-label={label("views")}>
        {!savedView && tab()}
        {visible.map((v) => tab(v))}
      </fieldset>
      {!!entries.length && (
        <Popover
          {...open("all")}
          triggerLabel={label("views")}
          className="pw-value-surface"
          triggerClassName="pw-all-views"
          align="start"
          trigger={<Bookmark size={16} />}
        >
          <div className="psect-dialog pw-popup pw-values pw-view-menu">
            {tab(undefined, true)}
            {[local.views, work.views].map(
              (items, i) =>
                !!items.length && (
                  <div key={i ? "team" : "personal"}>
                    <small className="pw-inline">
                      {i ? <Users size={14} /> : <Lock size={14} />}
                      {label(i ? "team" : "personal")}
                    </small>
                    {items.map((v) => tab(v, true))}
                  </div>
                ),
            )}
          </div>
        </Popover>
      )}
      <Popover
        {...open("add")}
        triggerLabel={label("newView")}
        triggerClassName="pw-add-view"
        className="pw-value-surface"
        align="start"
        trigger={
          <>
            <Plus size={16} />
            <span>{label("newView")}</span>
          </>
        }
      >
        <div className="psect-dialog pw-popup pw-values pw-view-menu">
          <small>{label("newView")}</small>
          {choices(true)}
          <hr />
          <button type="button" onClick={() => edit("copy")}>
            <Copy size={16} />
            {label("duplicateView")}
          </button>
        </div>
      </Popover>
      {w.dirty && (
        <button
          type="button"
          className="pw-save"
          aria-label={label("saveView")}
          title={label("saveView")}
          onClick={() => edit("edit")}
        >
          <Bookmark size={16} />
          <span>{label("save")}</span>
        </button>
      )}
      {intent && <SaveView w={w} intent={intent} close={() => save(undefined)} />}
    </div>
  );
}

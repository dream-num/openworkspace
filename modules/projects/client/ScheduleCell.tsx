import { useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { useLayoutEffect, useState } from "react";
import type { ProjectItem } from "./project-sources";
import { TaskTimes, useTaskTimes } from "./ProjectComposer";
import { taskBlock } from "./task-schedule";
import type { Work } from "./use-work";

interface Props {
  item: ProjectItem;
  w: Work;
}

export function ScheduleCell({ w, item, label }: Props & { label: string }) {
  const t = useT();
  const [original, open] = useState<ProjectItem>();
  const [dirty, mark] = useState(false);
  function close() {
    open(undefined);
    mark(false);
  }
  return (
    <Popover
      open={!!original}
      align="start"
      hasUnsavedChanges={dirty || w.busy}
      triggerClassName="pt-edit-date"
      triggerLabel={t("projects.plan.adjust") + " · " + item.title + " · " + label}
      trigger={<span data-empty={item.start === undefined}>{label}</span>}
      onOpenChange={(next) => {
        if (w.busy) return;
        if (!next) return close();
        w.setError("");
        open(item);
      }}
    >
      {original && <Editor item={original} w={w} mark={mark} close={close} />}
    </Popover>
  );
}

function Editor({ w, item, mark, close }: Props & { mark(dirty: boolean): void; close(): void }) {
  const t = useT();
  // Keep the version and zone from when editing started, even if a live update arrives.
  const [initial] = useState(() => taskBlock(item, displayTimeZone()));
  const times = useTaskTimes(initial.start, initial.end, 1);
  const { start, end, invalid } = times;
  const dirty = start !== initial.start || end !== initial.end;
  useLayoutEffect(() => mark(dirty), [dirty, mark]);
  const disabled = !dirty || invalid || w.busy;
  return (
    <form
      className="pw-popup psect-dialog pt-composer pw-schedule-editor"
      onSubmit={async (event) => {
        event.preventDefault();
        if (!disabled && (await w.schedule(item, start, end, initial.timeZone))) close();
      }}
    >
      <header className="pw-inline">
        <strong>{t("projects.plan.timing")}</strong>
        <small>{initial.timeZone}</small>
      </header>
      <TaskTimes times={times} zone={initial.timeZone} disabled={w.busy} />
      {(invalid || w.error) && <small role="alert">{invalid ? t("projects.plan.rangeError") : w.error}</small>}
      <footer className="pw-inline">
        {(start || end) && (
          <button
            className="text-button pw-clear-schedule"
            type="button"
            disabled={w.busy}
            onClick={() => times.move("")}
          >
            {w.label("clear")}
          </button>
        )}
        <button className="text-button" type="button" disabled={w.busy} onClick={close}>
          {w.label("cancel")}
        </button>
        <button className="psect-primary" type="submit" disabled={disabled}>
          {w.label("save")}
        </button>
      </footer>
    </form>
  );
}

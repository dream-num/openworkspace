import { translateParts, useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { ChangeHistory } from "@open-workspace/client-core/ui/ChangeHistory";
import type { ScheduleChange } from "@open-workspace/core/projects";
import { createTimeService } from "@open-workspace/intl/time";
import { todosApi } from "./todos";
import type { Todo } from "./todos";

const clock = createTimeService();

export function ScheduleHistory({ changes, todo }: { changes?: ScheduleChange[]; todo?: Todo }) {
  const t = useT();
  if (!todo && !changes?.length) return null;
  const creator = todo?.createdBy;
  const creation = changes?.find((change) => change.fields.includes("created"));
  const range = (span: string) => {
    const times = span
      .split(" – ")
      .map((value) =>
        /(?:Z|[+-]\d\d:\d\d)$/.test(value) ? clock.toLocal(value, displayTimeZone()).slice(0, 16) : value.slice(0, 16),
      );
    if (times.length === 2 && times[1].length > 10 && times[0].slice(0, 10) === times[1].slice(0, 10))
      times[1] = times[1].slice(11);
    return times.join(" – ").replaceAll("T", " ");
  };
  const by = (change: ScheduleChange) =>
    translateParts(
      change.fields.includes("created")
        ? "calendar.project.created"
        : change.fields.includes("done")
          ? "calendar.project.done"
          : change.fields.includes("reopened")
            ? "calendar.project.reopened"
            : change.from || change.to
              ? "calendar.project.moved"
              : "calendar.project.changed",
      {
        name: <PersonChip key={change.by} id={change.by} name={change.name} size={20} />,
      },
    );
  const author = creator
    ? creator.kind === "person"
      ? translateParts("calendar.project.created", {
          name: <PersonChip key={creator.id} id={creator.id} name={creator.name} size={20} />,
        })
      : t(`calendar.tasks.madeBy.${creator.kind}`, { name: creator.name ?? creator.id })
    : creation && by(creation);
  return (
    <ChangeHistory
      className="cal-project-history"
      creator={author}
      label={t("calendar.project.history")}
      entries={todo?.scheduleChanges ?? changes}
      load={todo ? async (signal) => (await todosApi.get(todo.id, signal)).scheduleChanges ?? [] : undefined}
      describe={by}
      details={(item) => (
        <>
          {item.from && <small>{range(item.from)}</small>}
          {item.to && <small>→ {range(item.to)}</small>}
        </>
      )}
    />
  );
}

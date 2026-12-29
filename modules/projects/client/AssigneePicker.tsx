import { useT } from "@open-workspace/client-core/i18n";
import { PeopleList, useDirectoryEntries } from "@open-workspace/client-core/people/PeoplePicker";
import type { PickerEntry } from "@open-workspace/client-core/people/PeoplePicker";
import { composing } from "@open-workspace/client-core/text";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ChevronDown, Search, X } from "@open-workspace/client-core/ui/icons";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { useId, useLayoutEffect, useRef, useState } from "react";
import { projectPeople } from "./project-groups";

type Props = {
  goal: ProjectRecord;
  people: ReadonlyMap<string, string>;
  selected?: string;
  label: string;
  busy: boolean;
  assign(id: string): Promise<boolean>;
};

export function AssigneePicker(props: Props) {
  const [open, setOpen] = useState(false);
  return (
    <Popover
      className="pw-value-surface"
      open={open}
      onOpenChange={setOpen}
      triggerLabel={props.label}
      trigger={<ChevronDown size={16} />}
    >
      {open && <AssigneeList {...props} close={() => setOpen(false)} />}
    </Popover>
  );
}

function AssigneeList({ goal, people, selected, label, busy, assign, close }: Props & { close(): void }) {
  const t = useT();
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  useLayoutEffect(() => input.current?.focus(), []);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  // Directory search ranks project members first, but cannot enforce the assignment boundary.
  const emails = new Map(projectPeople(goal).map((person) => [person.userId, person.email]));
  const words = query.trim().toLowerCase().split(/\s+/);
  const matches = [...people].filter(([key, name]) => {
    const text = [name, emails.get(key)].join(" ").toLowerCase();
    return words.every((word) => text.includes(word));
  });
  const current = matches.findIndex(([key]) => key === selected);
  if (current > 0) matches.unshift(...matches.splice(current, 1));
  const shown = matches.slice(0, 20);
  const entries = useDirectoryEntries(shown.map(([key]) => key));
  const results = shown.map(([key, name]): PickerEntry => {
    const email = emails.get(key);
    const picture = entries.find((entry) => entry.id === key)?.picture;
    const detail = key === selected ? t("projects.work.currentAssignee") : undefined;
    return { kind: "person", id: key, name, picture, email, detail };
  });
  async function pick(person: PickerEntry) {
    if (busy || !people.has(person.id)) return;
    if (person.id === selected || (await assign(person.id))) close();
  }
  return (
    <div className="pw-assignees" aria-busy={busy} data-more={matches.length > results.length}>
      <div className="pw-assignee-search">
        <Search size={18} aria-hidden />
        <input
          ref={input}
          role="combobox"
          aria-label={label}
          aria-expanded
          aria-controls={id}
          aria-autocomplete="list"
          aria-activedescendant={results[active] ? `${id}-${active}` : undefined}
          placeholder={t("projects.team.find")}
          autoComplete="off"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setActive(0);
          }}
          onKeyDown={(event) => {
            if (composing(event)) return;
            if (event.key === "Enter") {
              event.preventDefault();
              if (results[active]) void pick(results[active]);
            } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault();
              const count = results.length;
              if (count) setActive((active + (event.key === "ArrowDown" ? 1 : count - 1)) % count);
            }
          }}
        />
        {!!query && (
          <IconButton
            label={t("workspace.clearSearch")}
            icon={X}
            size="sm"
            onClick={() => {
              setQuery("");
              setActive(0);
              input.current?.focus();
            }}
          />
        )}
      </div>
      <PeopleList
        id={id}
        label={label}
        results={results}
        more={matches.length > results.length}
        active={active}
        onActive={setActive}
        onPick={pick}
      />
    </div>
  );
}

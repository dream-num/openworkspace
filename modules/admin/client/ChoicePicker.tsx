import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayFormats, displayNumber } from "@open-workspace/client-core/localization";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { ChevronDown, Search } from "@open-workspace/client-core/ui/icons";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { useEffect, useRef, useState } from "react";

interface ChoiceProps {
  name: string;
  choices: ReadonlyMap<string, string>;
  groups?: { label: string; ids: string[] }[];
  search?: { prompt: string; empty: string };
  showIds?: boolean;
  selected: string[];
  disabled?: boolean;
  onChange: (value: string[]) => void;
}

/** Closing the panel keeps the draft in the form. Only its Save button commits the selection. */
export function ChoicePicker(props: ChoiceProps) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const { name, choices, selected, disabled } = props;

  // Switching to the stacked phone layout can move the field below the viewport.
  useEffect(() => {
    const field = trigger.current;
    if (!open || !field) return;
    const observer = new ResizeObserver(() => field.scrollIntoView({ block: "nearest", inline: "nearest" }));
    observer.observe(field);
    return () => observer.disconnect();
  }, [open]);

  function summary() {
    if (!selected.length) return t("workspace.picker.select");
    if (selected.length > 2) return t("admin.choicesSelected", { count: selected.length });
    const names = selected.map((id) => choices.get(id) ?? t("admin.unavailableChoice", { id }));
    return displayFormats()?.list(names) ?? names.join(", ");
  }
  const value = summary();
  return (
    <Popover
      open={open}
      onOpenChange={setOpen}
      align="start"
      className="ad-choice-panel"
      triggerProps={{ ref: trigger, autoFocus: true, disabled }}
      triggerClassName="ad-input ad-choice-trigger"
      triggerLabel={`${name} · ${value}`}
      trigger={
        <>
          <span data-empty={!selected.length}>
            <UserText>{value}</UserText>
          </span>
          <ChevronDown size={18} aria-hidden />
        </>
      }
    >
      <ChoicePanel {...props} close={() => setOpen(false)} />
    </Popover>
  );
}

function ChoicePanel({ choices, groups, selected, search, showIds, onChange, close }: ChoiceProps & { close(): void }) {
  const t = useT();
  const locale = useLocale();
  const [query, setQuery] = useState("");
  const [reviewing, setReviewing] = useState(false);
  const words = query.trim().toLocaleLowerCase(locale);
  const prompt = t(search?.prompt ?? "workspace.search");
  const checked = new Set(selected);
  const matches = (id: string) =>
    !words || [id, choices.get(id)].some((text) => text?.toLocaleLowerCase(locale).includes(words));
  // Keep unavailable IDs separate so a bulk action can never remove them.
  const unavailable = selected.filter((id) => !choices.has(id));
  const options = groups ? unavailable : [...unavailable, ...choices.keys()];
  const items = reviewing ? selected : options.filter(matches);
  const sections = reviewing ? [] : (groups ?? []).map(({ label, ids }) => ({ label, ids: ids.filter(matches) }));

  function toggle(ids: string[], include: boolean) {
    const next = new Set(checked);
    for (const id of ids) {
      if (include) next.add(id);
      else next.delete(id);
    }
    if (!next.size) setReviewing(false);
    onChange([...next]);
  }

  function option(id: string) {
    return (
      <label key={id}>
        <Checkbox checked={checked.has(id)} onChange={(event) => toggle([id], event.target.checked)} />
        <UserText>{choices.get(id) ?? t("admin.unavailableChoice", { id })}</UserText>
        {showIds && choices.has(id) && choices.get(id) !== id && <code>{id}</code>}
      </label>
    );
  }

  return (
    <>
      <div className="ad-filter-input">
        <Search size={18} aria-hidden />
        <TextField
          type="search"
          aria-label={prompt}
          placeholder={prompt}
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setReviewing(false);
          }}
        />
      </div>
      <div className="ad-choices">
        {!items.length && !sections.some((section) => section.ids.length) && (
          <span role="status">{t(search?.empty ?? "workspace.admin.noMatches")}</span>
        )}
        {items.map(option)}
        {sections.map(({ label, ids }) => {
          if (!ids.length) return null;
          const count = ids.filter((id) => checked.has(id)).length;
          return (
            <div key={label} role="group" aria-label={label} className="ad-choice-group">
              <label className="ad-choice-heading">
                <Checkbox
                  checked={count === ids.length}
                  indeterminate={count > 0 && count < ids.length}
                  onChange={(event) => toggle(ids, event.target.checked)}
                />
                {label}
                <span dir="ltr" aria-hidden>
                  {displayNumber(count)} / {displayNumber(ids.length)}
                </span>
              </label>
              <div className="ad-choice-grid">{ids.map(option)}</div>
            </div>
          );
        })}
      </div>
      <div className="ad-choice-count">
        <span aria-live="polite">{t("admin.choicesSelected", { count: checked.size })}</span>
        <div className="ad-choice-actions">
          <Button
            size="sm"
            disabled={!selected.length}
            onClick={() => {
              setReviewing(!reviewing);
              setQuery("");
            }}
          >
            {t(reviewing ? "admin.showChoices" : "admin.reviewChoices")}
          </Button>
          <Button size="sm" variant="filled" onClick={close}>
            {t("workspace.share.done")}
          </Button>
        </div>
      </div>
    </>
  );
}

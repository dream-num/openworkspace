import { useFormFactor } from "@open-workspace/client-core/form-factor";
import { useT } from "@open-workspace/client-core/i18n";
import { composing } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { DateRangeFields } from "@open-workspace/client-core/ui/DateRangeField";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { Search } from "@open-workspace/client-core/ui/icons";
import { Select } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { emptyFileQuery, formatFileQuery, splitSearchWords } from "@open-workspace/core/file-query";
import type { FileLocation, FileQuery } from "@open-workspace/core/file-query";
import { useId, useRef, useState } from "react";
import type { FormEvent } from "react";
import { lastIncludedDay, modifiedRange, plainDate, presetOf, presetRange } from "./search";

/*
 * Advanced search (DS1), the reference product's dialog with what the workspace has: type, owner, the words of the
 * file, the words of its name, its place, Trash and the star, the days it changed and its label. It writes the same
 * query as the chips, so what it finds is what drive.file.search finds for a program.
 */

type Choice = { id: string; label: string };
const dateChoices = ["any", "today", "yesterday", "week", "month", "quarter", "custom"] as const;
type DateChoice = (typeof dateChoices)[number];

function rangeOf(choice: DateChoice, now = new Date()): Pick<FileQuery, "after" | "before"> {
  const day = (back: number) => plainDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() - back));
  if (choice === "today") return presetRange("today", now);
  if (choice === "yesterday") return { after: day(1), before: day(0) };
  if (choice === "week") return presetRange("week", now);
  if (choice === "month") return presetRange("month", now);
  if (choice === "quarter") return { after: day(90) };
  return {};
}

function choiceOf(query: FileQuery): DateChoice {
  if (!query.after && !query.before) return "any";
  const preset = presetOf(query);
  if (preset === "today" || preset === "week" || preset === "month") return preset;
  for (const choice of ["yesterday", "quarter"] as const) {
    const range = rangeOf(choice);
    if (range.after === query.after && range.before === query.before) return choice;
  }
  return "custom";
}

function useSearchDates(initial: FileQuery) {
  const [start, setStart] = useState(initial.after ?? "");
  const [end, setEnd] = useState(() => lastIncludedDay(initial.before));
  const invalid = Boolean(start && end && start > end);
  function onRange(first: string, last: string) {
    setStart(first);
    setEnd(last);
  }
  return { start, end, invalid, onRange };
}

function SearchDates({ start, end, invalid, onRange }: ReturnType<typeof useSearchDates>) {
  const t = useT();
  return (
    <div className="dr-advanced-dates">
      <DateRangeFields
        startLabel={t("drive.search.after")}
        endLabel={t("drive.search.before")}
        start={start}
        end={end}
        limitStart
        onRange={onRange}
      />
      {invalid && (
        <span role="alert" className="ow-ui-field-error">
          {t("drive.search.dateOrder")}
        </span>
      )}
    </div>
  );
}

export interface AdvancedSearchProps {
  initial: FileQuery;
  types: Choice[];
  owners: Choice[];
  sources: Choice[];
  labels: Choice[];
  onSearch(query: FileQuery): void;
  onClose(): void;
}

export default function AdvancedSearch({
  initial,
  types,
  owners,
  sources,
  labels,
  onSearch,
  onClose,
}: AdvancedSearchProps) {
  const t = useT();
  const id = useId();
  const wordsField = useRef<HTMLInputElement>(null);
  const desktop = useFormFactor() === "desktop";
  const [type, setType] = useState(initial.type ?? "");
  const [owner, setOwner] = useState(initial.owner ? `${initial.notOwner ? "-" : ""}${initial.owner}` : "");
  const [words, setWords] = useState(formatFileQuery({ ...emptyFileQuery(), words: initial.words }));
  const [name, setName] = useState(formatFileQuery({ ...emptyFileQuery(), words: initial.title }));
  const [location, setLocation] = useState<FileLocation | "">(initial.location ?? "");
  const [source, setSource] = useState(initial.source ?? "");
  const [trashed, setTrashed] = useState(Boolean(initial.trashed));
  const [starred, setStarred] = useState(Boolean(initial.starred));
  const [date, setDate] = useState<DateChoice>(choiceOf(initial));
  const dates = useSearchDates(initial);
  const [label, setLabel] = useState(initial.label ?? "");
  const invalidRange = date === "custom" && dates.invalid;

  function reset() {
    setWords("");
    setName("");
    setType("");
    setOwner("");
    setLocation("");
    setSource("");
    setLabel("");
    setDate("any");
    dates.onRange("", "");
    setTrashed(false);
    setStarred(false);
    if (desktop) wordsField.current?.focus();
  }
  function submit(event: FormEvent) {
    event.preventDefault();
    if (invalidRange) return;
    const range = date === "custom" ? modifiedRange(dates.start, dates.end) : rangeOf(date);
    onSearch({
      words: splitSearchWords(words),
      title: splitSearchWords(name),
      ...(type ? { type } : {}),
      ...(owner ? { owner: owner.replace(/^-/, ""), ...(owner.startsWith("-") ? { notOwner: true } : {}) } : {}),
      ...(location ? { location } : {}),
      ...(trashed ? { trashed } : {}),
      ...(starred ? { starred } : {}),
      ...(source ? { source } : {}),
      ...(range.after ? { after: range.after } : {}),
      ...(range.before ? { before: range.before } : {}),
      ...(label ? { label } : {}),
    });
  }
  const extraType = type && !types.some((choice) => choice.id === type) ? type : undefined;
  const extraOwner =
    owner && owner !== "me" && owner !== "-me" && !owners.some((choice) => choice.id === owner) ? owner : undefined;
  const extraOwnerLabel = extraOwner
    ? extraOwner.startsWith("-")
      ? t("drive.search.notOwnedBy", {
          name: owners.find((entry) => entry.id === extraOwner.slice(1))?.label ?? extraOwner.slice(1),
        })
      : extraOwner
    : undefined;
  const extraLabel = label && !labels.some((choice) => choice.id === label) ? label : undefined;
  const extraSource = source && !sources.some((choice) => choice.id === source) ? source : undefined;
  const showLabels = labels.length > 0 || Boolean(extraLabel);

  return (
    <Dialog
      open
      title={t("drive.search.advanced")}
      className="dr-advanced"
      closeLabel={t("workspace.close")}
      onOpenChange={onClose}
      initialFocus={desktop ? wordsField : undefined}
      actions={
        <>
          <Button onClick={reset}>{t("drive.search.reset")}</Button>
          <Button type="submit" form={id} variant="filled" icon={Search} disabled={invalidRange}>
            {t("drive.search")}
          </Button>
        </>
      }
    >
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Enter must not submit this form during IME composition in a child field. */}
      <form
        id={id}
        onSubmit={submit}
        data-testid="drive-advanced-search"
        onKeyDown={(event) => {
          if (event.key === "Enter" && composing(event)) event.preventDefault();
        }}
      >
        <TextField
          label={t("drive.search.hasTheWords")}
          inputRef={wordsField}
          type="text"
          value={words}
          placeholder={t("drive.search.hasTheWordsHint")}
          onChange={(event) => setWords(event.target.value)}
        />
        <TextField
          label={t("drive.search.itemName")}
          type="text"
          value={name}
          placeholder={t("drive.search.itemNameHint")}
          onChange={(event) => setName(event.target.value)}
        />
        <div className="dr-advanced-pair">
          <Select label={t("drive.type")} value={type} onChange={(event) => setType(event.target.value)}>
            <option value="">{t("drive.search.any")}</option>
            {types.map((choice) => (
              <option key={choice.id} value={choice.id}>
                {choice.label}
              </option>
            ))}
            {extraType && <option value={extraType}>{extraType}</option>}
          </Select>
          <Select label={t("drive.search.owner")} value={owner} onChange={(event) => setOwner(event.target.value)}>
            <option value="">{t("drive.search.anyone")}</option>
            <option value="me">{t("drive.search.ownedByMe")}</option>
            <option value="-me">{t("drive.search.notOwnedByMe")}</option>
            {owners.map((choice) => (
              <option key={choice.id} value={choice.id}>
                {choice.label}
              </option>
            ))}
            {extraOwner && <option value={extraOwner}>{extraOwnerLabel}</option>}
          </Select>
        </div>
        <div className="dr-advanced-pair">
          <Select
            label={t("drive.search.location")}
            value={location}
            onChange={(event) => setLocation(event.target.value as FileLocation | "")}
          >
            <option value="">{t("drive.search.anywhere")}</option>
            <option value="my-files">{t("drive.myFiles")}</option>
            <option value="shared-with-me">{t("drive.page.shared")}</option>
            <option value="shared-drives">{t("drive.page.projects")}</option>
          </Select>
          <Select
            label={t("drive.search.dateModified")}
            value={date}
            onChange={(event) => setDate(event.target.value as DateChoice)}
          >
            {dateChoices.map((choice) => (
              <option key={choice} value={choice}>
                {t(`drive.search.date.${choice}`)}
              </option>
            ))}
          </Select>
        </div>
        {date === "custom" && <SearchDates {...dates} />}
        {(initial.source || showLabels) && (
          <div className="dr-advanced-pair">
            {initial.source && (
              <Select
                label={t("drive.search.source")}
                value={source}
                onChange={(event) => setSource(event.target.value)}
              >
                <option value="">{t("drive.search.any")}</option>
                {sources.map((choice) => (
                  <option key={choice.id} value={choice.id}>
                    {choice.label}
                  </option>
                ))}
                {extraSource && <option value={extraSource}>{extraSource}</option>}
              </Select>
            )}
            {showLabels && (
              <Select label={t("drive.labels.filter")} value={label} onChange={(event) => setLabel(event.target.value)}>
                <option value="">{t("drive.search.any")}</option>
                {labels.map((choice) => (
                  <option key={choice.id} value={choice.id}>
                    {choice.label}
                  </option>
                ))}
                {extraLabel && <option value={extraLabel}>{extraLabel}</option>}
              </Select>
            )}
          </div>
        )}
        <div className="dr-advanced-checks">
          <label>
            <Checkbox checked={trashed} onChange={(event) => setTrashed(event.target.checked)} />
            {t("drive.search.inTrash")}
          </label>
          <label>
            <Checkbox checked={starred} onChange={(event) => setStarred(event.target.checked)} />
            {t("drive.starred")}
          </label>
        </div>
      </form>
    </Dialog>
  );
}

/** The Modified filter's custom range: both days shown are included. */
export function DateRangeDialog({
  initial,
  onApply,
  onClose,
}: {
  initial: FileQuery;
  onApply(range: Pick<FileQuery, "after" | "before">): void;
  onClose(): void;
}) {
  const t = useT();
  const id = useId();
  const dates = useSearchDates(initial);
  const canApply = Boolean(dates.start || dates.end) && !dates.invalid;
  return (
    <Dialog
      open
      title={t("drive.search.customRange")}
      className="dr-advanced dr-date-range"
      closeLabel={t("workspace.close")}
      onOpenChange={onClose}
      actions={
        <>
          <Button onClick={() => dates.onRange("", "")}>{t("drive.search.clearAll")}</Button>
          <Button variant="outlined" onClick={onClose}>
            {t("workspace.cancel")}
          </Button>
          <Button type="submit" form={id} variant="filled" disabled={!canApply}>
            {t("drive.search.apply")}
          </Button>
        </>
      }
    >
      <form
        id={id}
        onSubmit={(event) => {
          event.preventDefault();
          if (canApply) onApply(modifiedRange(dates.start, dates.end));
        }}
      >
        <SearchDates {...dates} />
      </form>
    </Dialog>
  );
}

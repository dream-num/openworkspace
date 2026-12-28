import { FILE_LOCATIONS } from "@open-workspace/core/file-query";
import type { FileLocation } from "@open-workspace/core/file-query";
import { FILE_RESOURCE_TYPE, isContainer } from "@open-workspace/core/files";
import { passageFields } from "@open-workspace/core/knowledge";
import type { PassageField } from "@open-workspace/core/knowledge";
import { createElement, useMemo, useRef } from "react";
import type { ReactNode } from "react";
import { appById, appName, describe, fileKinds } from "./apps";
import { useFormFactor } from "./formFactor";
import { useLocale, useT } from "./i18n";
import { displayLocalField } from "./localization";
import type { WorkspaceFile } from "./model";
import { byName } from "./names";
import { datePresets, defaults } from "./search-filters";
import type { DatePreset, SearchFilters } from "./search-filters";
import { ProductIcon } from "./shell";
import { composing } from "./text";
import { DateRangeFields } from "./ui/DateRangeField";
import {
  CalendarDays,
  Check,
  ChevronDown,
  File,
  FileArchive,
  FileAudio,
  FileImage,
  FileType,
  Folder,
  LayoutGrid,
  SlidersHorizontal,
  Star,
  Video,
  X,
} from "./ui/icons";
import { Menu } from "./ui/Menu.tsx";
import { Select } from "./ui/Select";
import { TextField } from "./ui/TextField";
import { uploadIcon } from "./uploads";

export interface SearchSource {
  type: string;
  module: string;
}
const sourceModuleMessages: Record<string, string> = {
  minutes: "workspace.search.source.minutes",
  transcription: "workspace.search.source.transcription",
  todos: "workspace.search.source.todos",
};

export function sourceLabel(module: string, type: string, t: (id: string) => string): string {
  if (module === "automation" && type.endsWith(".externalRef")) return t("workspace.search.source.externalRecords");
  if (module === "projects" && type.endsWith(".policy")) return t("workspace.search.source.policies");
  const app = appById(module);
  if (app) return appName(app);
  const messageId = sourceModuleMessages[module];
  return messageId ? t(messageId) : module;
}

const fieldLabels: Record<PassageField, string> = {
  body: "workspace.search.fields.body",
  formula: "workspace.search.fields.formula",
  chart: "workspace.search.fields.chart",
  namedRange: "workspace.search.fields.namedRange",
  comment: "workspace.search.fields.comment",
  record: "workspace.search.fields.record",
};
const dateLabels: Record<DatePreset, string> = {
  any: "workspace.search.anyTime",
  today: "workspace.search.today",
  week: "workspace.search.past7Days",
  month: "workspace.search.past30Days",
  custom: "workspace.search.customDates",
};
const locations: Record<FileLocation, string> = {
  "my-files": "workspace.myFiles",
  "shared-with-me": "workspace.search.sharedWithMe",
  "shared-drives": "workspace.search.sharedDrives",
};
const otherTypes = {
  image: ["workspace.search.images", FileImage],
  video: ["workspace.search.video", Video],
  audio: ["workspace.search.audio", FileAudio],
  archive: ["workspace.search.archive", FileArchive],
  folder: ["workspace.kind.folder.plural", Folder],
  file: ["workspace.search.otherFiles", File],
} as const;

export function FileMark({ kind, file }: { kind: string; file?: WorkspaceFile }) {
  if (file?.kind === "upload") {
    const Upload = uploadIcon(file);
    return createElement(Upload, { size: 20, "aria-hidden": true });
  }
  if (isContainer(kind)) return <Folder size={20} filled aria-hidden />;
  if (Object.hasOwn(otherTypes, kind)) {
    const Icon = otherTypes[kind as keyof typeof otherTypes][1];
    return <Icon size={20} aria-hidden />;
  }
  return <ProductIcon kind={kind} size={20} />;
}

export const sourceIcon = (module: string) =>
  module === "todos"
    ? "tasks"
    : module === "minutes" || module === "transcription"
      ? "meet"
      : module === "automation"
        ? "flows"
        : module;

function Choice({ icon, label, selected }: { icon?: ReactNode; label: string; selected: boolean }) {
  return (
    <span className="ws-choice">
      {icon}
      {label}
      {selected && <Check size={18} aria-hidden />}
    </span>
  );
}

function Sources({ sources, type, onSelect }: { sources: SearchSource[]; type: string; onSelect(type: string): void }) {
  const t = useT();
  const mobile = useFormFactor() === "mobile";
  const primary = ["drive", "calendar", "chat", "mail", "todos", "contacts"].slice(0, mobile ? 2 : 6);
  const tabs = primary.flatMap((id) => sources.filter((source) => source.module === id));
  const more = sources.filter((source) => !tabs.includes(source));
  const selected = more.find((source) => source.type === type);
  const label = (source: SearchSource) => sourceLabel(source.module, source.type, t);
  const mark = (source: SearchSource) => <ProductIcon kind={sourceIcon(source.module)} size={18} />;
  return (
    <fieldset className="ow-group ws-apps" aria-label={t("workspace.search.appFilters")}>
      <button type="button" aria-pressed={!type} onClick={() => onSelect("")}>
        <LayoutGrid size={18} aria-hidden />
        {t("workspace.search.allSources")}
      </button>
      {tabs.map((source) => (
        <button
          key={source.type}
          type="button"
          aria-pressed={source.type === type}
          onClick={() => onSelect(type === source.type ? "" : source.type)}
        >
          {mark(source)}
          {label(source)}
        </button>
      ))}
      {more.length > 0 && (
        <Menu
          align="start"
          triggerClassName={selected ? "ws-selected" : ""}
          trigger={
            <>
              {selected ? (
                <>
                  {mark(selected)}
                  {label(selected)}
                </>
              ) : (
                t("workspace.search.moreApps")
              )}
              <ChevronDown size={16} aria-hidden />
            </>
          }
          entries={more.map((source) => ({
            id: source.type,
            label: <Choice icon={mark(source)} label={label(source)} selected={source === selected} />,
            onSelect: () => onSelect(source.type),
          }))}
        />
      )}
    </fieldset>
  );
}

interface Props {
  sources: SearchSource[];
  files?: WorkspaceFile[];
  filters: SearchFilters;
  advanced: boolean;
  setAdvanced(open: boolean): void;
  update(next: Partial<SearchFilters>): void;
  zone: string;
}

export function SearchControls({ sources, files, filters, advanced, setAdvanced, update, zone }: Props) {
  const t = useT();
  const locale = useLocale();
  const toggle = useRef<HTMLButtonElement>(null);
  const { type, date, field, person, kind, location, owner, starred, titleOnly, from, to } = filters;
  const drive =
    files && (!type || type === FILE_RESOURCE_TYPE) && sources.some((source) => source.type === FILE_RESOURCE_TYPE);
  const namesOnly = titleOnly || kind === "folder";
  const hasFilters = type || date !== "any" || person || field;
  const owners = useMemo(() => {
    const names = new Map<string, string>();
    for (const { owner } of files ?? []) {
      if (owner?.name && !owner.me) names.set(owner.id, owner.name);
    }
    return [...names].map(([id, name]) => ({ id, name })).sort(byName(locale));
  }, [files, locale]);
  const ownerLabel =
    owner === "me"
      ? t("workspace.owner.me")
      : owner === "-me"
        ? t("workspace.owner.others")
        : owners.find((entry) => entry.id === owner)?.name;
  const types = fileKinds()
    .filter((entry) => entry.creatable !== false)
    .map((entry) => ({ id: entry.id, label: describe(entry.id).plural }));
  for (const [id, [message]] of Object.entries(otherTypes)) types.push({ id, label: t(message) });
  const kindLabel = types.find((entry) => entry.id === kind)?.label;
  const chip = (active: boolean) => (active ? "ws-chip ws-selected" : "ws-chip");
  const applied = (label: string, clear: Partial<SearchFilters>) => (
    <button
      type="button"
      className="ws-chip ws-selected"
      aria-label={t("workspace.search.remove", { label })}
      onClick={() => update(clear)}
    >
      <bdi>{label}</bdi>
      <X size={16} aria-hidden />
    </button>
  );
  return (
    <>
      <Sources sources={sources} type={type} onSelect={(type) => update({ type })} />
      <fieldset className="ow-group ws-chip-row" aria-label={t("workspace.search.filters")}>
        {drive && (
          <Menu
            align="start"
            triggerClassName={chip(Boolean(kind))}
            trigger={
              <>
                {kind ? <FileMark kind={kind} /> : <FileType size={18} aria-hidden />}
                {kindLabel ?? t("workspace.search.fileType")}
                <ChevronDown size={16} aria-hidden />
              </>
            }
            entries={[{ id: "", label: t("workspace.search.anyType") }, ...types].map((entry) => ({
              id: entry.id,
              label: (
                <Choice
                  icon={entry.id && <FileMark kind={entry.id} />}
                  label={entry.label}
                  selected={entry.id === kind}
                />
              ),
              onSelect: () => update({ kind: entry.id }),
            }))}
          />
        )}
        <Menu
          align="start"
          triggerClassName={chip(date !== "any")}
          trigger={
            <>
              <CalendarDays size={18} aria-hidden />
              {t(dateLabels[date])}
              <ChevronDown size={16} aria-hidden />
            </>
          }
          entries={datePresets.map((id) => ({
            id,
            label: <Choice label={t(dateLabels[id])} selected={date === id} />,
            onSelect() {
              update({ date: id });
              if (id === "custom") setAdvanced(true);
            },
          }))}
        />
        {drive && (
          <button
            type="button"
            className="ws-chip"
            aria-pressed={titleOnly}
            onClick={() => update({ titleOnly: !titleOnly })}
          >
            {titleOnly && <Check size={16} aria-hidden />}
            {t("workspace.search.titleOnly")}
          </button>
        )}
        <button
          type="button"
          ref={toggle}
          className="ws-chip"
          aria-expanded={advanced}
          onClick={() => setAdvanced(!advanced)}
        >
          <SlidersHorizontal size={18} aria-hidden />
          {t("workspace.search.advanced")}
        </button>
        {hasFilters && (
          <button type="button" className="text-button" onClick={() => update(defaults)}>
            {t("workspace.search.clearFilters")}
          </button>
        )}
      </fieldset>
      {advanced && (
        // oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- The filter container observes Escape from its child controls.
        <div
          className="ws-filters"
          onKeyDown={(event) => {
            if (event.key === "Escape" && !composing(event)) {
              event.stopPropagation();
              setAdvanced(false);
              toggle.current?.focus();
            }
          }}
        >
          <Select label={t("workspace.search.source")} value={type} onChange={(e) => update({ type: e.target.value })}>
            <option value="">{t("workspace.search.allSources")}</option>
            {sources.map((source) => (
              <option key={source.type} value={source.type}>
                {sourceLabel(source.module, source.type, t)}
              </option>
            ))}
          </Select>
          <TextField
            label={t("workspace.search.person")}
            placeholder={t("workspace.search.ownerPlaceholder")}
            disabled={namesOnly}
            value={person}
            onChange={(e) => update({ person: e.target.value })}
          />
          <Select
            label={t("workspace.search.field")}
            disabled={namesOnly}
            value={field}
            onChange={(e) => update({ field: e.target.value as PassageField | "" })}
          >
            <option value="">{t("workspace.search.all")}</option>
            {passageFields.map((id) => (
              <option key={id} value={id}>
                {t(fieldLabels[id])}
              </option>
            ))}
          </Select>
          <Select
            label={t("workspace.search.dateFilters")}
            value={date}
            onChange={(e) => update({ date: e.target.value as DatePreset })}
          >
            {datePresets.map((id) => (
              <option key={id} value={id}>
                {t(dateLabels[id])}
              </option>
            ))}
          </Select>
          {date === "custom" && (
            <DateRangeFields
              startLabel={t("workspace.search.from")}
              endLabel={t("workspace.search.to")}
              start={from}
              end={to}
              timeZone={zone}
              limitStart
              onRange={(from, to) => update({ from, to })}
            />
          )}
          {drive && (
            <>
              <Select
                label={t("workspace.search.fileType")}
                value={kind}
                onChange={(e) => update({ kind: e.target.value })}
              >
                <option value="">{t("workspace.search.anyType")}</option>
                {types.map((entry) => (
                  <option key={entry.id} value={entry.id}>
                    {entry.label}
                  </option>
                ))}
              </Select>
              <Select
                label={t("workspace.details.owner")}
                value={owner}
                onChange={(e) => update({ owner: e.target.value })}
              >
                <option value="">{t("workspace.owner.anyone")}</option>
                <option value="me">{t("workspace.owner.me")}</option>
                <option value="-me">{t("workspace.owner.others")}</option>
                {owners.map((entry) => (
                  <option key={entry.id} value={entry.id}>
                    {entry.name}
                  </option>
                ))}
              </Select>
              <Select
                label={t("workspace.details.location")}
                value={location}
                onChange={(e) => update({ location: e.target.value as FileLocation | "" })}
              >
                <option value="">{t("workspace.search.anywhere")}</option>
                {FILE_LOCATIONS.map((id) => (
                  <option key={id} value={id}>
                    {t(locations[id])}
                  </option>
                ))}
              </Select>
              <label className="ws-star">
                <input type="checkbox" checked={starred} onChange={(e) => update({ starred: e.target.checked })} />
                <Star size={18} aria-hidden />
                {t("workspace.search.starred")}
              </label>
            </>
          )}
          <div className="ws-actions">
            <button type="button" className="text-button" onClick={() => update(defaults)}>
              {t("workspace.search.reset")}
            </button>
            <button type="submit" className="primary">
              {t("workspace.search.run")}
            </button>
          </div>
        </div>
      )}
      {!advanced && (
        <div className="ws-options">
          {person && applied(person, { person: "" })}
          {field && applied(t(fieldLabels[field]), { field: "" })}
          {ownerLabel && applied(ownerLabel, { owner: "" })}
          {location && applied(t(locations[location]), { location: "" })}
          {starred && applied(t("workspace.search.starred"), { starred: false })}
          {from &&
            applied(t("workspace.search.after", { date: displayLocalField("date", from) ?? from }), {
              from: "",
              date: to ? "custom" : "any",
            })}
          {to &&
            applied(t("workspace.search.through", { date: displayLocalField("date", to) ?? to }), {
              to: "",
              date: from ? "custom" : "any",
            })}
        </div>
      )}
    </>
  );
}

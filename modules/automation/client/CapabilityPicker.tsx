import { Combobox } from "@base-ui/react/combobox";
import type { FlowFunction, FlowStarter } from "@open-workspace/automation-contracts";
import { connectorCalls } from "@open-workspace/automation-contracts/connectors";
import { useSession } from "@open-workspace/client-core/account";
import { AgentEntryMark } from "@open-workspace/client-core/AgentEntryMark";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText, ProductIcon } from "@open-workspace/client-core/shell";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import {
  Bell,
  Bolt,
  Check,
  ChevronDown,
  Clock3,
  GitBranch,
  Hand,
  Repeat,
  Search,
  ShieldCheck,
  Star,
} from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { useLayoutEffect, useId, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, RefObject } from "react";
import { api, useLoaded } from "./api";
import { appGroup, catalog, rank, types } from "./discovery";
import type { Entry } from "./discovery";
import { appOfModule } from "./FlowMarks";
import { availabilityHint } from "./labels";
import type { Suggestion } from "./suggestions";

const icons = {
  checkIf: GitBranch,
  loop: Repeat,
  filter: GitBranch,
  wait: Clock3,
  listen: Bell,
  try: ShieldCheck,
  event: Bell,
  webhook: Bell,
};
const pageSize = 36;

/** Personal shortcuts only store opaque IDs. Always intersect with the current caller's catalog. */
export function useShortcuts(list: "flows" | "capabilities" | "recent") {
  const principal = useSession()?.principal;
  const key = JSON.stringify(["flows", principal?.workspace?.id, principal?.user.id, list]);
  const [saved, setSaved] = useState<{ key: string; ids: string[] }>();
  const ids = useMemo(() => {
    if (saved?.key === key) return saved.ids;
    try {
      const value: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
      if (Array.isArray(value)) return value.filter((id): id is string => typeof id === "string");
    } catch {
      /* Storage may be disabled. */
    }
    return [];
  }, [key, saved]);
  const update = (id: string) => {
    const rest = ids.filter((value) => value !== id);
    const next = list === "recent" ? [id, ...rest].slice(0, 20) : ids.includes(id) ? rest : [...ids, id];
    setSaved({ key, ids: next });
    try {
      localStorage.setItem(key, JSON.stringify(next));
    } catch {
      /* Keep shortcuts for this view. */
    }
  };
  return { ids, update };
}

export function SearchField({
  label,
  value,
  onChange,
  focus,
  inputRef,
  onKeyDown,
}: {
  label: string;
  value: string;
  onChange(value: string): void;
  focus?: boolean;
  inputRef?: RefObject<HTMLInputElement | null>;
  onKeyDown?(event: KeyboardEvent<HTMLInputElement>): void;
}) {
  const fallback = useRef<HTMLInputElement>(null);
  const input = inputRef ?? fallback;
  useLayoutEffect(() => {
    if (focus) input.current?.focus();
  }, [focus, input]);

  return (
    <label className="fl-add-search">
      <Search size={18} />
      <input
        ref={input}
        type="search"
        aria-label={label}
        placeholder={label}
        value={value}
        onKeyDown={onKeyDown}
        onChange={(event) => onChange(event.target.value)}
      />
    </label>
  );
}

/** Group and search inside the popup. Only selecting a result changes the saved value. */
export function Filter({
  id,
  label,
  placeholder = label,
  value,
  options,
  onChange,
  searchIds,
}: {
  id?: string;
  label: string;
  placeholder?: string;
  value: string;
  options: [value: string, label: string, group?: string][];
  onChange(value: string): void;
  searchIds?: boolean;
}) {
  const t = useT();
  const description = useId();
  const [group, setGroup] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  if (options.length <= 10)
    return (
      <SelectControl id={id} aria-label={label} value={value} onChange={(event) => onChange(event.target.value)}>
        <option value="">{placeholder}</option>
        {options.map(([key, title]) => (
          <option key={key} value={key}>
            {title}
          </option>
        ))}
      </SelectControl>
    );

  const groups = [...new Set(options.flatMap(([, , name]) => (name ? [name] : [])))];
  const grouped = groups.length > 1;
  const items = [
    { value: "", label: placeholder, group: undefined },
    ...options.map(([value, label, group]) => ({ value, label, group })),
  ];
  const selected = items.find((item) => item.value === value) ?? items[0];
  const active = grouped && groups.includes(group) ? group : "";
  const search = t("flows.catalog.searchOptions", { name: label });
  function chooseGroup(name: string) {
    setGroup(name);
    list.current?.scrollTo(0, 0);
    // A touch user can browse categories without opening the on-screen keyboard.
    if (window.matchMedia("(pointer: fine)").matches) input.current?.focus();
  }
  return (
    <Combobox.Root
      items={active ? items.filter((item) => item.group === active) : items}
      value={selected}
      autoHighlight
      onOpenChange={(open) => {
        if (!open) setGroup("");
      }}
      isItemEqualToValue={(a, b) => a.value === b.value}
      filter={(item, query) => {
        const text = searchIds ? item.label + " " + item.value : item.label;
        return text.toLowerCase().replaceAll("_", " ").includes(query.trim().toLowerCase().replaceAll("_", " "));
      }}
      onValueChange={(item) => {
        if (item && item.value !== value) onChange(item.value);
      }}
    >
      <Combobox.Trigger
        id={id}
        aria-label={label}
        aria-describedby={description}
        className="fl-choice-trigger"
        title={selected.label}
      >
        <span id={description}>{selected.label}</span>
        <ChevronDown size={18} />
      </Combobox.Trigger>
      <Combobox.Portal>
        <Combobox.Positioner className="fl-choice-layer" align="start" sideOffset={4}>
          <Combobox.Popup className={grouped ? "fl-choice-popup grouped" : "fl-choice-popup"}>
            <div className="fl-add-search">
              <Search size={18} />
              <Combobox.Input ref={input} aria-label={search} placeholder={search} />
            </div>
            {grouped && (
              <fieldset className="ow-group fl-category-filter fl-choice-groups" aria-label={t("flows.groups.label")}>
                {["", ...groups].map((name) => (
                  <button key={name} type="button" aria-pressed={name === active} onClick={() => chooseGroup(name)}>
                    {name || t("flows.groups.all")}
                  </button>
                ))}
              </fieldset>
            )}
            <Combobox.Empty className="fl-empty">{t("flows.catalog.empty")}</Combobox.Empty>
            <Combobox.List ref={list} className="fl-choice-list">
              {(item: typeof selected) => (
                <Combobox.Item key={item.value} value={item} className="fl-choice-item">
                  <span>{item.label}</span>
                  {grouped && !active && item.group && (
                    <span aria-hidden="true" className="fl-choice-group">
                      {item.group}
                    </span>
                  )}
                  <Combobox.ItemIndicator>
                    <Check size={18} />
                  </Combobox.ItemIndicator>
                </Combobox.Item>
              )}
            </Combobox.List>
          </Combobox.Popup>
        </Combobox.Positioner>
      </Combobox.Portal>
    </Combobox.Root>
  );
}

const noEvents: FlowStarter[] = [];

export function CapabilityPicker({
  functions,
  starters = noEvents,
  library,
  includeWebhooks,
  suggestions,
  mode,
  searchRef,
  compact,
  onChoose,
}: {
  searchRef?: RefObject<HTMLInputElement | null>;
  compact?: boolean;
  functions?: FlowFunction[];
  starters?: FlowStarter[];
  library?: boolean;
  includeWebhooks?: boolean;
  suggestions?: Map<string, Suggestion>;
  mode?: "goal" | "results";
  onChoose(entry: Entry): void;
}) {
  const t = useT();
  const canConnect = functions?.some(
    (fn) =>
      (fn.id === connectorCalls.read.id || fn.id === connectorCalls.write.id) && fn.availability.state === "ready",
  );
  const connections = useLoaded(
    async (signal) => (canConnect ? api.connectorChoices(signal) : undefined),
    [canConnect],
  );
  const entries = useMemo(
    () =>
      catalog(
        functions,
        starters,
        t,
        canConnect ? connections.value : undefined,
        library || includeWebhooks,
        includeWebhooks && !library,
      ),
    [functions, starters, t, canConnect, connections.value, library, includeWebhooks],
  );
  const favorites = useShortcuts("capabilities");
  const recent = useShortcuts("recent");
  const [query, setQuery] = useState("");
  const [app, setApp] = useState("");
  const [type, setType] = useState("");
  const [view, setView] = useState("");
  const [limit, setLimit] = useState(pageSize);
  const [filtersOpen, setFiltersOpen] = useState(false);
  const searchInput = useRef<HTMLInputElement>(null);
  const input = searchRef ?? searchInput;
  const list = useRef<HTMLDivElement>(null);
  const reset = () => {
    setQuery("");
    setApp("");
    setType("");
    setView("");
    setLimit(pageSize);
  };
  const words = query.trim().toLowerCase();
  const apps = useMemo(() => {
    const counts = new Map<string, { product?: string; group: string; events: number; steps: number }>();
    for (const { app, choice, type } of entries) {
      if (!app) continue;
      if (!counts.has(app)) {
        const module =
          choice.kind === "event" ? choice.starter.module : choice.kind === "call" ? choice.fn.id.split(".")[0] : "";
        const external = choice.kind === "webhook" || (choice.kind === "call" && choice.operation);
        counts.set(app, {
          product: external ? undefined : appOfModule(module)?.id,
          group: external ? "flows.catalog.connections" : appGroup(module),
          events: 0,
          steps: 0,
        });
      }
      const count = counts.get(app)!;
      if (type === "event") count.events++;
      else count.steps++;
    }
    return [...counts].sort(([, a], [, b]) => b.events + b.steps - a.events - a.steps);
  }, [entries]);
  const [expanded, setExpanded] = useState(false);
  const promoted = useMemo(() => {
    if (!suggestions?.size || words || app || type || view) return [];
    const ready = new Set(
      entries
        .filter(({ choice }) => choice.kind !== "call" || choice.fn.availability.state === "ready")
        .map((entry) => entry.id),
    );
    return [...suggestions.keys()].filter((id) => ready.has(id)).slice(0, 3);
  }, [suggestions, entries, words, app, type, view]);
  const results = useMemo(() => {
    const matches: { entry: Entry; score: number }[] = [];
    const logic = t(types.logic);
    for (const entry of entries) {
      if (app && entry.app !== app) continue;
      if (type && entry.type !== type) continue;
      if (view === "common" && !entry.common) continue;
      if (view === "favorites" && !favorites.ids.includes(entry.id)) continue;
      const position = recent.ids.indexOf(entry.id);
      if (view === "recent" && position < 0) continue;
      const score = rank(entry, words);
      if (score < 0) continue;
      let order = score;
      if (!words) {
        const suggested = promoted.indexOf(entry.id);
        if (suggested >= 0) order = suggested - promoted.length;
        else if (view === "recent") order = position;
        else if (entry.type === "ai" || entry.group === logic) order = 0;
        else order = entry.common ? 1 : 2;
      }
      matches.push({ entry, score: order });
    }
    return matches.sort((a, b) => a.score - b.score);
  }, [entries, words, type, app, view, favorites.ids, recent.ids, promoted, t]);
  const groups = new Map<string, Entry[]>();
  const flat = Boolean(words) || view === "recent";
  for (const { entry } of results.slice(0, limit)) {
    const group = promoted.includes(entry.id)
      ? t(mode === "results" ? "flows.suggest.results" : "flows.suggest.title")
      : flat
        ? ""
        : entry.group;
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group)!.push(entry);
  }
  const search = library
    ? "flows.catalog.search"
    : functions && !includeWebhooks
      ? "flows.add.search"
      : "flows.catalog.searchEvents";
  function navigate(event: KeyboardEvent<HTMLElement>) {
    if (
      event.nativeEvent.isComposing ||
      event.nativeEvent.keyCode === 229 ||
      event.altKey ||
      event.ctrlKey ||
      event.metaKey ||
      event.shiftKey
    )
      return;
    const target = event.target;
    if (target === input.current && event.key === "Enter") {
      // A disabled first match must never select a different operation.
      event.preventDefault();
      if (words) list.current?.querySelector<HTMLButtonElement>(".fl-option")?.click();
      return;
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    const buttons = Array.from(list.current?.querySelectorAll<HTMLButtonElement>(".fl-option:enabled") ?? []);
    const index = buttons.findIndex((button) => button === target);
    if (index < 0 && target !== input.current) return;
    event.preventDefault();
    if (event.key === "ArrowDown") buttons[index + 1]?.focus();
    else if (index === 0) input.current?.focus();
    else buttons.at(index < 0 ? -1 : index - 1)?.focus();
  }
  return (
    <>
      {!mode && (
        <>
          <SearchField
            label={t(search)}
            value={query}
            onChange={(value) => {
              setQuery(value);
              setLimit(pageSize);
            }}
            focus={!library && !searchRef}
            inputRef={input}
            onKeyDown={navigate}
          />
          {(!compact || filtersOpen) && (
            <div className="fl-filters fl-catalog-filters">
              <Filter
                label={t("flows.catalog.apps")}
                value={app}
                options={apps.map(([name, { group }]) => [name, name, t(group)])}
                onChange={(value) => {
                  setApp(value);
                  setLimit(pageSize);
                }}
              />
              {functions && !includeWebhooks && (
                <Filter
                  label={t("flows.catalog.types")}
                  value={type}
                  options={Object.entries(types)
                    .filter(([key]) => library || key !== "event")
                    .map(([key, label]) => [key, t(label)])}
                  onChange={(value) => {
                    setType(value);
                    setLimit(pageSize);
                  }}
                />
              )}
              <Filter
                label={t("flows.catalog.all")}
                value={view}
                options={[
                  ["common", t("flows.catalog.common")],
                  ["recent", t("flows.catalog.recent")],
                  ["favorites", t("flows.catalog.favorites")],
                ]}
                onChange={(value) => {
                  setView(value);
                  setLimit(pageSize);
                }}
              />
            </div>
          )}
        </>
      )}
      {library && !words && !app && !type && !view && (
        <section className="fl-catalog-apps" aria-label={t("flows.catalog.apps")}>
          {apps.slice(0, expanded ? apps.length : 6).map(([name, { product, events, steps }]) => (
            <button
              key={name}
              type="button"
              className="fl-app-choice"
              onClick={() => {
                setApp(name);
                setLimit(pageSize);
              }}
            >
              <span className="fl-option-title">
                {product && <ProductIcon kind={product} size={20} />}
                {name}
              </span>
              <span className="fl-option-line">{t("flows.catalog.counts", { events, steps })}</span>
            </button>
          ))}
          {apps.length > 6 && (
            <button
              type="button"
              className="fl-text-button"
              aria-expanded={expanded}
              onClick={() => setExpanded(!expanded)}
            >
              {t(expanded ? "flows.catalog.lessApps" : "flows.catalog.moreApps")}
            </button>
          )}
        </section>
      )}
      {canConnect &&
        (connections.error ? (
          <div role="alert" className="fl-field-problem">
            {errorText(connections.error)}
            <button type="button" className="fl-text-button" onClick={() => void connections.reload()}>
              {t("flows.catalog.retryConnections")}
            </button>
          </div>
        ) : (
          !connections.value && <LoadingBar label={t("flows.loading")} />
        ))}
      <div className="fl-catalog-count">
        <output>
          {results.length
            ? t("flows.catalog.results", { count: results.length })
            : canConnect && !connections.value && !connections.error
              ? null
              : t(search === "flows.add.search" ? "flows.add.noMatches" : "flows.catalog.empty")}
        </output>
        {(app || type || view || query) && (
          <button type="button" className="fl-text-button" onClick={reset}>
            {t("flows.activity.clearFilters")}
          </button>
        )}
        {compact && (
          <button
            type="button"
            className="fl-text-button"
            aria-expanded={filtersOpen}
            onClick={() => setFiltersOpen(!filtersOpen)}
          >
            {t("flows.add.filters")}
            <ChevronDown size={16} />
          </button>
        )}
      </div>
      {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- Arrow navigation is delegated from the currently focused capability button. */}
      <div className="fl-add-list" ref={list} onKeyDown={navigate} key={JSON.stringify([app, type, words, view, mode])}>
        {[...groups].map(([group, items]) => (
          <section key={group} aria-label={group || undefined}>
            {group && <h3>{group}</h3>}
            {items.map((entry) => {
              const { choice, id, label, hint } = entry;
              const fn = choice.kind === "call" ? choice.fn : undefined;
              const suggestion = promoted.includes(id) ? suggestions?.get(id) : undefined;
              const reason = suggestion?.reason;
              const line = fn ? availabilityHint(fn, t, hint) : hint;
              const Icon =
                choice.kind !== "call"
                  ? icons[choice.kind]
                  : choice.watch
                    ? Bell
                    : entry.type === "ai"
                      ? AgentEntryMark
                      : entry.type === "human"
                        ? Hand
                        : entry.type === "wait"
                          ? Clock3
                          : Bolt;
              const marked = favorites.ids.includes(id);
              const category = t(types[entry.type]);
              const meta = [
                (flat || reason) && (choice.kind === "call" && choice.operation ? entry.group : entry.app),
                fn && (reason || entry.group !== category) && category,
              ]
                .filter(Boolean)
                .join(" · ");
              return (
                <div className="fl-choice" key={id}>
                  <button
                    type="button"
                    className="fl-option"
                    title={line}
                    disabled={!library && fn && fn.availability.state !== "ready"}
                    onClick={() => {
                      if (!library) recent.update(id);
                      // Only bind a list the person actually saw in the suggested step.
                      if (suggestion?.list && (choice.kind === "loop" || choice.kind === "filter")) {
                        onChoose({ ...entry, choice: { ...choice, list: suggestion.list } });
                      } else onChoose(entry);
                    }}
                  >
                    <span className="fl-option-title">
                      <Icon size={18} />
                      {label}
                    </span>
                    <span className="fl-option-line">{reason ?? line.split(". ")[0]}</span>
                    {meta && <span className="fl-option-meta">{meta}</span>}
                  </button>
                  <IconButton
                    size="sm"
                    icon={Star}
                    active={marked}
                    aria-pressed={marked}
                    label={t("flows.catalog.favorite", { name: label })}
                    onClick={() => favorites.update(id)}
                  />
                </div>
              );
            })}
          </section>
        ))}
        {results.length > limit && (
          <button type="button" className="fl-text-button" onClick={() => setLimit(limit + pageSize)}>
            {t("flows.catalog.more")}
          </button>
        )}
      </div>
    </>
  );
}

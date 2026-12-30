import { Combobox } from "@base-ui/react/combobox";
import { useId, useRef, useState } from "react";
import { useT } from "../i18n";
import { embedded, UserText } from "../text";
import { Chip } from "./Chip";
import { IconButton } from "./IconButton";
import { Check, ChevronDown, Search, X } from "./icons";
import { SelectControl } from "./Select";
import "./searchable-select.css";

interface SearchableOption {
  value: string;
  label: string;
  detail?: string;
  /** Options without a source (such as a default choice) are available in every source. */
  source?: { id: string; name: string };
}

interface SearchableSelectProps {
  label: string;
  value: string;
  options: SearchableOption[];
  onChange(value: string): void;
  disabled?: boolean;
  className?: string;
}

/** Keep the search and source local to the open picker. Only a choice changes the form. */
export function SearchableSelect({ label, value, options, onChange, disabled, className = "" }: SearchableSelectProps) {
  const t = useT();
  const description = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [filterSource, setFilterSource] = useState<string>();
  const sources = new Map<string, string>();
  const names = new Set<string>();
  const repeated = new Set<string>();
  for (const { source } of options) {
    if (!source || sources.has(source.id)) continue;
    sources.set(source.id, source.name);
    if (names.has(source.name)) repeated.add(source.name);
    names.add(source.name);
  }
  const grouped = sources.size > 1;
  function sourceName(id: string) {
    const name = sources.get(id)!;
    return repeated.has(name) ? `${embedded(name)} · ${id}` : embedded(name);
  }
  function title(item: SearchableOption) {
    return item.source ? `${embedded(item.label)} · ${sourceName(item.source.id)}` : item.label;
  }

  // As in Studio's catalog, a short list needs no extra filtering controls.
  if (!grouped && options.length <= 10)
    return (
      <SelectControl
        aria-label={label}
        className={className}
        disabled={disabled}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      >
        {options.map((item) => (
          <option key={item.value} value={item.value}>
            {title(item)}
          </option>
        ))}
      </SelectControl>
    );

  const selected = options.find((item) => item.value === value) ?? options[0];
  const current = selected.source?.id ?? sources.keys().next().value;
  const active = filterSource === "" || (filterSource && sources.has(filterSource)) ? filterSource : current;
  const items = grouped && active ? options.filter((item) => !item.source || item.source.id === active) : options;
  function switchSource(id: string) {
    setFilterSource(id);
    list.current?.scrollTo(0, 0);
    if (window.matchMedia("(pointer: fine)").matches) input.current?.focus();
  }
  return (
    <Combobox.Root
      items={items}
      value={selected}
      disabled={disabled}
      autoHighlight
      isItemEqualToValue={(a, b) => a.value === b.value}
      filter={(item, query) => {
        const text = [item.label, item.detail, item.source?.name].join(" ").toLowerCase();
        return query
          .trim()
          .toLowerCase()
          .split(/\s+/)
          .every((word) => text.includes(word));
      }}
      onOpenChange={(open) => {
        if (!open) setFilterSource(undefined);
      }}
      onValueChange={(item) => {
        if (!item || item.value === value) return;
        onChange(item.value);
        // Like a native select, notify the enclosing dialog of an edit only after a choice.
        trigger.current?.dispatchEvent(new Event("input", { bubbles: true }));
      }}
    >
      <Combobox.Trigger
        ref={trigger}
        aria-label={label}
        aria-describedby={description}
        className={`ow-choice-trigger ${className}`.trim()}
        title={title(selected)}
      >
        <span id={description}>{title(selected)}</span>
        <ChevronDown size={18} />
      </Combobox.Trigger>
      <Combobox.Portal>
        <Combobox.Positioner className="ow-choice-layer" align="start" sideOffset={4}>
          <Combobox.Popup className="ow-choice-popup" aria-label={label}>
            <div className="ow-choice-search">
              <Search size={18} />
              <Combobox.Input ref={input} aria-label={t("workspace.search")} placeholder={t("workspace.search")} />
              <Combobox.Clear render={<IconButton icon={X} label={t("workspace.clearSearch")} size="sm" />} />
            </div>
            {grouped && (
              <fieldset className="ow-group ow-choice-sources" aria-label={t("workspace.search.scope")}>
                {[...sources.keys(), ""].map((id) => (
                  <Chip key={id} selected={active === id} onClick={() => switchSource(id)}>
                    {id ? sourceName(id) : t("workspace.search.allSources")}
                  </Chip>
                ))}
              </fieldset>
            )}
            <Combobox.Empty className="ow-choice-empty">{t("workspace.admin.noMatches")}</Combobox.Empty>
            <Combobox.List ref={list} className="ow-choice-list" aria-label={label}>
              {(item: SearchableOption) => (
                <Combobox.Item key={item.value} value={item} className="ow-choice-item">
                  <span>
                    <UserText>{active ? item.label : title(item)}</UserText>
                    {item.detail && <UserText className="ow-choice-detail">{item.detail}</UserText>}
                  </span>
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

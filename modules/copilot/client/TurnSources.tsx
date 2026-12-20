import { useLayoutEffect, useRef } from "react";
import { useT } from "@open-workspace/client-core/i18n";
import { PassageLinks } from "@open-workspace/client-core/knowledge";
import { ProductIcon } from "@open-workspace/client-core/shell";
import { Layers, Link, X } from "@open-workspace/client-core/ui/icons";
import { externalRecordLocator } from "@open-workspace/core/resource";
import type { RunSourceCitation } from "@open-workspace/copilot-contracts";
import { sourceKey, sourceName, type SourceOption, type useTurnSources } from "./turn-sources";

type Sources = ReturnType<typeof useTurnSources>;

export function SourceIcon({ option, size = 20 }: { option?: SourceOption; size?: number }) {
  if (option?.app) return <ProductIcon kind={option.app} size={size} menu/>;
  const Icon = option?.selection.kind === "connection" ? Link : option?.icon ?? Layers;
  return <Icon size={size}/>;
}

export function SelectedSources({ sources, disabled, picking }: { sources: Sources; disabled: boolean; picking: boolean }) {
  const t = useT();
  const strip = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const row = strip.current;
    if (row && row.scrollWidth > row.clientWidth) {
      row.scrollLeft = row.matches(":dir(rtl)") ? -row.scrollWidth : row.scrollWidth;
    }
  }, [sources.selected.length]);
  if (!sources.selected.length) return null;
  return <div ref={strip} className="cp-selected-sources" role="group" aria-label={t("copilot.source.selected")}>
    {sources.selected.map(selection => {
      const key = sourceKey(selection), option = sources.current(selection);
      const name = option ? sourceName(option) : t(sources.catalog ? "copilot.source.unavailable" : "copilot.loading");
      // The menu checkboxes offer the same toggle. Tab must land on a control that survives dismissal.
      return <button type="button" className="cp-selected-source" key={key} disabled={disabled} tabIndex={picking ? -1 : undefined}
        title={t("copilot.source.remove", { name })} aria-label={t("copilot.source.remove", { name })} onClick={() => sources.remove(selection)}>
        <SourceIcon option={option} size={16}/><span className="cp-source-name">{name}</span><X size={14}/>
      </button>;
    })}
  </div>;
}

export function SourceCitations({ citations, sources }: { citations?: RunSourceCitation[]; sources?: ReadonlyMap<string, SourceOption> }) {
  const t = useT();
  if (!citations?.length) return null;
  const passages = citations.flatMap(c => c.kind === "workspace" ? [c.passage] : []);
  const outside = citations.filter(c => c.kind === "connection");
  return <section className="cp-source-citations" aria-label={t("copilot.source.cited")}><h3>{t("copilot.source.cited")}</h3>
    {citations.filter(c => c.kind === "project").map(c => <div className="cp-project-evidence" key={c.projectId}>
      <a href={"#/projects/p/" + encodeURIComponent(c.projectId)}>{c.title}</a>
      {c.items.map((item, index) => <a key={index} href={item.href}>{item.label}</a>)}
    </div>)}
    {passages.length > 0 && <PassageLinks passages={passages} name={p => sources?.get(sourceKey({ kind: "workspace", type: p.resource.type }))?.name} newTab/>}
    {outside.length > 0 && <ul>{outside.map((c, i) => {
      const href = externalRecordLocator(c.href, true), id = externalRecordLocator(c.recordId);
      const account = sources?.get(sourceKey(c));
      const detail = [account ? sourceName(account) : c.operation, id !== href && id !== c.label ? id : undefined].filter(Boolean).join(" · ");
      return <li key={i}>{href ? <a href={href} target="_blank" rel="noopener noreferrer">{c.label}</a> : <span>{c.label}</span>}
        <small>{detail}</small></li>;
    })}</ul>}
  </section>;
}

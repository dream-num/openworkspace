import { useState } from "react";
import { STARTER_KINDS, type LibraryManagement, type LibraryType, type StarterKind } from "@open-workspace/core/document-management";
import { describe, kindById, templateText } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { SelectControl } from "@open-workspace/client-core/ui/Select";

export function useDestinations(library: LibraryManagement) {
  const t = useT();
  return [
    ...(library.organization ? [{ id: "organization", name: t("office.admin.library.organization") }] : []),
    ...(library.deployment ? [{ id: "deployment", name: t("office.admin.library.deployment") }] : []),
    ...library.departments.map(department => ({ id: `department/${department.id}`, name: department.name })),
  ];
}

export function TemplateTypes({ library, refresh }: { library: LibraryManagement; refresh: (created?: LibraryType) => Promise<void> }) {
  const t = useT();
  const locale = useLocale();
  const [editing, setEditing] = useState<LibraryType>();
  const [name, setName] = useState("");
  const [kind, setKind] = useState<StarterKind>("doc");
  const [starterIds, setStarterIds] = useState<string[]>([]);
  const [rank, setRank] = useState(100);
  const [target, setTarget] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const destinations = useDestinations(library);
  const selected = target || destinations[0]?.id;
  const groups = new Map<string, { id: string; name: string }[]>();
  const templates = kindById(kind)?.templates ?? [];
  for (const entry of templates) {
    if (!entry.category) continue;
    const group = groups.get(entry.category) ?? [];
    group.push({ id: entry.id, name: templateText(kind, entry, "name", locale) });
    groups.set(entry.category, group);
  }
  // A temporarily uninstalled editor must not leave assignments that cannot be cleared.
  const unavailable = editing?.starterIds?.filter(id => !templates.some(entry => entry.id === id && entry.category));
  if (unavailable?.length) groups.set("", unavailable.map(id => ({ id, name: id })));
  const assigned = new Map<string, string>();
  for (const type of library.types) {
    const destination = type.departmentId ? `department/${type.departmentId}` : type.scope;
    if (type.kind !== kind || type.id === editing?.id || destination !== selected) continue;
    for (const id of type.starterIds ?? []) assigned.set(id, type.name);
  }
  function choose(type?: LibraryType) {
    setEditing(type);
    setName(type?.name ?? "");
    setKind(type?.kind ?? "doc");
    setStarterIds(type?.starterIds ?? []);
    setRank(type?.position ?? 100);
    setTarget(type?.departmentId ? `department/${type.departmentId}` : type?.scope ?? "");
    setError("");
    setNotice("");
  }
  async function change(toggle?: LibraryType) {
    setError("");
    setNotice("");
    setBusy(true);
    try {
      const type = toggle ?? editing;
      const details = { name: name.trim(), position: rank, starterIds };
      const result = type
        ? await callCapability<LibraryType>("office.template.type.update", {
          id: type.id, expectedVersion: type.version, ...(toggle ? { archived: !toggle.archived } : details),
        })
        : await callCapability<LibraryType>("office.template.type.create", {
          ...details, kind, ...(selected.startsWith("department/")
            ? { scope: "department", departmentId: selected.slice("department/".length) }
            : { scope: selected }),
        });
      await refresh(!type ? result : undefined);
      choose();
      setNotice(t("office.admin.library.success"));
    } catch (err) {
      setError(t(errorText(err)));
    } finally {
      setBusy(false);
    }
  }

  return <section className="odm-section odm-types">
    <h2>{t("office.admin.library.manage")}</h2>
    <p className="odm-muted">{t("office.admin.library.help")}</p>
    {error && <p className="ad-error" role="alert">{error}</p>}
    {notice && <p className="ad-message" role="status">{notice}</p>}
    <form className="odm-card" onSubmit={event => { event.preventDefault(); void change(); }}>
      <div className="odm-row">
        <label htmlFor="odm-type-name">{t("office.admin.library.typeName")}</label>
        <input id="odm-type-name" className="ad-input" maxLength={60} value={name} onChange={e => setName(e.target.value)} required/>
      </div>
      <div className="odm-row">
        <label htmlFor="odm-type-audience">{t("office.admin.library.audience")}</label>
        <SelectControl id="odm-type-audience" className="ad-input" disabled={!!editing} value={selected}
          onChange={e => { setTarget(e.target.value); setStarterIds([]); }}>
          {destinations.map(item => <option key={item.id} value={item.id}>{item.name}</option>)}
        </SelectControl>
      </div>
      <div className="odm-row">
        <label htmlFor="odm-type-editor">{t("office.admin.library.kind")}</label>
        <SelectControl id="odm-type-editor" className="ad-input" disabled={!!editing} value={kind}
          onChange={e => { setKind(e.target.value as StarterKind); setStarterIds([]); }}>
          {STARTER_KINDS.filter(id => kindById(id) || editing?.kind === id).map(id => <option key={id} value={id}>{describe(id, locale).label}</option>)}
        </SelectControl>
      </div>
      <div className="odm-row">
        <label htmlFor="odm-type-rank">{t("office.admin.library.rank")}</label>
        <input type="number" id="odm-type-rank" className="ad-input" min={0} max={9999} value={rank} onChange={e => setRank(Number(e.target.value))}/>
      </div>
      {groups.size > 0 && <details className="odm-starters">
        <summary>{t("office.admin.library.starters", { count: starterIds.length })}</summary>
        <p className="odm-muted">{t("office.admin.library.starterHint")}</p>
        {[...groups].map(([group, entries]) => <fieldset key={group}>
          <legend>{group ? t(`workspace.templates.category.${group}`) : t("office.admin.library.unavailableStarters")}</legend>
          {entries.map(entry => <label key={entry.id}>
            <input type="checkbox" checked={starterIds.includes(entry.id)} disabled={busy || assigned.has(entry.id) && !starterIds.includes(entry.id)}
              onChange={event => setStarterIds(event.target.checked
                ? [...starterIds, entry.id] : starterIds.filter(id => id !== entry.id))}/>
            <UserText>{entry.name}</UserText>
            {assigned.has(entry.id) && <small className="odm-muted"><UserText>{assigned.get(entry.id)}</UserText></small>}
          </label>)}
        </fieldset>)}
      </details>}
      <div className="odm-inline">
        <button type="submit" className="ad-button primary" disabled={!selected || busy || !name.trim()}>
          {t(editing ? "office.admin.library.save" : "office.admin.library.create")}
        </button>
        {editing && <button type="button" className="ad-button" onClick={() => choose()}>{t("office.admin.library.cancel")}</button>}
      </div>
    </form>
    {library.types.map(type => <div className="odm-type-item" key={type.id}>
      <div>
        <strong><UserText>{type.name}</UserText></strong>
        <div className="odm-muted">{describe(type.kind, locale).label} · <UserText>{type.departmentId
          ? library.departments.find(dept => dept.id === type.departmentId)?.name : t(`office.admin.library.${type.scope}`)}</UserText>
          {type.archived && <> · {t("office.admin.library.retired")}</>}
        </div>
      </div>
      <div className="odm-inline">
        <button type="button" disabled={busy} className="ad-button" onClick={() => choose(type)}>{t("office.admin.library.edit")}</button>
        <button type="button" disabled={busy} className="ad-button" onClick={() => void change(type)}>
          {t(type.archived ? "office.admin.library.restore" : "office.admin.library.retire")}
        </button>
      </div>
    </div>)}
  </section>;
}

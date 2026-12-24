import { useEffect, useState } from "react";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import type { Member } from "@open-workspace/core/organization";

interface Seat { pack: string; position: string }
export interface Assignment { user: string; number: string; seat?: Seat }

export const reservedPrefix = /^(110|112|119|120|911|999)/;

export function nextExtension(used: Set<string>) {
  let n = 1001;
  while (used.has(String(n)) || reservedPrefix.test(String(n))) n++;
  return String(n);
}

// Translate job titles independently of the people occupying the positions.
async function industries(locale: string) {
  const { STARTER_PACKS, loadStarterPackLanguage, starterTeamScenario } = await import("@open-workspace/core/starter-packs");
  const language = await loadStarterPackLanguage(locale);
  return STARTER_PACKS.filter(pack => pack.id !== "blank").map(pack => ({
    id: pack.id, name: language.text(pack.name),
    positions: starterTeamScenario(pack, language).people.map(({ id, title, department }) => ({ id, title, department })),
  }));
}

export function PhoneSeats({ industry, extensions, members, busy, onChange }: {
  industry?: string; extensions: Assignment[]; members: Member[]; busy: boolean;
  onChange(seat: Seat, user: string, suggestion: string): void;
}) {
  const t = useT();
  const locale = useLocale();
  const [selected, setSelected] = useState(industry ?? extensions.find(entry => entry.seat)?.seat?.pack ?? "");
  const [packs, setPacks] = useState<Awaited<ReturnType<typeof industries>>>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (failed) return;
    let active = true;
    setPacks(undefined);
    void industries(locale).then(items => { if (active) setPacks(items); }, () => { if (active) setFailed(true); });
    return () => { active = false; };
  }, [locale, failed]);

  if (failed) return <div className="bp-row">
    <p className="ad-error" role="alert">{t("admin.phone.industryError")}</p>
    <button className="ad-button" onClick={() => setFailed(false)}>{t("admin.phone.refresh")}</button>
  </div>;
  if (!packs) return <LoadingBar label={t("admin.loading")}/>;
  const pack = packs.find(item => item.id === selected);
  const byUser = new Map(extensions.map(entry => [entry.user, entry]));
  const used = new Set(extensions.map(entry => entry.number));
  const assigned = new Map(extensions.filter(entry => entry.seat?.pack === selected).map(entry => [entry.seat!.position, entry]));
  const active = new Set(members.map(member => member.userId));
  const count = [...assigned.values()].filter(entry => active.has(entry.user)).length;
  return <section className="bp-seats" aria-label={t("admin.phone.byPosition")}>
    <div className="bp-row">
      <label className="ad-field">{t("admin.phone.industry")}
        <SelectControl className="ad-input" aria-label={t("admin.phone.industry")} value={pack?.id ?? ""} onChange={e => setSelected(e.target.value)}>
          <option value="">{t("admin.phone.chooseIndustry")}</option>
          {packs.map(item => <option key={item.id} value={item.id}>{item.name}</option>)}
        </SelectControl>
      </label>
      {pack && <strong aria-live="polite">{t("admin.phone.filled", { count, total: pack.positions.length })}</strong>}
    </div>
    <p className="ad-hint">{t("admin.phone.seatHint")} <a href="#/admin/p/organization.users">{t("admin.phone.directory")}</a></p>
    {pack && <div className="bp-list">
      {pack.positions.map(position => {
        const entry = assigned.get(position.id);
        const suggestion = nextExtension(used);
        if (!entry) used.add(suggestion);
        return <div className="bp-seat" data-assigned={!!entry} key={position.id}>
          <div><strong>{position.title}</strong>{position.department && <p className="ad-hint">{position.department}</p>}</div>
          <SelectControl className="ad-input" aria-label={t("admin.phone.employeeFor", { title: position.title })}
            disabled={busy} value={entry?.user ?? ""} onChange={e => onChange({ pack: pack.id, position: position.id }, e.target.value, suggestion)}>
            <option value="">{t("admin.phone.vacant")}</option>
            {entry && !active.has(entry.user) && <option value={entry.user} disabled>{t("admin.phone.former")}</option>}
            {members.map(member => {
              const current = byUser.get(member.userId);
              if (current?.seat && current !== entry) return null;
              return <option key={member.userId} value={member.userId}>{member.name}{member.email && ` · ${member.email}`}</option>;
            })}
          </SelectControl>
          <span><bdi dir="ltr">{entry?.number ?? suggestion}</bdi></span>
        </div>;
      })}
    </div>}
    {pack && <p className="ad-hint">{t("admin.phone.keepExtension")}</p>}
  </section>;
}

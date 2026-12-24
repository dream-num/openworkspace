import { useEffect, useState } from "react";
import { Avatar } from "@open-workspace/client-core/AccountMenu";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Check } from "@open-workspace/client-core/ui/icons";
import type { Member } from "@open-workspace/core/organization";
import type { Line } from "./BusinessPhone";
import { MemberAccess, memberLines } from "./PhoneAccess";
import { nextExtension, reservedPrefix, type Assignment } from "./PhoneSeats";

export type SetupStep = 0 | 1 | 2 | 3;

export function extensionErrors(extensions: Assignment[]) {
  const used = new Set<string>();
  const errors = new Map<string, string>();
  for (const { number } of extensions) {
    if (!/^[1-9]\d{3,7}$/.test(number)) errors.set(number, "admin.phone.formatExtension");
    else if (reservedPrefix.test(number)) errors.set(number, "admin.phone.reserved");
    else if (used.has(number)) errors.set(number, "admin.phone.duplicate");
    used.add(number);
  }
  return errors;
}

export function SetupProgress({ step }: { step: SetupStep }) {
  const t = useT();
  const labels = [t("admin.phone.membersStep"), t("admin.phone.numbersStep"), t("admin.phone.try")];
  return <ol className="bp-steps">
    {labels.map((label, index) => <li key={index} aria-current={step === index + 1 ? "step" : undefined}>
      <b aria-hidden>{step > index + 1 ? <Check size={16}/> : index + 1}</b>{label}
    </li>)}
  </ol>;
}

function Identity({ member }: { member: Member }) {
  return <span className="bp-person">
    <Avatar user={{ id: member.userId, name: member.name, picture: member.picture }} size={32}/>
    <span>{member.name}</span>
  </span>;
}

export function PhoneExtensions({ step, members, extensions, busy, errors, lines, onAccess, onChange }: {
  step: SetupStep; members: Member[]; extensions: Assignment[]; busy: boolean;
  lines: Line[]; onAccess(member: Member): void;
  errors: Map<string, string>; onChange(next: Assignment[]): void;
}) {
  const t = useT();
  const [filter, setFilter] = useState("");
  const query = filter.trim().toLowerCase();
  const assigned = new Map(extensions.map(entry => [entry.user, entry]));
  const current = new Set(members.map(m => m.userId));
  const access = memberLines(lines);
  const choosing = step === 0 || step === 1;
  const visible = members.filter(m => choosing
    ? !query || m.name.toLowerCase().includes(query) || assigned.get(m.userId)?.number.includes(query)
    : assigned.has(m.userId));
  function assign(user: string, checked: boolean) {
    if (!checked) return onChange(extensions.filter(e => e.user !== user));
    const number = nextExtension(new Set(extensions.map(entry => entry.number)));
    onChange([...extensions, { user, number }]);
  }

  return <>
    {!step && <p className="bp-copy">{t("admin.phone.memberHint")}</p>}
    {choosing && members.length > 6 && <input type="search" className="ad-input" value={filter}
      aria-label={t("admin.phone.findMember")} placeholder={t("admin.phone.findMember")} onChange={e => setFilter(e.target.value)}/>}
    <div className={step ? "bp-list" : "bp-list bp-roster"}>
      {!step && !!visible.length && <div className="bp-columns" aria-hidden>
        <span>{t("admin.phone.memberColumn")}</span><span>{t("admin.phone.extension")}</span>
        <span>{t("admin.phone.direct")}</span><span>{t("admin.phone.permission")}</span>
      </div>}
      {!visible.length && <p className="bp-copy bp-row">{t("admin.phone.noMembers")}</p>}
      {visible.map(m => {
        const entry = assigned.get(m.userId);
        const routes = access.get(m.userId);
        const error = entry && errors.get(entry.number);
        return <div key={m.userId} className="bp-row bp-member" data-chosen={step === 1 && !!entry}>
          {choosing ? <label><input type="checkbox" disabled={busy || !!routes} title={routes ? t("admin.phone.unlink") : undefined} checked={!!entry} onChange={e => assign(m.userId, e.target.checked)}/>
            <Identity member={m}/></label> : <Identity member={m}/>}
          {entry && (step === 1 || step === 3
            ? <bdi dir="ltr">{entry.number}</bdi>
            : <label className="bp-number"><span>{t("admin.phone.extension")}</span><input className="ad-input" inputMode="numeric" dir="ltr" maxLength={8}
              value={entry.number} disabled={busy} aria-invalid={!!error} aria-label={t("admin.phone.for", { name: m.name })}
              onChange={e => onChange(extensions.map(x => x === entry ? { ...x, number: e.target.value } : x))}/></label>)}
          {!step && entry && <MemberAccess member={m} incoming={routes?.incoming ?? []} outgoing={routes?.outgoing ?? []}
            busy={busy} open={() => onAccess(m)}/>}
          {error && step !== 1 && <p className="ad-error" role="alert">{t(error)}</p>}
        </div>;
      })}
      {extensions.filter(x => !current.has(x.user)).map(x => <div key={x.user} className="bp-row">
        {t("admin.phone.former")} · {x.number}
        {choosing && <button className="ad-button" disabled={busy} onClick={() => assign(x.user, false)}>{t("admin.phone.remove")}</button>}
      </div>)}
    </div>
  </>;
}

interface DirectoryNumber { user: string; number: string; internalOnly?: boolean; inactive?: boolean }

// Only the calling service knows which template numbers are available and which logins are active.
export function TemplateExtensions({ team }: { team: Member[] }) {
  const t = useT();
  const [numbers, setNumbers] = useState<Map<string, DirectoryNumber>>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (failed) return;
    let mounted = true;
    void callCapability<{ extensions?: DirectoryNumber[] }>("rtc.phone.status").then(status => {
      if (mounted) setNumbers(new Map(status.extensions?.filter(e => e.internalOnly).map(e => [e.user, e])));
    }).catch(() => { if (mounted) setFailed(true); });
    return () => { mounted = false; };
  }, [failed]);
  if (failed) return <div className="bp-row">
    <p className="ad-error" role="alert">{t("admin.phone.rosterError")}</p>
    <button className="ad-button" onClick={() => setFailed(false)}>{t("admin.phone.refresh")}</button>
  </div>;
  if (!numbers) return <LoadingBar label={t("admin.loading")}/>;
  const people = team.flatMap(member => {
    const entry = numbers.get(member.userId);
    return entry ? [{ member, entry }] : [];
  });
  if (!people.length) return null;
  return <details className="bp-template">
    <summary>{t("admin.phone.templateNumbers", { count: people.length })}</summary>
    <div className="bp-row">
      <p className="bp-copy">{t("admin.phone.templateHint")}</p>
      <a href="#/admin/p/organization.starterPacks">{t("admin.phone.logins")}</a>
    </div>
    <div className="bp-list">
      {people.map(({ member, entry }) => <div key={member.userId} className="bp-row bp-member">
        <Identity member={member}/>
        <span className="bp-access">{t(entry.inactive ? "admin.phone.inactive" : "admin.phone.activeLogin")}<bdi dir="ltr">{entry.number}</bdi></span>
      </div>)}
    </div>
  </details>;
}

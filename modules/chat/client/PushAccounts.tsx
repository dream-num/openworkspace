import { pushRecipients } from "@open-workspace/chat-contracts";
import type { PushAudience, PushDirectory, PushPublisher } from "@open-workspace/chat-contracts";
import { useOrganizationAdminLink } from "@open-workspace/client-core/admin";
import type { AdminPageProps } from "@open-workspace/client-core/admin";
import { AgentAvatar } from "@open-workspace/client-core/AgentAvatar";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { useAssistantAvailable } from "@open-workspace/client-core/panels";
import { DepartmentPicker } from "@open-workspace/client-core/people/DepartmentPicker";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText } from "@open-workspace/client-core/shell";
import { askSecretary, provideAdminSurface } from "@open-workspace/client-core/surface";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { Bell, BellOff, Building, Check, MessagesSquare, Users, X } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Radio } from "@open-workspace/client-core/ui/Radio";
import { Switch } from "@open-workspace/client-core/ui/Switch";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { firstFace } from "@open-workspace/core/agent-face";
import { isServicePushResource } from "@open-workspace/core/service-account";
import { serviceAccountPageId, pushPermissionsPageId } from "@open-workspace/core/surface";
import { useEffect, useMemo, useRef, useState } from "react";
import "./push-accounts.css";

const home = "#/admin/p/chat.publishers";
const empty: PushAudience = { all: false, departments: [], users: [], excluded: [] };
function enabled(a: PushAudience) {
  return a.all || a.departments.length > 0 || a.users.length > 0;
}
function avatar(account: PushPublisher, size: number) {
  return (
    <AgentAvatar
      agentId={account.id}
      agentName={account.name}
      face={firstFace(account.id)}
      size={size}
      owner={{ kind: "organization" }}
      still
    />
  );
}

function same(left: string[], right: string[]) {
  const ids = new Set(left);
  return ids.size === right.length && right.every((id) => ids.has(id));
}
function sameAudience(a: PushAudience, b: PushAudience) {
  return (
    a.all === b.all && same(a.users, b.users) && same(a.departments, b.departments) && same(a.excluded, b.excluded)
  );
}

function MemberField({
  directory,
  ids,
  blocked,
  label,
  showLabel,
  onChange,
  disabled,
}: {
  directory: PushDirectory;
  ids: string[];
  blocked: string[];
  label: string;
  showLabel?: boolean;
  onChange: (value: string[]) => void;
  disabled: boolean;
}) {
  const t = useT();
  const members = useMemo(() => new Map(directory.people.map((p) => [p.userId, p])), [directory]);
  const choices = useMemo(() => {
    const skip = new Set([...ids, ...blocked]);
    return directory.people
      .filter((p) => !skip.has(p.userId))
      .map((p) => ({ id: p.userId, name: p.name, email: p.email, kind: "person" as const }));
  }, [ids, blocked, directory]);
  return (
    <div className="ch-pub-field">
      {showLabel && <strong>{label}</strong>}
      {ids.length > 0 && (
        <div className="ch-pub-pills">
          {ids.map((id) => {
            const person = members.get(id);
            return (
              <span key={id}>
                <PersonChip id={id} name={person?.name ?? t("chat.formerMember")} email={person?.email} size={22} />
                <IconButton
                  icon={X}
                  size="sm"
                  disabled={disabled}
                  label={t("chat.remove") + " " + (person?.name ?? t("chat.formerMember"))}
                  onClick={() => onChange(ids.filter((item) => item !== id))}
                />
              </span>
            );
          })}
        </div>
      )}
      <PeoplePicker
        label={label}
        placeholder={t("chat.push.recipient")}
        selection={{ entries: choices, clear: () => {} }}
        floating
        disabled={disabled}
        selectOnTab={false}
        onPick={(person) => onChange([...ids, person.id])}
      />
    </div>
  );
}

function Editor({
  account,
  directory,
  close,
  saved,
  inline,
}: {
  inline?: boolean;
  account: PushPublisher;
  directory: PushDirectory;
  close: () => void;
  saved: () => void;
}) {
  const t = useT();
  useEffect(
    () =>
      inline
        ? undefined
        : provideAdminSurface({ app: "admin", page: pushPermissionsPageId, selectedServiceAccountId: account.id }),
    [inline, account.id],
  );
  const assistant = useAssistantAvailable();
  const [on, setOn] = useState(enabled(account.audience));
  const [draft, setDraft] = useState(account.audience);
  const [failure, setFailure] = useState("");
  const [saving, setSaving] = useState(false);
  const flight = useRef(false);
  const available = account.active && account.writable;
  const audience = useMemo(() => {
    if (!on) return empty;
    if (draft.all) return { ...(account.audience.all ? account.audience : empty), all: true, excluded: draft.excluded };
    if (!draft.departments.length) return { ...draft, excluded: [] };
    return draft;
  }, [account.audience, draft, on]);
  const count = useMemo(
    () => pushRecipients(directory, audience, account.delegated).length,
    [directory, audience, account.delegated],
  );
  const changed = !sameAudience(audience, account.audience);
  // Refresh an idle account after an assistant approval without replacing unsaved edits.
  useLiveEvents(inline ? ["authorization.access.changed"] : [], (event) => {
    const data = event.data as { type?: string; subject?: { id?: string } };
    if (!changed && !flight.current && data.type && isServicePushResource(data.type) && data.subject?.id === account.id)
      close();
  });
  const invalid = on && (!available || !enabled(audience));
  async function save() {
    if (flight.current || invalid || !changed) return;
    flight.current = true;
    setSaving(true);
    setFailure("");
    try {
      await callCapability("chat.pushaudience.set", { account: account.id, revision: account.revision, ...audience });
      saved();
    } catch (error) {
      setFailure(errorText(error));
    } finally {
      flight.current = false;
      setSaving(false);
    }
  }
  const actions = (
    <>
      {inline && assistant && (
        <Button
          variant="text"
          onClick={() =>
            askSecretary({
              adminContext: { app: "admin", page: serviceAccountPageId, selectedServiceAccountId: account.id },
              prompt: t("chat.push.askPrompt"),
            })
          }
        >
          {t("chat.push.ask")}
        </Button>
      )}
      <Button variant="text" disabled={saving || (inline && !changed)} onClick={close}>
        {t("chat.cancel")}
      </Button>
      <Button variant="filled" disabled={saving || invalid || !changed} onClick={() => void save()}>
        {t("chat.save")}
      </Button>
    </>
  );
  const form = (
    <div className="ch-pub-editor">
      {!inline && (
        <div className="ch-pub-who">
          {avatar(account, 48)}
          <div className="ch-pub-name">
            <strong>
              <bdi>{account.name}</bdi>
            </strong>
            <code>{account.id}</code>
          </div>
          {account.responsible && (
            <div className="ch-pub-owner">
              <small>{t("chat.push.responsible")}</small>
              <PersonChip {...account.responsible} />
            </div>
          )}
        </div>
      )}
      <div className="ch-pub-note">{t("chat.push.only", { name: account.name })}</div>
      {saving && <LoadingBar label={t("chat.push.loading")} />}
      {failure && (
        <p className="ad-error" role="alert">
          {failure}
        </p>
      )}
      <div className="ch-pub-line">
        <Bell size={20} aria-hidden />
        <strong>{t("chat.push.personal")}</strong>
        <Switch
          aria-label={t("chat.push.personal")}
          checked={on}
          disabled={saving || (!available && !on)}
          onCheckedChange={setOn}
        />
      </div>
      {!available && <output>{t("chat.push.blocked")}</output>}
      {on && available && (
        <>
          {directory.organization ? (
            <div className="ch-pub-choices">
              <Radio
                name="audience"
                checked={draft.all}
                disabled={saving}
                label={t("chat.push.all")}
                onChange={() => setDraft({ ...draft, all: true })}
              />
              <Radio
                name="audience"
                checked={!draft.all}
                disabled={saving}
                label={t("chat.push.selected")}
                onChange={() => setDraft({ ...draft, all: false })}
              />
            </div>
          ) : (
            <p>{t("chat.push.scoped")}</p>
          )}
          {!draft.all && (
            <>
              <div className="ch-pub-field">
                <strong>{t("chat.rules.department")}</strong>
                <DepartmentPicker
                  items={directory.departments}
                  label={t("chat.style.admin.chooseDepartment")}
                  multiple
                  ids={draft.departments}
                  disabled={saving}
                  empty={t("chat.style.admin.chooseDepartment")}
                  onChange={(departments) => setDraft({ ...draft, departments })}
                />
                <small>{t("chat.push.dynamic")}</small>
              </div>
              <MemberField
                directory={directory}
                label={t("chat.addPeople")}
                showLabel
                ids={draft.users}
                blocked={audience.excluded}
                disabled={saving}
                onChange={(users) => setDraft({ ...draft, users })}
              />
            </>
          )}
          {directory.organization && (draft.all || draft.departments.length > 0) && (
            <details open={draft.excluded.length > 0 || undefined}>
              <summary>{t("chat.push.except")}</summary>
              <MemberField
                directory={directory}
                label={t("chat.push.except")}
                ids={draft.excluded}
                blocked={draft.all ? [] : audience.users}
                disabled={saving}
                onChange={(excluded) => setDraft({ ...draft, excluded })}
              />
            </details>
          )}
          <output className="ch-pub-preview">
            <Users size={20} aria-hidden />
            {t("chat.push.preview", { count })}
          </output>
        </>
      )}
      {directory.canSeeGroups && (
        <div className="ch-pub-rooms">
          <div className="ch-pub-line">
            <MessagesSquare size={20} aria-hidden />
            <strong>{t("chat.push.rooms")}</strong>
            <span>{account.groups.length}</span>
          </div>
          {account.groups.length > 0 && (
            <ul>
              {account.groups.map((g) => (
                <li key={g.id}>
                  <bdi>{g.name}</bdi>
                </li>
              ))}
            </ul>
          )}
          <small>{t("chat.push.owner")}</small>
        </div>
      )}
    </div>
  );
  if (inline)
    return (
      <>
        {form}
        <div className="ad-actions">{actions}</div>
      </>
    );
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !saving) close();
      }}
      title={t("chat.push.title")}
      closeLabel={t("chat.close")}
      className="ch-pub-dialog"
      actions={actions}
    >
      {" "}
      {form}{" "}
    </Dialog>
  );
}

export default function PushAccounts({ route, panel }: AdminPageProps) {
  const t = useT();
  const credentials = useOrganizationAdminLink("#/admin/p/identity.serviceaccounts");
  const [result, setResult] = useState<{ revision: number; directory?: PushDirectory; error?: string }>();
  const [query, setQuery] = useState("");
  const [revision, refresh] = useState(0);
  const loading = result?.revision !== revision;
  const directory = result?.directory;
  const error = !loading && result?.error;
  const [selected, select] = useState<string>();
  const [success, setSuccess] = useState("");
  const linked = route.split("?")[0];
  useEffect(() => {
    let current = true;
    async function load() {
      try {
        const value = await callCapability<PushDirectory>("chat.pushaudience.list", {});
        if (current) setResult({ revision, directory: value });
      } catch (reason) {
        if (current) setResult({ revision, error: errorText(reason) });
      }
    }
    void load();
    return () => {
      current = false;
    };
  }, [revision]);
  const account = directory?.accounts.find((a) => (linked ? encodeURIComponent(a.id) === linked : a.id === selected));
  const close = () => {
    select(undefined);
    if (linked) location.hash = home;
  };
  if (panel === "account")
    return (
      <div className="ch-pub">
        {loading ? (
          <LoadingBar label={t("chat.push.loading")} />
        ) : error ? (
          <p role="alert">
            {error}{" "}
            <Button variant="text" onClick={() => refresh((value) => value + 1)}>
              {t("chat.retry")}
            </Button>
          </p>
        ) : account && directory ? (
          <>
            {success && <output>{t("chat.push.saved", { name: success })}</output>}
            <Editor
              key={account.id}
              inline
              account={account}
              directory={directory}
              close={() => {
                setSuccess("");
                refresh((value) => value + 1);
              }}
              saved={() => {
                setSuccess(account.name);
                refresh((value) => value + 1);
              }}
            />
          </>
        ) : (
          <p role="alert">{t("chat.push.empty")}</p>
        )}
      </div>
    );
  const filter = query.trim().toLocaleLowerCase();
  const rows = directory?.accounts.filter((a) =>
    [a.id, a.name, a.responsible?.name].some((field) => field?.toLocaleLowerCase().includes(filter)),
  );
  const units = new Map(directory?.departments.map((d) => [d.id, d.name]));
  const people = new Map(directory?.people.map((p) => [p.userId, p.name]));
  return (
    <section className="ad-section ch-pub">
      <header className="ch-pub-head">
        <div>
          <h1>{t("chat.push.group")}</h1>
          <p>{directory?.organization === false ? t("chat.push.scoped") : t("chat.push.personalHelp")}</p>
        </div>
        {credentials && (
          <Button variant="outlined" href={credentials}>
            {t("chat.push.accounts")}
          </Button>
        )}
      </header>
      <div className="ch-pub-tools">
        <TextField
          type="search"
          aria-label={t("chat.search")}
          placeholder={t("chat.push.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        {success && (
          <output>
            <Check size={18} aria-hidden />
            {t("chat.push.saved", { name: success })}
          </output>
        )}
      </div>
      {loading && <LoadingBar label={t("chat.push.loading")} placement="list" />}
      {error && (
        <div role="alert" className="ad-error">
          {error}{" "}
          <Button variant="text" onClick={() => refresh((value) => value + 1)}>
            {t("chat.retry")}
          </Button>
        </div>
      )}
      {linked && directory && !account && !loading && (
        <Button variant="text" onClick={close}>
          {t("chat.push.accounts")}
        </Button>
      )}
      {directory &&
        rows &&
        (rows.length ? (
          <div className="ch-pub-table">
            <div className="ch-pub-row ch-pub-columns">
              <span>{t("chat.push.accounts")}</span>
              <span>{t("chat.push.personal")}</span>
              <span>{directory.canSeeGroups ? t("chat.push.rooms") : ""}</span>
            </div>
            {rows.map((item) => {
              const a = item.audience;
              const active = enabled(a) && item.active && item.writable;
              const names = [
                ...a.departments.map((id) => units.get(id) ?? id),
                ...a.users.map((id) => people.get(id) ?? t("chat.formerMember")),
              ];
              const status =
                !item.active || !item.writable
                  ? t("chat.push.blocked")
                  : a.all
                    ? t("chat.push.all")
                    : names.join(" · ") || t("chat.push.off");
              const Icon = !active ? BellOff : a.all ? Building : Users;
              return (
                <div key={item.id} className="ch-pub-row">
                  <div className="ch-pub-id">
                    {avatar(item, 40)}
                    <div>
                      <strong>
                        <bdi>{item.name}</bdi>
                      </strong>
                      {item.responsible && (
                        <small>
                          <PersonChip {...item.responsible} size={18} />
                        </small>
                      )}
                    </div>
                  </div>
                  <div className="ch-pub-range">
                    <Icon size={18} aria-hidden />
                    <span title={status}>{status}</span>
                    {a.excluded.length > 0 && (
                      <small>
                        {t("chat.push.except")} · {a.excluded.length}
                      </small>
                    )}
                  </div>
                  {directory.canSeeGroups && (
                    <span className="ch-pub-count">
                      <MessagesSquare size={18} aria-hidden />
                      {item.groups.length}
                    </span>
                  )}
                  <Button
                    className="ch-pub-open"
                    variant="text"
                    aria-label={t("chat.push.open", { name: item.name })}
                    disabled={loading}
                    onClick={() => {
                      setSuccess("");
                      select(item.id);
                    }}
                  >
                    {t("chat.push.title")}
                  </Button>
                </div>
              );
            })}
          </div>
        ) : (
          !loading && (
            <p className="ch-pub-empty">
              {filter ? t("workspace.noMatchingKinds", { noun: t("chat.push.accounts") }) : t("chat.push.empty")}
            </p>
          )
        ))}
      {account && directory && (
        <Editor
          key={account.id}
          account={account}
          directory={directory}
          close={close}
          saved={() => {
            setSuccess(account.name);
            close();
            refresh((value) => value + 1);
          }}
        />
      )}
    </section>
  );
}

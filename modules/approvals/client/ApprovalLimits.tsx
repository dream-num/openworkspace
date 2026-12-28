import { useAdminList, useOrganizationAdminLink } from "@open-workspace/client-core/admin";
import { CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { defaultCurrency, displayMoney } from "@open-workspace/client-core/localization";
import { Modal, errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { Pencil, Plus, Trash2, X } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import type { ApprovalLimitCatalog } from "@open-workspace/core/approvals";
import { CURRENCY_CODE_PATTERN } from "@open-workspace/core/org-roles";
import type { ApprovalLimit, OrganizationRole } from "@open-workspace/core/org-roles";
import { useEffect, useId, useMemo, useState } from "react";
import { approvalsApi } from "./api";
import { SampleRequester } from "./Simulation";
import "./management.css";

type Template = ApprovalLimitCatalog["templates"][number];
type Entry = { role: OrganizationRole; template?: Template; limit: ApprovalLimit; version: number };
type Editor = { entry?: Entry; remove?: boolean };
type Catalog = ApprovalLimitCatalog & { roles: OrganizationRole[] };

function appliesTo(template: Template, role: OrganizationRole) {
  return !template.roleIds || template.roleIds.includes(role.id);
}

function entries({ roles, templates, overrides }: Catalog) {
  const byId = new Map(templates.map((template) => [template.id, template]));
  const exceptions = new Map<string, typeof overrides>();
  for (const rule of overrides) {
    const scoped = exceptions.get(rule.roleId) ?? [];
    scoped.push(rule);
    exceptions.set(rule.roleId, scoped);
  }
  const rows: Entry[] = [];
  for (const role of roles) {
    if (role.approvalLimit) rows.push({ role, limit: role.approvalLimit, version: role.version });
    for (const rule of exceptions.get(role.id) ?? []) {
      const template = byId.get(rule.templateId);
      if (template) rows.push({ role, template, limit: rule.approvalLimit, version: rule.version });
    }
  }
  return rows;
}

function amountLabel(limit: ApprovalLimit) {
  return `${displayMoney(limit.amount, limit.currency)} · ${limit.currency}`;
}

export function ApprovalLimits() {
  const t = useT();
  const directory = useOrganizationAdminLink("#/admin/p/organization.orgRoles");
  const [catalog, setCatalog] = useState<Catalog>();
  const roles = catalog?.roles;
  const [error, setError] = useState("");
  const [revision, setRevision] = useState(0);
  const [editor, setEditor] = useState<Editor>();
  const rows = useMemo(() => catalog && entries(catalog), [catalog]);
  const list = useAdminList(rows);
  function reload() {
    setEditor(undefined);
    setError("");
    setCatalog(undefined);
    setRevision((value) => value + 1);
  }
  useEffect(() => {
    let live = true;
    void Promise.all([approvalsApi.listOrgRoles(), approvalsApi.listLimits()])
      .then(([directory, limits]) => {
        if (live) setCatalog({ ...directory, ...limits });
      })
      .catch((cause) => {
        if (live) setError(errorText(cause));
      });
    return () => {
      live = false;
    };
  }, [revision]);
  return (
    <section className="ap-management" aria-label={t("approvals.limits.title")}>
      <div className="ap-management-head">
        <div>
          <h2>{t("approvals.limits.title")}</h2>
          <p>{t("approvals.limits.lead")}</p>
        </div>
        {roles?.length === 0 && directory ? (
          <Button href={directory} variant="outlined">
            {t("approvals.limits.createRole")}
          </Button>
        ) : (
          <Button variant="filled" icon={Plus} disabled={!roles?.length} onClick={() => setEditor({})}>
            {t("approvals.limits.add")}
          </Button>
        )}
      </div>
      {error ? (
        <div className="ap-actions">
          <p className="ap-error" role="alert">
            {error}
          </p>
          <Button onClick={reload}>{t("workspace.tryAgain")}</Button>
        </div>
      ) : !roles ? (
        <LoadingBar />
      ) : !list.rows.length ? (
        <p className="ad-message">{t("approvals.limits.empty")}</p>
      ) : (
        <div className="ap-category-list">
          {list.rows.map((entry) => {
            const { role, template, limit } = entry;
            const name = template ? role.name + " · " + template.name : role.name;
            return (
              <fieldset key={role.id + "/" + (template?.id ?? "")} className="ow-group ap-category" aria-label={name}>
                <div className="ap-category-name">
                  <strong>{role.name}</strong>
                  <small>
                    {template?.name ?? t("approvals.limits.general")} · {amountLabel(limit)}
                  </small>
                </div>
                {(!template || appliesTo(template, role)) && (
                  <Button icon={Pencil} onClick={() => setEditor({ entry })}>
                    {t("approvals.action.edit")}
                  </Button>
                )}
                <Button icon={Trash2} onClick={() => setEditor({ entry, remove: true })}>
                  {t("approvals.action.remove")}
                </Button>
              </fieldset>
            );
          })}
        </div>
      )}
      {list.controls}
      {editor && catalog && rows && (
        <LimitDialog
          editor={editor}
          catalog={catalog}
          rows={rows}
          onClose={() => setEditor(undefined)}
          reload={reload}
        />
      )}
    </section>
  );
}

function LimitImpact({
  role,
  templates,
  general,
  limit,
  chooseRequester,
}: {
  role: OrganizationRole;
  templates: Template[];
  general: boolean;
  limit: ApprovalLimit | null;
  chooseRequester?: boolean;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState("");
  const [requesterId, setRequester] = useState<string>();
  const [amount, setAmount] = useState("");
  const [impact, setImpact] = useState<ApprovalLimitCatalog["impact"]>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const template = templates.find((item) => item.id === selected) ?? templates[0];
  const value = limit?.amount;
  const currency = limit?.currency;
  useEffect(
    () =>
      scheduleLoad(() => {
        setImpact(undefined);
        setError("");
        setBusy(false);
        if (!open || !template || !amount || !Number.isFinite(Number(amount)) || Number(amount) < 0) return;
        const controller = new AbortController();
        const { signal } = controller;
        setBusy(true);
        const timer = window.setTimeout(async () => {
          try {
            const result = await approvalsApi.compareLimit(
              {
                templateId: template.id,
                roleId: role.id,
                general,
                requesterId,
                amount: Number(amount),
                approvalLimit: value !== undefined && currency ? { amount: value, currency } : null,
              },
              signal,
            );
            if (!signal.aborted) setImpact(result.impact);
          } catch (cause) {
            if (!signal.aborted) setError(errorText(cause));
          } finally {
            if (!signal.aborted) setBusy(false);
          }
        }, 300);
        return () => {
          controller.abort();
          window.clearTimeout(timer);
        };
      }),
    [open, template, amount, role.id, general, requesterId, value, currency],
  );
  return (
    <details className="ap-limit-impact" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{t("approvals.author.simulation")}</summary>
      {open && (
        <div className="ap-form">
          {templates.length > 1 && (
            <label className="ap-field">
              <span>{t("approvals.limits.appliesTo")}</span>
              <SelectControl value={template.id} onChange={(event) => setSelected(event.target.value)}>
                {templates.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                  </option>
                ))}
              </SelectControl>
            </label>
          )}
          <label className="ap-field">
            <span>{t("approvals.limits.sample")}</span>
            <input
              type="number"
              min={0}
              step="any"
              value={amount}
              onChange={(event) => setAmount(event.target.value)}
            />
          </label>
          {chooseRequester && <SampleRequester id={requesterId} onChange={setRequester} />}
          <small className="ap-muted">{t("approvals.limits.quickHelp")}</small>
          {busy && <LoadingBar label={t("approvals.author.busy")} />}
          {error && (
            <p className="ap-error" role="alert">
              {error}
            </p>
          )}
          {impact && (
            <div aria-live="polite">
              {[impact.before, impact.after].map((route, i) => (
                <div key={i}>
                  <strong>
                    {t(i ? "approvals.limits.after" : "approvals.limits.before")} · {route.currency}
                  </strong>
                  <p>
                    {route.steps
                      .filter((step) => !step.skippedReason)
                      .map((step) => step.approvers.map((person) => person.name).join(" · "))
                      .join(" → ")}
                  </p>
                  {route.blockingErrors.map((message, index) => (
                    <p className="ap-error" key={index}>
                      {message}
                    </p>
                  ))}
                  {route.warnings.map((message, index) => (
                    <p className="ap-help" key={index}>
                      {message}
                    </p>
                  ))}
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </details>
  );
}

function LimitDialog({
  editor,
  catalog,
  rows,
  onClose,
  reload,
}: {
  editor: Editor;
  catalog: Catalog;
  rows: Entry[];
  onClose: () => void;
  reload: () => void;
}) {
  const t = useT();
  const title = useId();
  const [role, setRole] = useState(editor.entry?.role);
  const [template, setTemplate] = useState(editor.entry?.template);
  const [amount, setAmount] = useState(editor.entry?.limit.amount.toString() ?? "");
  const [currency, setCurrency] = useState(editor.entry?.limit.currency ?? defaultCurrency());
  const [error, setError] = useState("");
  const [stale, setStale] = useState(false);
  const [busy, setBusy] = useState(false);
  const entryFor = (item?: OrganizationRole, scope?: Template) =>
    rows.find((row) => row.role === item && row.template === scope);
  const existing = entryFor(role, template);
  const roles = template ? catalog.roles.filter((item) => appliesTo(template, item)) : catalog.roles;
  const templates = catalog.templates.filter((item) => item.roleIds?.length !== 0);
  const affected = useMemo(() => {
    if (!role || template) return [];
    const overridden = new Set(
      catalog.overrides.filter((rule) => rule.roleId === role.id).map((rule) => rule.templateId),
    );
    return catalog.templates.filter((item) => appliesTo(item, role) && !overridden.has(item.id));
  }, [catalog, role, template]);
  function select(item?: OrganizationRole, scope?: Template) {
    const selected = item && (!scope || appliesTo(scope, item)) ? item : undefined;
    const limit = entryFor(selected, scope)?.limit;
    setRole(selected);
    setTemplate(scope);
    setAmount(limit?.amount.toString() ?? "");
    setCurrency(limit?.currency ?? defaultCurrency());
  }
  const valid =
    amount !== "" && Number.isFinite(Number(amount)) && Number(amount) >= 0 && CURRENCY_CODE_PATTERN.test(currency);
  const close = () => {
    if (!busy) onClose();
  };
  async function save() {
    if (!role || busy || stale || (!editor.remove && !valid)) return;
    setBusy(true);
    setError("");
    try {
      const approvalLimit = editor.remove ? null : { amount: Number(amount), currency };
      if (template) {
        await approvalsApi.changeTemplateLimit({
          templateId: template.id,
          roleId: role.id,
          expectedRoleVersion: role.version,
          expectedVersion: existing?.version ?? 0,
          approvalLimit,
        });
      } else {
        await approvalsApi.updateLimit(role, approvalLimit);
      }
      reload();
    } catch (cause) {
      if (cause instanceof CapabilityRefusal && (cause.code === "conflict" || cause.code === "not_found")) {
        setStale(true);
        setError(t("approvals.limits.stale"));
      } else setError(errorText(cause));
      setBusy(false);
    }
  }
  return (
    <Modal className="ap-modal ap-compact ap-limit-dialog" labelledBy={title} onClose={close}>
      <div className="ap-panel-head">
        <h2 id={title}>
          {t(editor.remove ? "approvals.limits.remove" : existing ? "approvals.limits.edit" : "approvals.limits.add")}
        </h2>
        <IconButton icon={X} label={t("approvals.action.close")} disabled={busy} onClick={close} />
      </div>
      <div className="ap-modal-body ap-form">
        {editor.remove && existing ? (
          <>
            {template && <strong>{template.name}</strong>}
            <p>{t("approvals.limits.confirm", { name: existing.role.name, amount: amountLabel(existing.limit) })}</p>
            {template && (
              <strong>
                {role?.approvalLimit
                  ? t("approvals.limits.restore", { amount: amountLabel(role.approvalLimit) })
                  : t("approvals.limits.noFallback")}
              </strong>
            )}
          </>
        ) : (
          <>
            <label className="ap-field">
              <span>{t("approvals.limits.appliesTo")}</span>
              <SelectControl
                value={template?.id ?? ""}
                disabled={busy || !!editor.entry || stale}
                onChange={(event) =>
                  select(
                    role,
                    templates.find((item) => item.id === event.target.value),
                  )
                }
              >
                <option value="">{t("approvals.limits.general")}</option>
                {templates.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                  </option>
                ))}
              </SelectControl>
            </label>
            <label className="ap-field">
              <span>{t("approvals.designer.orgRole")}</span>
              <SelectControl
                value={role?.id ?? ""}
                disabled={busy || !!editor.entry || stale}
                onChange={(event) =>
                  select(
                    roles.find((item) => item.id === event.target.value),
                    template,
                  )
                }
              >
                <option value="">{t("approvals.author.noRole")}</option>
                {roles.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                  </option>
                ))}
              </SelectControl>
            </label>
            {template && role && (
              <small>
                {role.approvalLimit
                  ? t("approvals.limits.generalLimit") + " · " + amountLabel(role.approvalLimit)
                  : t("approvals.limits.noGeneral")}
              </small>
            )}
            <label className="ap-field">
              <span>{t("approvals.limits.maximum")}</span>
              <input
                type="number"
                required
                min="0"
                step="any"
                value={amount}
                disabled={!role || busy || stale}
                onChange={(event) => setAmount(event.target.value)}
              />
            </label>
            <label className="ap-field">
              <span>{t("approvals.delegation.currency")}</span>
              <input
                required
                maxLength={3}
                value={currency}
                disabled={!role || busy || stale}
                onChange={(event) => setCurrency(event.target.value.toUpperCase())}
              />
            </label>
          </>
        )}
        {role && !template && (
          <div className="ap-catalog-more" aria-live="polite">
            <p>{t("approvals.limits.impact", { count: affected.length })}</p>
            {!!affected.length && (
              <ul>
                {affected.map((item) => (
                  <li key={item.id}>{item.name}</li>
                ))}
              </ul>
            )}
          </div>
        )}
        {role && (valid || editor.remove) && (template ? appliesTo(template, role) : affected.length > 0) && (
          <LimitImpact
            role={role}
            templates={template ? [template] : affected}
            general={!template}
            chooseRequester={catalog.canChooseRequester}
            limit={editor.remove ? null : { amount: Number(amount), currency }}
          />
        )}
        {error && (
          <p className="ap-error" role="alert">
            {error}
          </p>
        )}
      </div>
      <footer className="ap-modal-footer">
        <Button disabled={busy} onClick={close}>
          {t("approvals.action.cancel")}
        </Button>
        {stale ? (
          <Button variant="filled" onClick={reload}>
            {t("workspace.interface.reloadNow")}
          </Button>
        ) : (
          <Button variant="filled" disabled={!role || busy || (!editor.remove && !valid)} onClick={save}>
            {t(editor.remove ? "approvals.action.remove" : "approvals.action.save")}
          </Button>
        )}
      </footer>
    </Modal>
  );
}

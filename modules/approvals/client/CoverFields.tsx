import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { savedStarterText } from "@open-workspace/core/approval-starters";
import type { ApprovalCover, ApprovalTemplateView } from "@open-workspace/core/approvals";
import { useEffect, useState } from "react";
import { approvalsApi } from "./api";

type Scope = Pick<ApprovalCover, "templateIds" | "transferPending">;

export function CoverScope({
  value,
  onChange,
  templates,
}: {
  value: Scope;
  onChange: (value: Scope) => void;
  templates: ApprovalTemplateView[];
}) {
  const t = useT();
  const locale = useLocale();
  const selected = value.templateIds;
  return (
    <>
      <label className="ap-check">
        <input
          type="checkbox"
          checked={!!selected}
          onChange={(e) => onChange({ ...value, templateIds: e.target.checked ? [] : undefined })}
        />
        {t("approvals.cover.limit")}
      </label>
      {selected && (
        <div className="ap-cover-templates">
          {templates
            .filter((item) => item.status === "published")
            .map((item) => (
              <label key={item.id} className="ap-check">
                <input
                  type="checkbox"
                  checked={selected.includes(item.id)}
                  onChange={(e) =>
                    onChange({
                      ...value,
                      templateIds: e.target.checked ? [...selected, item.id] : selected.filter((id) => id !== item.id),
                    })
                  }
                />
                {savedStarterText(item.slug, "name", item.name, locale)}
              </label>
            ))}
          {!selected.length && <small className="ap-muted">{t("approvals.cover.choose")}</small>}
        </div>
      )}
      <label className="ap-check">
        <input
          type="checkbox"
          checked={!!value.transferPending}
          onChange={(e) => onChange({ ...value, transferPending: e.target.checked })}
        />
        {t("approvals.cover.transfer")}
      </label>
    </>
  );
}

export function LeaveCover({
  value,
  onChange,
  templates,
  busy,
}: {
  value?: ApprovalCover;
  onChange: (value?: ApprovalCover) => void;
  templates?: ApprovalTemplateView[];
  busy: boolean;
}) {
  const t = useT();
  const [saved, setSaved] = useState<ApprovalTemplateView[]>([]);
  const [conflict, setConflict] = useState(false);
  useEffect(() => {
    if (!value) return;
    let live = true;
    if (!templates)
      void approvalsApi
        .listTemplates({ status: "published" })
        .then((res) => {
          if (live) setSaved(res.templates);
        })
        .catch(() => undefined);
    void approvalsApi
      .getAwayDelegate()
      .then(({ delegate }) => {
        if (live) setConflict(!!delegate?.active && delegate.endsAt >= Date.now());
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [!!value, !!templates]);
  return (
    <fieldset className="ap-cover" disabled={busy}>
      <label className="ap-check">
        <input
          type="checkbox"
          checked={!!value}
          onChange={(e) => onChange(e.target.checked ? { delegateUserId: "" } : undefined)}
        />
        <strong>{t("approvals.cover.title")}</strong>
      </label>
      {value && (
        <>
          <p className="ap-muted">{t("approvals.cover.hint")}</p>
          {conflict && (
            <p className="ap-error" role="alert">
              {t("approvals.cover.conflict")}
            </p>
          )}
          <PeoplePicker
            kinds={["person"]}
            label={t("approvals.delegation.delegatePerson")}
            placeholder={t("approvals.delegation.delegatePlaceholder")}
            onPick={(entry) => onChange({ ...value, delegateUserId: entry.id })}
          />
          {value.delegateUserId && <PersonChip id={value.delegateUserId} size={24} />}
          <CoverScope
            value={value}
            onChange={(scope) => onChange({ ...value, ...scope })}
            templates={templates ?? saved}
          />
        </>
      )}
    </fieldset>
  );
}

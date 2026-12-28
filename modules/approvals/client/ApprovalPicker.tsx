import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayMoney } from "@open-workspace/client-core/localization";
import { activityCalendar, displayDate } from "@open-workspace/client-core/model";
import { errorText, Modal } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ExternalLink, Eye, ListFilter, X } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { approvalRequestStatuses } from "@open-workspace/core/approvals";
import type {
  ApprovalHubItem,
  ApprovalRequestDetail,
  ApprovalRequestStatus,
  ApprovalTemplateView,
} from "@open-workspace/core/approvals";
import { useEffect, useId, useState } from "react";
import { approvalsApi } from "./api";
import { DateField } from "./DateField";
import { RequestFields } from "./RequestFields";

export function LinkedRequest({ id, onClose }: { id: string; onClose: () => void }) {
  const t = useT();
  const locale = useLocale();
  const heading = useId();
  const [detail, setDetail] = useState<ApprovalRequestDetail | null>();
  useEffect(() => {
    let live = true;
    void approvalsApi.getRequest(id).then(
      (value) => {
        if (live) setDetail(value);
      },
      () => {
        if (live) setDetail(null);
      },
    );
    return () => {
      live = false;
    };
  }, [id]);
  return (
    <Modal className="am-picker am-linked" labelledBy={heading} onClose={onClose}>
      <header>
        <h2 id={heading}>
          <UserText>{detail?.title ?? t("approvals.detail.formHeading")}</UserText>
        </h2>
        <IconButton icon={X} label={t("workspace.close")} onClick={onClose} />
      </header>
      {detail ? (
        <>
          <div className="am-linked-body">
            <strong>
              {t(`approvals.status.${detail.status}`)} · <UserText>{detail.requesterName}</UserText> ·{" "}
              {displayDate(detail.createdAt, locale, { dateStyle: "medium" })}
            </strong>
            <RequestFields detail={detail} />
            <h3>{t("approvals.detail.chainHeading")}</h3>
            {detail.steps.map((step) => (
              <div key={step.id}>
                <UserText>{step.label}</UserText> · {t(`approvals.stepStatus.${step.status}`)}
              </div>
            ))}
          </div>
          <footer className="dialog-actions">
            <a href={"#/approvals/" + encodeURIComponent(id)} target="_blank" rel="noopener noreferrer">
              {t("approvals.materials.open")} <ExternalLink size={16} />
            </a>
          </footer>
        </>
      ) : (
        <p>
          <output>{t(detail === null ? "approvals.materials.hiddenRequest" : "approvals.loading")}</output>
        </p>
      )}
    </Modal>
  );
}

export function ApprovalPicker({
  selected,
  exclude,
  onClose,
  onPick,
}: {
  selected: string[];
  exclude?: string;
  onClose: () => void;
  onPick: (items: ApprovalHubItem[]) => void;
}) {
  const t = useT();
  const locale = useLocale();
  const heading = useId();
  const [items, setItems] = useState<ApprovalHubItem[]>([]);
  const [templates, setTemplates] = useState<ApprovalTemplateView[]>([]);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const [filters, setFilters] = useState(false);
  const [query, setQuery] = useState("");
  const [state, setState] = useState<ApprovalRequestStatus | "">("");
  const [templateId, setTemplateId] = useState("");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [chosen, setChosen] = useState<ApprovalHubItem[]>([]);
  const [preview, setPreview] = useState("");
  const [hasMore, setHasMore] = useState(false);
  const [after, setAfter] = useState<{ createdAt: number; id: string }>();
  const filterCount = [state, templateId, from, to].filter(Boolean).length;
  useEffect(() => {
    let live = true;
    void approvalsApi.listTemplates({ includeAll: true }).then(
      (result) => {
        if (live) setTemplates(result.templates);
      },
      () => {
        if (live) setTemplates([]);
      },
    );
    return () => {
      live = false;
    };
  }, []);
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        setLoading(true);
        setError("");
        if (!after) setItems([]);
        const days = activityCalendar();
        const end = days.bounds(to);
        const timer = window.setTimeout(
          () => {
            void approvalsApi
              .listHub({
                kind: "template",
                picker: { query, after },
                limit: 25,
                state: state || undefined,
                templateId: templateId || undefined,
                dateFrom: days.bounds(from)?.start,
                dateTo: end ? end.end - 1 : undefined,
              })
              .then(
                (result) => {
                  if (!live) return;
                  setItems((previous) => (after ? [...previous, ...result.items] : result.items));
                  setHasMore(!!result.hasMore);
                },
                (cause) => {
                  if (live) setError(errorText(cause));
                },
              )
              .finally(() => {
                if (live) setLoading(false);
              });
          },
          query && !after ? 200 : 0,
        );
        return () => {
          live = false;
          window.clearTimeout(timer);
        };
      }),
    [query, after, templateId, state, from, to],
  );
  const visible = items.filter((item) => item.id !== exclude && !selected.includes(item.id));
  const last = items.at(-1);
  return (
    <Modal className="am-picker" labelledBy={heading} onClose={onClose}>
      <header>
        <h2 id={heading}>{t("approvals.materials.link")}</h2>
        <IconButton icon={X} label={t("workspace.close")} onClick={onClose} />
      </header>
      <div className="am-find">
        <input
          type="search"
          maxLength={256}
          aria-label={t("approvals.materials.search")}
          placeholder={t("approvals.materials.searchShort")}
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setAfter(undefined);
          }}
        />
        <button
          type="button"
          className="text-button"
          aria-expanded={filters}
          onClick={() => setFilters((value) => !value)}
        >
          <ListFilter size={18} />
          {filterCount ? t("approvals.filter.count", { count: filterCount }) : t("approvals.filter.toggle")}
        </button>
      </div>
      {filters && (
        <div className="am-filter" onChange={() => setAfter(undefined)}>
          <label>
            {t("approvals.filter.state")}
            <SelectControl value={state} onChange={(e) => setState(e.target.value as ApprovalRequestStatus | "")}>
              <option value="">{t("approvals.filter.all")}</option>
              {approvalRequestStatuses.map((status) => (
                <option key={status} value={status}>
                  {t(`approvals.status.${status}`)}
                </option>
              ))}
            </SelectControl>
          </label>
          <label>
            {t("approvals.filter.template")}
            <SelectControl value={templateId} onChange={(e) => setTemplateId(e.target.value)}>
              <option value="">{t("approvals.filter.all")}</option>
              {templates.map((template) => (
                <option key={template.id} value={template.id}>
                  {template.name}
                </option>
              ))}
            </SelectControl>
          </label>
          <label>
            {t("approvals.filter.from")}
            <DateField max={to} value={from} onChange={(e) => setFrom(e.target.value)} />
          </label>
          <label>
            {t("approvals.filter.to")}
            <DateField min={from} value={to} onChange={(e) => setTo(e.target.value)} />
          </label>
          {filterCount > 0 && (
            <button
              type="button"
              className="text-button"
              onClick={() => {
                setState("");
                setTemplateId("");
                setFrom("");
                setTo("");
                setAfter(undefined);
              }}
            >
              {t("approvals.filter.clear")}
            </button>
          )}
        </div>
      )}
      <div className="am-options">
        {visible.map((item) => (
          <div className="am-option" key={item.id}>
            <label>
              <Checkbox
                checked={chosen.some((value) => value.id === item.id)}
                onChange={(e) =>
                  setChosen(e.target.checked ? [...chosen, item] : chosen.filter((value) => value.id !== item.id))
                }
              />
              <span className="am-option-title">
                <UserText>{item.title}</UserText>
                <small>
                  <UserText>{item.requester.name}</UserText>
                  {item.templateName && (
                    <>
                      {" "}
                      · <UserText>{item.templateName}</UserText>
                    </>
                  )}
                </small>
              </span>
              <span className="am-option-meta">
                {item.amount !== undefined && (
                  <span>{item.currency ? displayMoney(item.amount, item.currency) : item.amount}</span>
                )}
                <span>{t(`approvals.status.${item.status}`)}</span>
                <small>{displayDate(item.createdAt, locale, { dateStyle: "medium" })}</small>
              </span>
            </label>
            <IconButton
              icon={Eye}
              label={t("approvals.materials.preview", { name: item.title })}
              onClick={() => setPreview(item.id)}
            />
          </div>
        ))}
        {error ? (
          <p role="alert">{error}</p>
        ) : loading ? (
          <LoadingBar label={t("approvals.loading")} />
        ) : hasMore && last ? (
          <button
            type="button"
            className="text-button"
            onClick={() => setAfter({ id: last.id, createdAt: last.createdAt })}
          >
            {t("approvals.materials.loadMore")}
          </button>
        ) : (
          !visible.length && (
            <p>
              <output>{t("approvals.materials.empty")}</output>
            </p>
          )
        )}
      </div>
      <footer className="dialog-actions">
        <button type="button" className="text-button" onClick={onClose}>
          {t("approvals.action.cancel")}
        </button>
        <button type="button" className="primary" disabled={!chosen.length} onClick={() => onPick(chosen)}>
          {t("approvals.materials.add", { count: chosen.length })}
        </button>
      </footer>
      {preview && <LinkedRequest id={preview} onClose={() => setPreview("")} />}
    </Modal>
  );
}

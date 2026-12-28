import { useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { activityCalendar } from "@open-workspace/client-core/model";
import { DepartmentPicker } from "@open-workspace/client-core/people/DepartmentPicker";
import { Modal, errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { Download, ListFilter, Plus, Trash2, X } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad, focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { approvalRequestStatuses } from "@open-workspace/core/approvals";
import type {
  ApprovalCatalog,
  ApprovalMeasure,
  ApprovalReport,
  ApprovalReportFilter,
  ApprovalReportPreset,
} from "@open-workspace/core/approvals";
import { useEffect, useId, useState } from "react";
import { approvalsApi } from "./api";
import { DateField } from "./DateField";
import "./management.css";

const groups = ["categories", "departments", "templates", "stages", "trend"] as const;
type Group = (typeof groups)[number];
const ratio = (n: number, base: number) =>
  displayNumber(base ? n / base : 0, { style: "percent", maximumFractionDigits: 1 });

function csvCell(value: string | number) {
  const text = String(value);
  const safe = /^[\s\uFEFF]*[=+@-]|^[\t\r\n]/.test(text) ? "'" + text : text;
  return '"' + safe.replaceAll('"', '""') + '"';
}

export function Analytics({
  catalog,
  onOpen,
  initial,
}: {
  catalog: ApprovalCatalog;
  onOpen: (filter: ApprovalReportFilter) => void;
  initial: string | null;
}) {
  const t = useT();
  const title = useId();
  const days = activityCalendar();
  const [filter, setFilter] = useState<ApprovalReportFilter>({});
  const [group, setGroup] = useState<Group>("categories");
  const [report, setReport] = useState<ApprovalReport>();
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const [modal, setModal] = useState<"save" | "remove">();
  const [name, setName] = useState("");
  const [frequency, setFrequency] = useState<ApprovalReportPreset["frequency"]>("off");
  const [preset, setPreset] = useState(initial ?? "");
  const [refresh, setRefresh] = useState(0);
  const [initialized, setInitialized] = useState(!initial);
  const selected = report?.presets.find((r) => r.id === preset);
  const rows = report?.[group] ?? [];
  const from = filter.dateFrom === undefined ? "" : days.day(filter.dateFrom);
  const to = filter.dateTo === undefined ? "" : days.day(filter.dateTo);
  function apply(next: ApprovalReportFilter, id = "") {
    setFilter(next);
    setPreset(id);
  }
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        setBusy(true);
        setError("");
        void approvalsApi
          .report(filter)
          .then((value) => {
            if (!live) return;
            if (!initialized) {
              const saved = value.presets.find((r) => r.id === initial);
              setInitialized(true);
              if (saved) {
                apply(saved.filter, saved.id);
                return;
              }
            }
            setReport(value);
            setBusy(false);
          })
          .catch((cause) => {
            if (live) {
              setError(errorText(cause));
              setReport(undefined);
              setBusy(false);
            }
          });
        return () => {
          live = false;
        };
      }),
    [filter, refresh, initialized, initial],
  );

  async function save() {
    if (!report || busy) return;
    setBusy(true);
    setError("");
    try {
      const { id } = await approvalsApi.saveReport({
        revision: report.revision,
        ...(modal === "remove" ? { remove: preset } : { name: name.trim(), frequency, filter }),
      });
      setModal(undefined);
      setPreset(modal === "remove" ? "" : id);
      setRefresh((n) => n + 1);
    } catch (cause) {
      setError(errorText(cause));
      setBusy(false);
    }
  }

  function label(row: ApprovalMeasure, key: Group) {
    return (
      row.name ||
      t(
        key === "categories"
          ? "approvals.unclassified"
          : key === "templates"
            ? "approvals.report.removed"
            : "approvals.noDepartment",
      )
    );
  }
  function average(row: ApprovalMeasure) {
    if (!row.completed) return "—";
    const minutes = row.duration / row.completed / 60_000;
    if (minutes < 1) return t("approvals.report.less");
    return minutes < 60
      ? t("approvals.report.minutes", { count: Math.round(minutes) })
      : t("approvals.report.hours", { count: Math.round(minutes / 6) / 10 });
  }
  function drill(row: ApprovalMeasure) {
    if (!report) return;
    const selection: ApprovalReportFilter = { ...filter, dateFrom: report.dateFrom, dateTo: report.dateTo };
    if (group === "categories") selection.categoryId = row.id;
    if (group === "departments") selection.departmentId = row.id;
    if (group === "templates") selection.templateId = row.id;
    if (group === "trend") {
      selection.dateFrom = days.start(row.id);
      selection.dateTo = days.end(row.id) - 1;
    }
    onOpen(selection);
  }
  function download() {
    if (!report) return;
    const content = [
      [
        t("approvals.report.group"),
        t("approvals.report.name"),
        t("approvals.report.total"),
        t("approvals.report.pending"),
        t("approvals.report.overdue"),
        t("approvals.report.completed"),
        t("approvals.report.returned"),
        t("approvals.report.avgMinutes"),
      ],
      ...groups.flatMap((key) =>
        report[key].map((row) => [
          t(`approvals.report.${key}`),
          label(row, key),
          row.total,
          row.pending,
          row.overdue,
          row.completed,
          row.returned,
          row.completed ? Math.round(row.duration / row.completed / 600) / 100 : "",
        ]),
      ),
    ]
      .map((line) => line.map(csvCell).join(","))
      .join("\r\n");
    const url = URL.createObjectURL(new Blob(["\uFEFF", content], { type: "text/csv;charset=utf-8" }));
    const a = document.createElement("a");
    a.download = "approvals-" + days.day(report.dateFrom) + "-" + days.day(report.dateTo) + ".csv";
    a.href = url;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 0);
  }

  const total = report?.total;
  const close = () => {
    if (!busy) {
      setModal(undefined);
      setError("");
    }
  };
  const count = Object.values(filter).filter((value) => value !== undefined && value !== false).length;
  const max = Math.max(1, ...rows.map((r) => r.total));
  const backlog = report?.stages.filter((stage) => stage.overdue > 0).sort((a, b) => b.overdue - a.overdue)[0];
  const returned = report?.templates
    .filter((template) => template.returned > 0)
    .sort((a, b) => b.returned - a.returned)[0];
  return (
    <section className="ap-management">
      <div className="ap-management-head">
        <div>
          <h2>{t("approvals.analytics")}</h2>
          <p>{t("approvals.report.lead")}</p>
        </div>
        <div className="ap-actions">
          <Button variant="outlined" icon={Download} disabled={busy || !report} onClick={download}>
            {t("approvals.report.export")}
          </Button>
          <Button
            variant="filled"
            icon={Plus}
            disabled={busy || !report}
            onClick={() => {
              setName("");
              setFrequency("off");
              setModal("save");
            }}
          >
            {t("approvals.report.save")}
          </Button>
        </div>
      </div>
      <div className="ap-report-controls">
        <div className="ap-actions">
          <Button variant="tonal" icon={ListFilter} expanded={open} onClick={() => setOpen(!open)}>
            {count ? t("approvals.filter.count", { count }) : t("approvals.filter.toggle")}
          </Button>
          {!from && !to && <span>{t("approvals.report.range")}</span>}
          {report && (
            <span>
              {days.day(report.dateFrom)} – {days.day(report.dateTo)}
            </span>
          )}
          {!!count && <Button onClick={() => apply({})}>{t("approvals.filter.clear")}</Button>}
        </div>
        {!!report?.presets.length && (
          <div className="ap-actions">
            <label className="ap-field">
              <SelectControl
                value={preset}
                aria-label={t("approvals.report.saved")}
                onChange={(event) => {
                  const next = report.presets.find((r) => r.id === event.target.value);
                  apply(next?.filter ?? {}, next?.id);
                }}
              >
                <option value="">{t("approvals.report.saved")}</option>
                {report.presets.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.name} · {t(`approvals.report.${r.frequency}`)}
                  </option>
                ))}
              </SelectControl>
            </label>
            {selected && (
              <IconButton icon={Trash2} label={t("approvals.report.remove")} onClick={() => setModal("remove")} />
            )}
          </div>
        )}
      </div>
      {open && (
        <div className="ap-filters">
          <label>
            <span>{t("approvals.filter.from")}</span>
            <DateField
              value={from}
              max={to}
              onChange={(e) => apply({ ...filter, dateFrom: days.bounds(e.target.value)?.start })}
            />
          </label>
          <label>
            <span>{t("approvals.filter.to")}</span>
            <DateField
              value={to}
              min={from}
              onChange={(e) => {
                const date = days.bounds(e.target.value);
                apply({ ...filter, dateTo: date ? date.end - 1 : undefined });
              }}
            />
          </label>
          <label>
            <span>{t("approvals.filter.kind")}</span>
            <SelectControl
              value={filter.kind ?? ""}
              onChange={(e) =>
                apply({
                  ...filter,
                  templateId: e.target.value === "file" ? undefined : filter.templateId,
                  kind: (e.target.value || undefined) as ApprovalReportFilter["kind"],
                })
              }
            >
              <option value="">{t("approvals.filter.all")}</option>
              <option value="file">{t("approvals.subject.file")}</option>
              <option value="template">{t("approvals.subject.template")}</option>
            </SelectControl>
          </label>
          <label>
            <span>{t("approvals.filter.template")}</span>
            <SelectControl
              disabled={filter.kind === "file"}
              value={filter.templateId ?? ""}
              onChange={(e) => apply({ ...filter, templateId: e.target.value || undefined })}
            >
              <option value="">{t("approvals.filter.all")}</option>
              {report?.templateOptions.map((template) => (
                <option key={template.id} value={template.id}>
                  {template.name}
                </option>
              ))}
            </SelectControl>
          </label>
          <label>
            <span>{t("approvals.classification")}</span>
            <SelectControl
              value={filter.categoryId === undefined ? "" : "c" + filter.categoryId}
              onChange={(e) => apply({ ...filter, categoryId: e.target.value ? e.target.value.slice(1) : undefined })}
            >
              <option value="">{t("approvals.filter.all")}</option>
              {catalog.categories
                .filter((c) => filter.original || !c.mergedInto)
                .map((c) => (
                  <option key={c.id} value={"c" + c.id}>
                    {c.name}
                  </option>
                ))}
              <option value="c">{t("approvals.unclassified")}</option>
            </SelectControl>
          </label>
          <div className="ap-field">
            <span>{t("approvals.department")}</span>
            <DepartmentPicker
              items={catalog.departments}
              label={t("approvals.department")}
              empty={t("approvals.filter.all")}
              ids={filter.departmentId ? [filter.departmentId] : []}
              onChange={(ids) => apply({ ...filter, departmentId: ids[0] })}
            />
          </div>
          <label>
            <span>{t("approvals.filter.state")}</span>
            <SelectControl
              value={filter.state ?? ""}
              onChange={(e) =>
                apply({ ...filter, state: (e.target.value || undefined) as ApprovalReportFilter["state"] })
              }
            >
              <option value="">{t("approvals.filter.all")}</option>
              {approvalRequestStatuses.map((s) => (
                <option key={s} value={s}>
                  {t(`approvals.status.${s}`)}
                </option>
              ))}
            </SelectControl>
          </label>
          {catalog.categories.some((c) => c.mergedInto) && (
            <label>
              <span>{t("approvals.grouping")}</span>
              <SelectControl
                value={filter.original ? "original" : "current"}
                onChange={(e) => apply({ ...filter, categoryId: undefined, original: e.target.value === "original" })}
              >
                <option value="current">{t("approvals.combined")}</option>
                <option value="original">{t("approvals.original")}</option>
              </SelectControl>
            </label>
          )}
        </div>
      )}
      {error && !modal && (
        <p role="alert" className="ap-error">
          {error}
        </p>
      )}
      {busy && !modal && <LoadingBar />}
      {report && total && (
        <div aria-busy={busy}>
          <div className="ap-metrics">
            {(
              [
                ["total", displayNumber(total.total)],
                ["pending", displayNumber(total.pending)],
                ["overdue", displayNumber(total.overdue)],
                ["average", average(total)],
              ] as const
            ).map(([id, value]) => (
              <div key={id}>
                <span>{t(`approvals.report.${id}`)}</span>
                <strong>{value}</strong>
              </div>
            ))}
          </div>
          {(backlog || returned) && (
            <aside className="ap-help">
              <strong>{t("approvals.author.insights")}</strong>
              {backlog && (
                <p>{t("approvals.author.backlog", { step: label(backlog, "stages"), count: backlog.overdue })}</p>
              )}
              {returned && (
                <p>
                  {t("approvals.author.returns", { template: label(returned, "templates"), count: returned.returned })}
                </p>
              )}
            </aside>
          )}
          <div className="ap-breakdown">
            <label className="ap-field ap-group-picker">
              <SelectControl
                aria-label={t("approvals.report.group")}
                value={group}
                onChange={(e) => setGroup(e.target.value as Group)}
              >
                {groups.map((key) => (
                  <option key={key} value={key}>
                    {t(`approvals.report.${key}`)}
                  </option>
                ))}
              </SelectControl>
            </label>
            <nav className="ap-actions" aria-label={t("approvals.report.group")}>
              {groups.map((key) => (
                <Button key={key} aria-pressed={group === key} onClick={() => setGroup(key)}>
                  {t(`approvals.report.${key}`)}
                </Button>
              ))}
            </nav>
            <p className="ap-caption">
              {t(group === "stages" ? "approvals.report.stageHint" : "approvals.report.drill")}
            </p>
            {rows.length === 0 ? (
              <p className="ap-empty">{t("approvals.report.empty")}</p>
            ) : (
              <>
                <div className="ap-measure ap-columns" aria-hidden="true">
                  {["name", "total", "pending", "rate", "returned", "average"].map((id) => (
                    <span key={id}>{t(`approvals.report.${id}`)}</span>
                  ))}
                </div>
                {rows.map((row) => (
                  <div className="ap-measure" key={row.id}>
                    <div>
                      {group === "stages" || !row.total ? (
                        <strong>{label(row, group)}</strong>
                      ) : (
                        <button type="button" disabled={busy} onClick={() => drill(row)}>
                          {label(row, group)}
                        </button>
                      )}
                      <div className="ap-meter">
                        <span style={{ width: (row.total / max) * 100 + "%" }} />
                      </div>
                    </div>
                    {(
                      [
                        [
                          "total",
                          displayNumber(row.total) +
                            (group === "categories" ? " · " + ratio(row.total, total.total) : ""),
                        ],
                        ["pending", displayNumber(row.pending)],
                        ["rate", ratio(row.overdue, row.pending)],
                        ["returned", displayNumber(row.returned)],
                        ["average", average(row)],
                      ] as const
                    ).map(([key, value]) => (
                      <span key={key}>
                        <small>{t(`approvals.report.${key}`)}</small>
                        {value}
                      </span>
                    ))}
                  </div>
                ))}
              </>
            )}
          </div>
          <p className="ap-caption">{t("approvals.report.note")}</p>
        </div>
      )}
      {modal && (
        <Modal className="ap-modal ap-compact ap-edit-category" labelledBy={title} onClose={close}>
          <div className="ap-panel-head">
            <h2 id={title}>{t(modal === "remove" ? "approvals.report.remove" : "approvals.report.save")}</h2>
            <IconButton icon={X} label={t("approvals.action.close")} onClick={close} />
          </div>
          <div className="ap-modal-body ap-form">
            {modal === "remove" ? (
              <p>{t("approvals.report.confirm", { name: selected?.name ?? "" })}</p>
            ) : (
              <>
                <label className="ap-field">
                  <span>{t("approvals.report.title")}</span>
                  <input ref={focusOnMount} value={name} maxLength={80} onChange={(e) => setName(e.target.value)} />
                </label>
                <label className="ap-field">
                  <span>{t("approvals.report.digest")}</span>
                  <SelectControl value={frequency} onChange={(e) => setFrequency(e.target.value as typeof frequency)}>
                    {["off", "weekly", "monthly"].map((key) => (
                      <option key={key} value={key}>
                        {t(`approvals.report.${key}`)}
                      </option>
                    ))}
                  </SelectControl>
                </label>
                <p className="ap-caption">{t("approvals.report.private")}</p>
              </>
            )}
            {error && (
              <p role="alert" className="ap-error">
                {error}
              </p>
            )}
          </div>
          <footer className="ap-modal-footer">
            <Button disabled={busy} onClick={close}>
              {t("approvals.action.cancel")}
            </Button>
            <Button
              variant={modal === "save" ? "filled" : "danger"}
              disabled={busy || (modal === "save" && !name.trim())}
              onClick={save}
            >
              {t(modal === "save" ? "approvals.action.save" : "approvals.action.remove")}
            </Button>
          </footer>
        </Modal>
      )}
    </section>
  );
}

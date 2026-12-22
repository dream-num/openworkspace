import { useId, useState } from "react";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayFormats, displayNumber } from "@open-workspace/client-core/localization";
import { displayDate, formatWhen } from "@open-workspace/client-core/model";
import { Modal } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Tabs } from "@open-workspace/client-core/ui/Tabs";
import { ChevronRight, CircleAlert, Info, ListChecks, Plus, RefreshCw, X } from "@open-workspace/client-core/ui/icons";
import { monthlyBuckets, workDates, type Activity, type Category } from "./activity";
import { ActivityFeed, eventDetail, icons, sourceStatus, type useOverview } from "./Overview";
import type { Results, Row } from "./sources";

interface Slice {
  label: string;
  tab: string;
  count: number;
  rows?: Row[];
  actions?: Activity["action"][];
}

interface Inspection { kind: Category; part?: number; bucket?: string }

interface MetricProps {
  summary: ReturnType<typeof useOverview>;
  data: Results;
  enabled: Category[];
  destination(kind: Category): string | undefined;
  addTask(): void;
  refresh(): void;
  refreshing: boolean;
}

export function Metrics(props: MetricProps) {
  const { summary, data, enabled } = props;
  const t = useT();
  const locale = useLocale();
  const [view, inspect] = useState<Inspection>();
  const { recent, buckets } = summary;
  const series = buckets.length > 31 ? monthlyBuckets(buckets) : buckets;
  const totals = { tasks: 0, calendar: 0, drive: 0, mail: 0, approvals: 0, chat: 0 };
  for (const entry of recent) totals[entry.kind]++;
  const tasks = data.tasks?.rows ?? [];
  const rooms = data.chat?.messages ?? [];
  const current = (key: string, tab: string, rows: Row[], count = rows.length): Slice => ({
    label: t(key, { count }), tab: t(tab), count, rows,
  });
  const history = (key: string, tab: string, ...actions: Activity["action"][]): Slice => {
    const count = recent.filter(item => actions.includes(item.action)).length;
    return { label: t(key, { count }), tab: t(tab), actions, count };
  };
  const parts: Record<Category, Slice[]> = {
    tasks: [current("workbench.openCount", "workbench.tab.open", tasks),
      current("workbench.lateCount", "workbench.state.overdue", tasks.filter(row => row.overdue))],
    calendar: data.agenda ? [current("workbench.aheadCount", "workbench.title.calendar", data.agenda.rows)] : [],
    drive: [history("workbench.createdCount", "workbench.tab.created", "created"),
      history("workbench.editedCount", "workbench.tab.edited", "edited")],
    mail: [history("workbench.receivedCount", "workbench.tab.received", "received"),
      history("workbench.sentCount", "workbench.tab.sent", "outgoing")],
    approvals: [history("workbench.filedCount", "workbench.tab.filed", "submitted"),
      history("workbench.reviewedCount", "workbench.tab.reviewed", "decided", "returned")],
    chat: [current("workbench.unreadCount", "workbench.unread", rooms.filter(row => row.unread)),
      current("workbench.mention", "workbench.tab.mentions", rooms.filter(row => row.mentions), data.chat?.mentions ?? 0)],
  };
  return <>
    <section className="wb-metrics" aria-label={t("workbench.stats")}>
      {enabled.map(kind => {
        const Icon = icons[kind];
        const status = sourceStatus(data, kind);
        const values = series.map(bucket => bucket.entries.filter(item => item.kind === kind).length);
        const total = totals[kind];
        const count = status === "ready" ? displayNumber(total) : status === "partial" && total ? displayNumber(total) + "+" : "—";
        const max = Math.max(1, ...values);
        const label = t(`workbench.stat.${kind}`);
        return <div key={kind} className={"wb-metric wb-tone-" + kind}>
          <button type="button" className="wb-inspect" aria-haspopup="dialog" onClick={() => inspect({ kind })}>
            <span className="wb-metric-top"><span className="wb-mark"><Icon size={16} aria-hidden/></span>{label}
              <ChevronRight size={14} aria-hidden/></span>
            <strong>{count}</strong>
          </button>
          {status === "ready" && values.filter(value => value > 0).length > 1 && <div className="wb-spark" role="group" aria-label={label}>
            {values.map((value, index) => {
              const bucket = series[index];
              const date = displayDate(bucket.start, locale, buckets.length > 31
                ? { year: "numeric", month: "long" } : { dateStyle: "medium" });
              const title = t("workbench.bucket", { date, count: value });
              return <button type="button" key={bucket.date} title={title} aria-label={title} aria-haspopup="dialog"
                tabIndex={-1} onClick={() => inspect({ kind, bucket: bucket.date })}>
                <i style={{ height: Math.max(6, 100 * value / max) + "%", opacity: value ? 1 : .2 }}/>
              </button>;
            })}
          </div>}
          <small>{status === "ready" ? parts[kind].length ? parts[kind].map((part, i) => <span key={i} className={kind === "tasks" && i === 1 && part.count ? "wb-late" : undefined}>
            {i > 0 && " · "}<button type="button" aria-haspopup="dialog" onClick={() => inspect({ kind, part: i })}>{part.label}</button>
          </span>) : data.agenda === null ? t("workbench.partial") : <LoadingBar label={t("workbench.loading")}/>
            : status === "loading" ? <LoadingBar label={t("workbench.loading")}/> : t(status === "missing" ? "workbench.mailMissing"
              : status === "partial" ? "workbench.incomplete" : "workbench.partial")}</small>
        </div>;
      })}
    </section>
    {view && <Inspector {...props} view={view} inspect={inspect} total={totals[view.kind]} parts={parts[view.kind]}/>}
  </>;
}

function Inspector({ summary, data, enabled, destination, addTask, refresh, refreshing, view, inspect, total, parts }: MetricProps & {
  view: Inspection; inspect(view?: Inspection): void; total: number; parts: Slice[];
}) {
  const t = useT();
  const titleId = useId();
  const { kind } = view;
  const Icon = icons[kind];
  const status = sourceStatus(data, kind);
  const active = status === "ready" && view.part !== undefined ? parts[view.part] : undefined;
  const selected = active ? parts.indexOf(active) + 1 : 0;
  const dates = summary.buckets;
  const href = destination(kind);
  const close = () => inspect(undefined);
  const preview = parts[0]?.rows;
  const empty = active ? active.count === 0 : total === 0;
  const showPreview = !active && !!preview?.length;
  const tabs = [{ tab: t(`workbench.tab.${kind}`), count: total }, ...parts];
  const retry = <Button variant="tonal" icon={RefreshCw} disabled={refreshing} onClick={refresh}>{t("workbench.refresh")}</Button>;
  function startTask() {
    close();
    // Let the dialog restore focus before the task form takes it.
    requestAnimationFrame(addTask);
  }

  function content() {
    if (status === "loading") return <LoadingBar label={t("workbench.loading")}/>;
    if (status === "missing") return <div className="wb-detail-empty">
      <span className="wb-mark"><Icon size={24} aria-hidden/></span>
      <h3>{t("workbench.mailMissing")}</h3>
      {data.mail?.canConnect && <Button variant="tonal" href="#/mail?setup=1">{t("workbench.connect")}</Button>}
    </div>;
    if (status === "failed" && !total) return <div className="wb-detail-empty" role="status">
      <CircleAlert size={24} aria-hidden/>
      <p>{t("workbench.unavailable")}</p>
      {retry}
    </div>;
    if (status === "ready" && empty) return <>
      <div className="wb-detail-empty">
        <span className="wb-mark"><Icon size={24} aria-hidden/></span>
        <h3>{active ? t(active.rows ? "workbench.noneNow" : "workbench.quiet") : t(`workbench.noActivity.${kind}`)}</h3>
        <p>{t(active?.rows ? `workbench.now.${kind}` : `workbench.counts.${kind}`)}</p>
        {kind === "tasks" && !showPreview &&
          <Button variant="tonal" icon={Plus} onClick={startTask}>{t("workbench.newTask")}</Button>}
        {kind === "calendar" && !showPreview &&
          <Button variant="tonal" icon={Plus} href="#/calendar?create=event">{t("workbench.schedule")}</Button>}
      </div>
      {showPreview && <section className="wb-preview">
        <h3>{parts[0].label}</h3>
        <CurrentRows kind={kind} rows={preview.slice(0, 3)}/>
      </section>}
    </>;
    return <>
      <p className="wb-count-note"><Info size={16} aria-hidden/>
        {t(active?.rows ? `workbench.now.${kind}` : `workbench.counts.${kind}`)}</p>
      {active?.rows ? <CurrentRows rows={active.rows} kind={kind}/> :
        <ActivityFeed data={data} summary={summary} selected={kind} enabled={enabled} detail={view} actions={active?.actions}/>}
    </>;
  }

  return <Modal className={"wb-details wb-tone-" + kind} labelledBy={titleId} onClose={close}>
    <header>
      <span className="wb-mark"><Icon size={24} aria-hidden/></span>
      <div>
        <h2 id={titleId}>{t(active ? `workbench.feed.${kind}` : `workbench.stat.${kind}`)}</h2>
        <small>{active?.rows ? t(kind === "calendar" ? "workbench.title.calendar" : "workbench.current")
          : workDates(dates[0].date, dates[dates.length - 1].date, displayFormats())}</small>
      </div>
      <IconButton icon={X} label={t("workspace.close")} onClick={close}/>
    </header>
    {status === "ready" && parts.length ?
      <Tabs className="wb-detail-tabs" aria-label={t(`workbench.feed.${kind}`)} value={String(selected)}
        onValueChange={value => inspect({ kind, part: value === "0" ? undefined : Number(value) - 1 })}
        items={tabs.map(({ tab, count }, index) => ({
          value: String(index),
          label: <><strong>{displayNumber(count)}</strong> {tab}</>,
          panel: selected === index ? content() : null,
        }))}/> :
      <div className="wb-detail-body">
        {kind === "calendar" && status === "ready" && data.agenda === null && <div className="wb-retry" role="status">
          <span>{t("workbench.agendaUnavailable")}</span>{retry}
        </div>}
        {content()}
        {((status === "failed" && total > 0) || (kind === "mail" && status === "partial")) && retry}
      </div>}
    {href && status !== "missing" && <footer>
      <Button href={href}>{t(`workbench.open.${kind}`)}<ChevronRight size={18} aria-hidden/></Button>
    </footer>}
  </Modal>;
}

function CurrentRows({ rows, kind }: { rows: Row[]; kind: Category }) {
  const t = useT();
  const locale = useLocale();
  const [limit, setLimit] = useState(20);
  const Icon = kind === "tasks" ? ListChecks : icons[kind];
  return <>
    {rows.slice(0, limit).map(row => <a key={row.href} className="wb-row" href={row.href}>
      <span className="wb-mark"><Icon size={18} aria-hidden/></span>
      <span className="wb-copy"><bdi>{row.title}</bdi>
        {kind === "calendar" ? <small>{eventDetail(row, locale)}</small>
          : row.detail && <small className={row.overdue ? "wb-late" : ""}>{row.detail}</small>}</span>
      {"mentions" in row && typeof row.mentions === "number" && row.mentions > 0
        ? <small>{t("workbench.mention", { count: row.mentions })}</small>
        : row.at !== undefined && kind === "chat" && <small>{formatWhen(row.at, locale)}</small>}
      <ChevronRight size={16} aria-hidden/>
    </a>)}
    {limit < rows.length && <Button onClick={() => setLimit(limit + 20)}>{t("workbench.loadMore")}</Button>}
  </>;
}

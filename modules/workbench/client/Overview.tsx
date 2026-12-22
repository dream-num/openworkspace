import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { useMemo, useState, type ReactNode } from "react";
import { describe } from "@open-workspace/client-core/apps";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayFormats, displayNumber } from "@open-workspace/client-core/localization";
import { activityCalendar, displayDate, formatWhen } from "@open-workspace/client-core/model";
import { ProductIcon } from "@open-workspace/client-core/shell";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { CalendarDays, Check, ChevronRight, ClipboardList, FileText, FolderKanban, Mail, MessagesSquare } from "@open-workspace/client-core/ui/icons";
import { activityByDay, categories, linkedWork, monthlyBuckets, workDates, type Activity, type Category, type WorkWindow } from "./activity";
import type { Results, Row } from "./sources";

export const icons = { approvals: ClipboardList, tasks: Check, calendar: CalendarDays, drive: FileText, mail: Mail, chat: MessagesSquare };
type Summary = ReturnType<typeof activityByDay>;
type Filter = Category | "all";

export function useOverview(data: Results, personal: Activity[], window: WorkWindow) {
  return useMemo(() => {
    const records = [...personal, ...Object.values(data).flatMap(batch => batch?.history ?? [])];
    const summary = activityByDay(window, records, data.insights?.daily);
    const projects = linkedWork(data.projects?.projects ?? [], summary.recent);
    return { ...summary, projects, window };
  }, [data, personal, window]);
}

type Overview = ReturnType<typeof useOverview>;

export function eventWhen(row: Row, locale: string) {
  const date = { month: "short", day: "numeric" } as const;
  const time = { hour: "numeric", minute: "2-digit" } as const;
  if (row.end === undefined) return displayDate(row.at!, locale, date);
  const days = activityCalendar(row.at);
  const end = days.day(row.end) === days.today ? time : { ...date, ...time };
  return displayDate(row.at!, locale, { ...date, ...time }) + " – " + displayDate(row.end, locale, end);
}

export function eventDetail(row: Row, locale: string) {
  return [eventWhen(row, locale), row.detail].filter(Boolean).join(" · ");
}

function duration(minutes: number, t: ReturnType<typeof useT>) {
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (!hours) return t("workbench.minutes", { count: rest });
  return t("workbench.hours", { count: hours }) + (rest ? " " + t("workbench.minutes", { count: rest }) : "");
}

export function sourceStatus(data: Results, kind: Category) {
  const batches = kind === "mail" ? [data.mail, data.outbox] : kind === "calendar" ? [data.calendar]
    : kind === "drive" ? [data.evidence] : [data.evidence, data[kind]];
  if (batches.includes(null)) return "failed";
  if (batches.includes(undefined)) return "loading";
  if (kind === "mail" && data.mail?.noMailbox) return "missing";
  if (batches.some(batch => batch?.incomplete || batch?.partial?.some(source => source === kind))) return "partial";
  return "ready";
}

interface ActivityProps {
  summary: Overview;
  data: Results;
  enabled: Category[];
  selected: Filter;
  detail?: { bucket?: string };
  actions?: Activity["action"][];
  choose?(filter: Filter): void;
  project?: string;
  footer?: ReactNode;
  reviewLast?(): void;
  chooseProject?(href?: string): void;
}

export function ActivityFeed({ summary, enabled, data, selected, choose, project, chooseProject, footer, reviewLast, detail, actions }: ActivityProps) {
  const t = useT();
  const locale = useLocale();
  const [month, setMonth] = useState(detail?.bucket?.length === 7 ? detail.bucket : undefined);
  const [day, setDay] = useState(detail?.bucket?.length === 10 ? detail.bucket : undefined);
  const [fileKind, setFileKind] = useState<string>();
  const pageSize = detail ? 20 : 5;
  const [limit, setLimit] = useState(pageSize);
  const { buckets, recent, projects } = summary;
  const focus = projects.find(row => row.project.href === project);
  const allowed = focus && new Set(focus.entries);
  const fileKinds = new Map<string, number>();
  if (selected === "drive") {
    for (const { fileKind: kind, action } of focus?.entries ?? recent) {
      if (kind && (!actions || actions.includes(action))) fileKinds.set(kind, (fileKinds.get(kind) ?? 0) + 1);
    }
  }
  const activeKind = fileKind && fileKinds.has(fileKind) ? fileKind : undefined;
  const matches = (entry: Activity) => (selected === "all" || entry.kind === selected)
    && (!actions || actions.includes(entry.action)) && (!allowed || allowed.has(entry)) && (!activeKind || entry.fileKind === activeKind);
  const dates = buckets.filter(bucket => !month || bucket.date.startsWith(month));
  const byMonth = !month && dates.length > 31;
  const filtered = dates.map(bucket => ({ ...bucket, entries: bucket.entries.filter(matches) }));
  const daily = byMonth ? monthlyBuckets(filtered) : filtered;
  const active = daily.find(bucket => bucket.date === day);
  const items = active?.entries ?? filtered.slice().reverse().flatMap(bucket => bucket.entries);
  const openTasks = detail && selected === "tasks" ? new Set(data.tasks?.rows.map(row => row.href)) : undefined;
  const max = Math.max(1, ...daily.map(bucket => bucket.entries.length));
  const tabs: Filter[] = ["all", ...enabled];
  const labels = (at: number) => displayDate(at, locale, { month: "numeric", day: "numeric" });
  const tick = (at: number) => byMonth ? displayDate(at, locale, { month: "short" }) : labels(at);
  const sources = selected === "all" ? enabled : [selected];
  const statuses = sources.map(kind => sourceStatus(data, kind));
  const partial = statuses.includes("failed") || statuses.includes("partial");
  const loading = statuses.includes("loading");
  const limited = data.mail?.incomplete || data.outbox?.incomplete;
  const empty = !loading && !partial && !recent.length;
  const related = projects.filter(row => row.entries.length).slice(0, 3);
  return <section className="wb-footprint" id={detail ? undefined : "wb-activity"} tabIndex={-1} aria-label={t("workbench.updates")}>
    {choose && <div className="wb-section-top">
      <h2>{t("workbench.updates")}</h2>
      <div className="wb-feed-tabs" role="group" aria-label={t("workbench.filterActivity")}>
        {tabs.map(id => <button type="button" key={id} aria-pressed={selected === id}
          onClick={() => { choose(id); setLimit(pageSize); setDay(undefined); setFileKind(undefined); }}>
          {id !== "all" && <i className={"wb-dot wb-tone-" + id} aria-hidden/>}{t(`workbench.feed.${id}`)}
        </button>)}
      </div>
    </div>}
    {focus && chooseProject && <button type="button" className="wb-clear" onClick={() => chooseProject()}>
      <FolderKanban size={16}/><bdi>{focus.project.title}</bdi>{t("workbench.clearFilter")}
    </button>}
    {chooseProject && !focus && selected === "all" && related.length > 0 && <div className="wb-related">
      <small>{t("workbench.related")}</small>
      {related.map(({ project, entries }) => <button type="button" key={project.href} onClick={() => chooseProject(project.href)}>
        <FolderKanban size={14} aria-hidden/><bdi>{project.title}</bdi><span>{displayNumber(entries.length)}</span>
      </button>)}
    </div>}
    {fileKinds.size > 0 && <div className="wb-kinds">
      {[...fileKinds].map(([kind, count]) => <button type="button" key={kind} aria-pressed={kind === fileKind}
        onClick={() => { setFileKind(kind === fileKind ? undefined : kind); setDay(undefined); setLimit(pageSize); }}>
        <ProductIcon kind={kind} size={16}/>{describe(kind).label} <span>{displayNumber(count)}</span>
      </button>)}
    </div>}
    {daily.length > 1 && daily.some(bucket => bucket.entries.length) && <div className="wb-plot" role="group" aria-label={t(byMonth ? "workbench.byMonth" : "workbench.byDay")}>
      {daily.map((bucket, index) => {
        const count = bucket.entries.length;
        const title = t("workbench.bucket", { date: byMonth ? displayDate(bucket.start, locale, { year: "numeric", month: "long" }) : labels(bucket.start), count });
        const step = Math.ceil(daily.length / 6);
        const showDate = daily.length <= 7 || (index % step === 0 && daily.length - index > step / 2 + 1) || index === daily.length - 1;
        return <button type="button" key={bucket.date} title={title} aria-label={title} aria-pressed={active === bucket}
          onClick={() => {
            if (byMonth) setMonth(bucket.date);
            else setDay(active === bucket ? undefined : bucket.date);
            setLimit(pageSize);
          }}>
          <span className="wb-stack">
            {!!count && daily.length <= 7 && <small>{displayNumber(count)}</small>}
            {categories.map(kind => {
              const n = bucket.entries.filter(item => item.kind === kind).length;
              return n > 0 && <i key={kind} className={"wb-tone-" + kind} style={{ height: 64 * n / max + "%" }}/>;
            })}
          </span>
          <small>{showDate && tick(bucket.start)}</small>
        </button>;
      })}
    </div>}
    {!empty && <div className="wb-feed-info">
      {!!items.length && <small>{detail && !active && !month ? t("workbench.records", { count: items.length }) : t("workbench.rangeCount", {
        range: active ? labels(active.start) : dates.length === 1 ? labels(dates[0].start)
          : workDates(dates[0].date, dates[dates.length - 1].date, displayFormats()), count: items.length,
      })}</small>}
      {(active || month) && <button type="button" onClick={() => { setDay(undefined); setMonth(undefined); setLimit(pageSize); }}>{t("workbench.wholePeriod")}</button>}
      {!detail && <details><summary>{t("workbench.howCounted")}</summary><p>{t("workbench.method")}</p></details>}
    </div>}
    {partial && <p role="status">{t("workbench.partialNote")}</p>}
    {limited && (selected === "mail" || selected === "all") && <p>{t("workbench.limitedMail")}</p>}
    {!items.length && loading && <LoadingBar label={t("workbench.loading")}/>}
    {!items.length && !loading && !partial && <div className="wb-quiet">
      {empty && selected === "all" ? <>
        <span className="wb-symbol wb-projects"><CalendarDays size={20} aria-hidden/></span>
        <div><strong>{t(reviewLast ? "workbench.firstWeek" : "workbench.quiet")}</strong>
          <p>{t(enabled.includes("tasks") && enabled.includes("drive") ? "workbench.firstHint" : "workbench.emptyHint")}</p>
        </div>
      </> : <p>{t("workbench.quiet")}</p>}
      {reviewLast && selected === "all" && <button type="button" onClick={reviewLast}>{t("workbench.reviewLast")}</button>}
      {!active && choose && selected !== "all" && <button type="button" onClick={() => choose("all")}>{t("workbench.showAll")}</button>}
    </div>}
    {items.slice(0, limit).map(entry => {
      const Icon = icons[entry.kind];
      const linked = !focus && projects.find(item => item.entries.includes(entry));
      const showTime = detail && (entry.kind === "tasks" || entry.kind === "calendar" || entry.kind === "chat");
      const subtitle = !showTime ? [t(`workbench.action.${entry.action}`), entry.person].filter(Boolean).join(" · ")
        : entry.kind === "calendar" ? eventDetail(entry, locale)
        : displayDate(entry.at, locale, { dateStyle: "medium", timeStyle: "short" });
      return <a key={entry.action + entry.href + entry.at} className={"wb-row wb-activity-item wb-tone-" + entry.kind} href={entry.href}>
        {entry.fileKind ? <ProductIcon kind={entry.fileKind} size={30}/> : entry.person
          ? <PersonChip id={entry.personId} name={entry.person} size={32} avatarOnly embedded/> : <span className="wb-mark"><Icon size={18}/></span>}
        <span className="wb-copy"><bdi>{entry.unread && <i className="wb-dot"/>}{entry.title}</bdi>
          <small>{subtitle}{detail && linked && <> · <bdi>{linked.project.title}</bdi></>}</small></span>
        {!detail && linked && <span className="wb-context"><FolderKanban size={14}/><bdi>{linked.project.title}</bdi></span>}
        {openTasks?.has(entry.href) && <small className="wb-tag wb-tasks">{t("workbench.reopened")}</small>}
        {!showTime && <small>{formatWhen(entry.at, locale)}</small>}
        {detail && <ChevronRight size={16} aria-hidden/>}
      </a>;
    })}
    <div className="wb-feed-actions">
      {items.length > limit && <button type="button" onClick={() => setLimit(value => value + 10)}>{t("workbench.loadMore")}</button>}
      {(!!items.length || !!data.approved?.rows.length || !!data.tasks?.rows.length || !!data.approvals?.rows.length) && footer}
    </div>
  </section>;
}

export function Communications({ summary, data, channels }: {
  summary: Overview; data: Results; channels: ("chat" | "mail")[];
}) {
  const t = useT();
  const locale = useLocale();
  const [filter, setFilter] = useState<"all" | "mail" | "chat">("all");
  const enabled = channels.filter(id => filter === "all" || filter === id);
  const sources = enabled.includes("mail") ? [...enabled, "outbox" as const] : enabled;
  const messages = [
    ...summary.recent.filter(entry => entry.kind === "mail" && enabled.includes("mail")),
    ...(data.chat?.messages ?? []).filter(entry => enabled.includes("chat") && entry.at >= summary.window.start && entry.at < summary.window.end),
  ];
  const priority = (item: Activity) => item.mentions ? 2 : item.unread ? 1 : 0;
  messages.sort((a, b) => priority(b) - priority(a) || b.at - a.at);
  const failed = sources.some(id => data[id] === null);
  const loading = sources.some(id => !data[id]);
  return <>
    {channels.length > 1 && <div className="wb-feed-tabs">
      {(["all", "chat", "mail"] as const).map(id => <button key={id} type="button" aria-pressed={filter === id}
        onClick={() => setFilter(id)}>{t(`workbench.inbox.${id}`)}</button>)}
    </div>}
    {failed && <p role="status">{t("workbench.unavailable")}</p>}
    {!messages.length && !failed && (loading ? <LoadingBar label={t("workbench.loading")}/> : <p>{t("workbench.contactEmpty")}</p>)}
    {messages.slice(0, 5).map(item => {
      const sender = item.person || t(`workbench.action.${item.action}`);
      return <a key={item.action + item.href} href={item.href} className={"wb-row wb-tone-" + item.kind}>
        <PersonChip id={item.personId} name={sender} size={32} avatarOnly embedded/>
        <span className="wb-copy"><bdi>{item.kind === "mail" ? sender : item.title}</bdi>
          <small>{item.kind === "mail" ? item.title : sender}</small></span>
        <small className="wb-stamp">{formatWhen(item.at, locale)}
          {item.unread && <span>{item.mentions ? t("workbench.mention", { count: item.mentions }) : t("workbench.unread")}</span>}
        </small>
      </a>;
    })}
  </>;
}

export function TimeSummary({ summary }: { summary: Summary }) {
  const t = useT();
  const { buckets } = summary;
  if (!buckets.some(day => day.insights)) return null;
  const meetings = buckets.reduce((a, b) => a + (b.insights?.meetingMinutes ?? 0), 0);
  const focus = buckets.reduce((a, b) => a + (b.insights?.focusMinutes ?? 0), 0);
  if (!(meetings + focus)) return null;
  return <div className="wb-time">
    <small>{t("workbench.periodTime")} · {workDates(buckets[0].date, buckets[buckets.length - 1].date, displayFormats())}</small>
    <div><span>{t("workbench.meetingTime")}</span><strong>{duration(meetings, t)}</strong></div>
    <div><span>{t("workbench.focusTime")}</span><strong>{duration(focus, t)}</strong></div>
    <div className="wb-duration" aria-hidden><i style={{ width: meetings / (meetings + focus) * 100 + "%" }}/></div>
  </div>;
}

export function ProjectWork({ summary, data, focus }: { summary: Overview; data: Results; focus(href: string): void }) {
  const t = useT();
  const locale = useLocale();
  const [limit, setLimit] = useState(12);
  const open = new Set(data.tasks?.rows.map(row => row.resource));
  return <div className="wb-project-cards">
    {summary.projects.slice(0, limit).map(({ project, entries }) => {
      const tasks = new Set(project.resources.filter(key => open.has(key)));
      const latest = entries[0];
      return <article key={project.href}>
        <a href={project.href}><span className="wb-symbol wb-projects"><FolderKanban size={18}/></span>
          <span className="wb-copy"><bdi>{project.title}</bdi><small>{t("workbench.memberCount", { count: project.members })}
            {data.tasks && " · " + t("workbench.projectTasks", { count: tasks.size })}</small></span>
          {project.due && <small>{t("workbench.due", { date: displayDate(project.due, locale, { month: "short", day: "numeric" }) })}</small>}
          <ChevronRight size={16} aria-hidden/>
        </a>
        {!!latest && <button type="button" title={latest.title} onClick={() => focus(project.href)}>
          <span>{t("workbench.projectActivity", { count: entries.length })}</span><bdi>{latest.title}</bdi>
        </button>}
        {!latest && <small>{t("workbench.updated", { when: formatWhen(project.at!, locale) })}</small>}
      </article>;
    })}
    {summary.projects.length > limit && <button type="button" onClick={() => setLimit(value => value + 12)}>{t("workbench.loadMore")}</button>}
  </div>;
}

import { AgentEntryMark } from "@open-workspace/client-core/AgentEntryMark";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useMinute } from "@open-workspace/client-core/desk";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { useAssistantAvailable } from "@open-workspace/client-core/panels";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { Modal } from "@open-workspace/client-core/shell";
import { focusSecretaryComposer } from "@open-workspace/client-core/surface";
import {
  CalendarDays,
  Check,
  ChevronRight,
  ClipboardList,
  ExternalLink,
  FileText,
  FolderKanban,
  Link as LinkIcon,
  ListChecks,
  MessagesSquare,
  Radar,
  Search,
  SlidersHorizontal,
  Users,
  X,
} from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { PROJECT_CAPABILITIES } from "@open-workspace/core/projects";
import type { ProjectRecord, ProjectSuggestion } from "@open-workspace/core/projects";
import { Component, lazy, Suspense, useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { overlap } from "./booking-overlap";
import { projectApi } from "./project-api";
import { projectPaths, relations } from "./project-relations";
import type { Category, Connection, Path } from "./project-relations";
import { useDay } from "./use-day";
import "./project-graph.css";

const LargeProjectGraph = lazy(() => import("./LargeProjectGraph"));

// A failed worker, missing WebGL or a blocked chunk should leave every path accessible.
class GraphBoundary extends Component<{ children: ReactNode; fallback(): void }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch() {
    this.props.fallback();
  }
  render() {
    return this.state.failed ? null : this.props.children;
  }
}

const icons = {
  target: Radar,
  milestone: Check,
  booking: CalendarDays,
  file: FileText,
  person: Users,
  approval: ClipboardList,
  chat: MessagesSquare,
  event: CalendarDays,
  task: ListChecks,
  link: LinkIcon,
  flow: Radar,
};
const categories = Object.keys(icons) as Category[];
const day = 86_400_000;

function ask(projects: ProjectRecord[], starter: string, linkedSince?: number) {
  focusSecretaryComposer({ starter, projects: projects.map(({ id, title }) => ({ id, title, linkedSince })) });
}

export function ProjectQuestions({ goal }: { goal: ProjectRecord }) {
  const t = useT();
  const assistant = useAssistantAvailable();
  if (!assistant) return null;
  return (
    <div className="pg-questions">
      <button type="button" onClick={() => ask([goal], "")}>
        <AgentEntryMark size={18} />
        {t("projects.context.ask")}
      </button>
    </div>
  );
}

type GraphData = { edges: Connection[]; projects: ProjectRecord[]; paths: Path[]; incomplete: boolean };
type Group = ReturnType<typeof relations>[number];

function Evidence({
  group,
  projects,
  since,
  related,
  jump,
  close,
  back,
  heading,
}: {
  close?: () => void;
  back?: () => void;
  heading: string;
  related: { edge: Connection; path: Path }[];
  jump(key: string): void;
  group: Group;
  projects: ProjectRecord[];
  since: number;
}) {
  const t = useT();
  const locale = useLocale();
  const assistant = useAssistantAvailable();
  const { item } = group;
  const [limit, setLimit] = useState(30);
  const [shift, setShift] = useState(0);
  const crossing = item.category === "booking" && group.shared ? overlap(group.rows, shift) : undefined;
  const Icon = icons[item.category];
  const date = (value: number) => displayDate(value, locale, { dateStyle: "medium", timeStyle: "short" });
  const day = useDay();
  return (
    <aside className="pg-evidence" aria-label={t("projects.graph.record")} aria-live="polite">
      <div className="pg-kind">
        <Icon size={18} />
        {t(`projects.graph.${item.category}`)}
        {close && (
          <button type="button" onClick={close} aria-label={t("projects.panel.close")}>
            <X size={20} />
          </button>
        )}
      </div>
      {back && (
        <button type="button" className="pg-back" onClick={back}>
          {t("projects.graph.back")}
        </button>
      )}
      <h3 id={heading}>{item.personId ? <PersonChip id={item.personId} name={item.title} size={32} /> : item.title}</h3>
      {(group.different || group.shared) && (
        <p className="pg-fact">{t(group.different ? "projects.graph.diff" : "projects.graph.same")}</p>
      )}
      {item.category === "booking" && group.shared && (
        <div className="pg-simulation">
          <label>
            {t("projects.graph.simulate", { name: projects[0].title })}
            <SelectControl value={String(shift)} onChange={(event) => setShift(Number(event.target.value))}>
              <option value="0">{t("projects.graph.actual")}</option>
              <option value="-60">{t("projects.graph.earlier")}</option>
              <option value="60">{t("projects.graph.later")}</option>
            </SelectControl>
          </label>
          <p>
            {crossing
              ? t("projects.graph.overlap", { start: date(crossing.start), end: date(crossing.end) })
              : t("projects.graph.separate")}
          </p>
        </div>
      )}
      {!!related.length && (
        <>
          <h4>{t("projects.graph.cross", { count: related.length })}</h4>
          <div className="pg-connections">
            {related.slice(0, limit).map(({ edge, path }, i) => (
              <div key={i} data-kind={edge.kind}>
                <button type="button" onClick={() => jump(path.key)}>
                  <small>
                    {edge.from === item.key ? "→ " : "← "}
                    {t(`projects.graph.${edge.kind}`)}
                  </small>
                  {path.personId ? (
                    <PersonChip id={path.personId} name={path.title} size={20} embedded defer />
                  ) : (
                    <bdi>{path.title}</bdi>
                  )}
                </button>
                {edge.quote && edge.quote !== path.title && <q>{edge.quote}</q>}
                <a
                  href={edge.evidence}
                  target="_blank"
                  rel="noopener noreferrer"
                  title={t("projects.graph.linkEvidence", { name: path.title })}
                  aria-label={t("projects.graph.linkEvidence", { name: path.title })}
                >
                  <ExternalLink size={16} />
                </a>
              </div>
            ))}
            {limit < related.length && (
              <button type="button" onClick={() => setLimit((n) => n + 30)}>
                {t("projects.graph.next")}
              </button>
            )}
          </div>
        </>
      )}
      <h4>{t("projects.graph.record")}</h4>
      {group.rows.map((row, index) => (
        <div key={index} className="pg-proof">
          <strong>
            <FolderKanban size={16} />
            {row.project.title}
          </strong>
          {row.role && <span>{t(`workspace.project.role.${row.role}`)}</span>}
          {row.status && <span>{t(`projects.approval.state.${row.status}`)}</span>}
          {row.category === "file" && (
            <span>{row.version ? t("projects.graph.pin", { revision: row.version }) : t("projects.graph.latest")}</span>
          )}
          {row.note && <p>{row.category === "milestone" ? day(row.note) : row.note}</p>}
          {row.start !== undefined && (
            <span>
              {date(row.start)}
              {row.end !== undefined && " – " + date(row.end)}
            </span>
          )}
          <small>{t("projects.graph.date", { when: date(Date.parse(row.added)) })}</small>
          <a
            href={row.href}
            target="_blank"
            rel="noopener noreferrer"
            title={t("projects.panel.newTab", { name: row.title })}
          >
            {t("projects.graph.open")}
            <ExternalLink size={16} aria-hidden />
          </a>
        </div>
      ))}
      {assistant && (
        <button
          type="button"
          className="pg-ask"
          onClick={() =>
            ask(
              projects,
              [
                t("projects.graph.why", { title: item.title }),
                since ? t("projects.graph.since", { when: date(since) }) : "",
              ]
                .filter(Boolean)
                .join(" "),
              since,
            )
          }
        >
          <AgentEntryMark size={16} />
          {t("projects.graph.ask")}
        </button>
      )}
    </aside>
  );
}

function Candidates({ id, choose }: { id: string; choose(id: string): void }) {
  const t = useT();
  const [items, setItems] = useState<ProjectSuggestion[]>();
  const [error, setError] = useState(false);
  useEffect(() => {
    const controller = new AbortController();
    void callCapability<{ suggestions: ProjectSuggestion[] }>(
      PROJECT_CAPABILITIES.goalList,
      { relatedTo: id, limit: 200 },
      { signal: controller.signal },
    ).then(
      (result) => {
        if (!controller.signal.aborted) setItems(result.suggestions);
      },
      () => {
        if (!controller.signal.aborted) setError(true);
      },
    );
    return () => controller.abort();
  }, [id]);
  return (
    <div className="pg-candidates">
      {!items && !error && <LoadingBar label={t("projects.summary.loading")} />}
      {!items?.length && (error || items) && (
        <p>
          <output>{t(error ? "projects.graph.error" : "projects.graph.none")}</output>
        </p>
      )}
      {items?.length === 200 && (
        <p>
          <output>{t("projects.graph.limit")}</output>
        </p>
      )}
      {items?.map((row) => (
        <div key={row.id}>
          <FolderKanban size={18} />
          <strong>{row.title}</strong>
          {row.state === "archived" && <span className="pg-archived">{t("projects.archived")}</span>}
          {(row.ownerId || row.owner) && <PersonChip id={row.ownerId} name={row.owner} size={20} defer />}
          {!!row.reasons?.length && (
            <span>{row.reasons.map((reason) => t(`projects.graph.${reason}`)).join(" · ")}</span>
          )}
          <button type="button" onClick={() => choose(row.id)}>
            {t("projects.graph.add")}
          </button>
        </div>
      ))}
    </div>
  );
}

// A comparison has two distinct roots. Each edge is a real path from its own
// project. A common source has two edges, even when the revisions differ.
function layout(count: number, comparing: boolean) {
  if (comparing)
    return Array.from({ length: count }, (_, index) => ({
      x: 50,
      y: 50 + (index - (count - 1) / 2) * (count > 3 ? 24 : 30),
    }));
  return Array.from({ length: count }, (_, index) => {
    const angle = (Math.PI * 2 * index) / count + (count >= 3 && count !== 4 ? -Math.PI / 2 : 0);
    return { x: 50 + 34 * Math.cos(angle), y: 50 + 35 * Math.sin(angle) };
  });
}

export function ProjectGraph({ goal, refresh }: { goal: ProjectRecord; refresh(): void }) {
  const clock = useMinute();
  const t = useT();
  const container = useRef<HTMLElement>(null);
  const heading = useId();
  const [narrow, setNarrow] = useState(false);
  const [options, setOptions] = useState(false);
  const [viewing, setViewing] = useState(false);
  const [inspected, setInspected] = useState<string>();
  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => {
      const compact = entry.contentRect.width <= 920;
      setNarrow(compact);
      if (!compact) setViewing(false);
    });
    observer.observe(container.current!);
    return () => observer.disconnect();
  }, []);
  const [requested] = useState(() => new URLSearchParams(location.hash.split("?")[1]).get("focus") ?? undefined);
  const [mode, setMode] = useState<"overview" | "focus" | "every">(requested ? "focus" : "overview");
  const [kind, setKind] = useState("");
  const [other, setOther] = useState("");
  const [discover, setDiscover] = useState(false);
  const [data, setData] = useState<GraphData>();
  const [failed, setFailed] = useState(false);
  const [list, setList] = useState(() => window.matchMedia("(max-width: 780px)").matches);
  const [category, setCategory] = useState<Category | "">("");
  const [period, setPeriod] = useState(0);
  const [common, setCommon] = useState(false);
  const [page, setPage] = useState(0);
  const [query, setQuery] = useState("");
  const [unavailable, setUnavailable] = useState(false);
  const fallback = useCallback(() => {
    setUnavailable(true);
    setList(true);
    setPage(0);
  }, []);
  const [selected, setSelected] = useState<string | undefined>(requested);
  useEffect(
    () =>
      scheduleLoad(() => {
        const controller = new AbortController();
        const { signal } = controller;
        // A focus refresh should keep the current scroll position only while the same bindings remain visible.
        setData((current) => {
          const previous = current?.projects[0];
          if (!previous || previous.version !== goal.version || previous.bindings.length !== goal.bindings.length)
            return;
          return previous.bindings.every((item, i) => item.id === goal.bindings[i].id) ? current : undefined;
        });
        setFailed(false);
        const load = async () => {
          const projects = [goal];
          if (other) projects.push(await projectApi.getGoal(other, displayTimeZone()));
          const paths: Path[] = [];
          const edges: Connection[] = [];
          let incomplete = false;
          for (const project of projects) {
            if (signal.aborted) return;
            const result = await projectPaths(project, signal);
            paths.push(...result.paths);
            edges.push(...result.edges);
            incomplete ||= result.incomplete;
          }
          if (!signal.aborted) setData({ projects, paths, incomplete, edges });
        };
        void load().catch(() => {
          if (signal.aborted) return;
          setData(undefined);
          setFailed(true);
        });
        return () => controller.abort();
      }),
    [goal, other],
  );
  function firstPage() {
    setInspected(undefined);
    setPage(0);
  }
  function compare(id: string) {
    setOther(id);
    setMode("overview");
    setKind("");
    setDiscover(false);
    setData(undefined);
    setCommon(false);
    firstPage();
    setSelected(undefined);
  }
  const since = period ? clock - period * day : 0;
  const matches = useMemo(() => relations(data?.paths ?? [], "", since, common), [data, since, common]);
  const references = useMemo(() => new Map(matches.map((group) => [group.item.key, group.item])), [matches]);
  const connections = useMemo(
    () => (data?.edges ?? []).filter((edge) => references.has(edge.from) && references.has(edge.to)),
    [references, data],
  );
  const kinds = useMemo(() => [...new Set(connections.map((edge) => edge.kind))], [connections]);
  const currentKind = kinds.find((value) => value === kind) ?? "";
  const filtered = useMemo(
    () => (currentKind ? connections.filter((edge) => edge.kind === currentKind) : connections),
    [connections, currentKind],
  );
  const groups = useMemo(() => {
    const term = query.trim().toLocaleLowerCase();
    const endpoints = currentKind ? new Set(filtered.flatMap((edge) => [edge.from, edge.to])) : undefined;
    return matches.filter((group) => {
      if (category && group.item.category !== category) return false;
      if (endpoints && !endpoints.has(group.item.key)) return false;
      return !term || group.rows.some((row) => row.title.toLocaleLowerCase().includes(term));
    });
  }, [matches, category, currentKind, filtered, query]);
  const dense = groups.length > (other ? 4 : 6);
  const size = 40;
  const last = Math.max(0, Math.ceil(groups.length / size) - 1);
  const current = Math.min(page, last);
  const visible = list ? groups.slice(current * size, (current + 1) * size) : groups;
  const positions = list || dense ? [] : layout(visible.length, Boolean(other));
  const root = (index: number) => (other ? (index ? 85 : 15) : 50);
  const focus = visible.find((group) => group.item.key === selected) ?? visible[0];
  // A related object outside the search can be inspected without discarding the result set.
  const detail = (inspected ? matches.find((group) => group.item.key === inspected) : undefined) ?? focus;
  const active = detail?.item.key;
  const related = useMemo(
    () =>
      filtered.flatMap((edge) => {
        const key = edge.from === active ? edge.to : edge.to === active ? edge.from : undefined;
        const path = key && references.get(key);
        return path ? [{ edge, path }] : [];
      }),
    [active, filtered, references],
  );
  const indexes = useMemo(() => new Map(groups.map((group, i) => [group.item.key, i])), [groups]);
  const lines = useMemo(() => {
    const seen = new Set<string>();
    return filtered.flatMap((edge) => {
      const i = indexes.get(edge.from),
        j = indexes.get(edge.to);
      if (i === undefined || j === undefined || i === j) return [];
      const id = Math.min(i, j) + "/" + Math.max(i, j);
      if (seen.has(id)) return [];
      seen.add(id);
      return [{ i, j, inferred: edge.kind === "mentions", kind: edge.kind }];
    });
  }, [indexes, filtered]);
  // Keep type-to-type facts visible at a distance. Counts follow all current
  // filters and are computed from the same readable pairs as the diagram.
  const bundles = useMemo(() => {
    const totals = new Map<string, { from: Category; to: Category; kind: Connection["kind"]; count: number }>();
    if (lines.length > 48 && mode === "overview" && !other) {
      for (const { i, j, kind, inferred } of lines) {
        if (inferred) continue;
        const from = groups[i].item.category,
          to = groups[j].item.category;
        const key = [from, kind, to].join("/");
        const total = totals.get(key) ?? { from, to, kind, count: 0 };
        total.count++;
        totals.set(key, total);
      }
    }
    return [...totals.values()].sort((a, b) => b.count - a.count);
  }, [lines, mode, groups, other]);
  function choose(key: string) {
    if (narrow) setViewing(true);
    const index = indexes.get(key);
    if (index === undefined) {
      setInspected(key);
      return;
    }
    setInspected(undefined);
    setSelected(key);
    setMode("focus");
    setPage(Math.floor(index / size));
  }
  function closeDetail() {
    setViewing(false);
    setInspected(undefined);
  }
  const evidence = detail && data && (
    <Evidence
      key={detail.item.key}
      related={related}
      jump={choose}
      since={since}
      group={detail}
      projects={data.projects}
      close={narrow ? closeDetail : undefined}
      heading={heading}
      back={detail !== focus ? () => setInspected(undefined) : undefined}
    />
  );
  const filterCount = [category, period, currentKind].filter(Boolean).length;
  return (
    <section ref={container} className="pg" aria-label={t("projects.nav.graph")}>
      <div className="pg-bar">
        <fieldset className="ow-group pg-toggle" aria-label={t("projects.graph.view")}>
          {[false, true].map((value) => (
            <button
              type="button"
              key={String(value)}
              aria-pressed={list === value}
              onClick={() => {
                setList(value);
                setUnavailable(false);
                setPage(Math.max(0, Math.floor(groups.indexOf(focus) / size)));
              }}
            >
              {t(value ? "projects.graph.list" : "projects.graph.map")}
            </button>
          ))}
        </fieldset>
        {((data?.paths.length ?? 0) > 6 || query || dense) && (
          <label className="pg-search">
            <Search size={16} />
            <input
              type="search"
              value={query}
              placeholder={t("projects.graph.search")}
              aria-label={t("projects.graph.search")}
              onChange={(event) => {
                setQuery(event.target.value);
                firstPage();
              }}
            />
          </label>
        )}
        {!other ? (
          <button type="button" className="pg-discover" aria-expanded={discover} onClick={() => setDiscover(!discover)}>
            <FolderKanban size={18} />
            {t("projects.graph.discover")}
          </button>
        ) : (
          <>
            {data?.projects.map((project) => (
              <span key={project.id} className="pg-tag">
                {project.title}
                {project.state === "archived" && <span className="pg-archived">{t("projects.archived")}</span>}
              </span>
            ))}
            <button type="button" onClick={() => compare("")}>
              <X size={16} />
              {t("projects.graph.remove")}
            </button>
          </>
        )}
      </div>
      {discover && <Candidates key={goal.updatedAt} id={goal.id} choose={compare} />}
      <div className="pg-filters" data-expanded={options}>
        <button type="button" className="pg-options" aria-expanded={options} onClick={() => setOptions(!options)}>
          <SlidersHorizontal size={16} aria-hidden />
          {t("projects.graph.filters")}
          {filterCount > 0 && <b>{filterCount}</b>}
        </button>
        {other && (
          <button
            className="pg-common"
            type="button"
            aria-pressed={common}
            onClick={() => {
              setCommon(!common);
              firstPage();
            }}
          >
            {common && <Check size={16} />}
            {t("projects.graph.common")}
          </button>
        )}
        <div className="pg-selects">
          <SelectControl
            className="ow-ui-select"
            aria-label={t("projects.graph.all")}
            value={category}
            onChange={(event) => {
              setCategory(event.target.value as Category | "");
              firstPage();
            }}
          >
            <option value="">{t("projects.graph.all")}</option>
            {categories.map((c) => (
              <option key={c} value={c}>
                {t(`projects.graph.${c}`)}
              </option>
            ))}
          </SelectControl>
          <SelectControl
            className="ow-ui-select"
            aria-label={t("projects.graph.allTime")}
            value={String(period)}
            onChange={(event) => {
              setPeriod(Number(event.target.value));
              firstPage();
            }}
          >
            <option value="0">{t("projects.graph.allTime")}</option>
            <option value="7">{t("projects.graph.week")}</option>
            <option value="30">{t("projects.graph.month")}</option>
          </SelectControl>
          {!!connections.length && (
            <>
              {!list && (
                <fieldset className="ow-group pg-toggle" aria-label={t("projects.graph.mode")}>
                  {(["overview", "focus", "every"] as const).map((value) => (
                    <button type="button" key={value} aria-pressed={mode === value} onClick={() => setMode(value)}>
                      {t(`projects.graph.${value}`)}
                    </button>
                  ))}
                </fieldset>
              )}
              <SelectControl
                className="ow-ui-select"
                aria-label={t("projects.graph.types")}
                value={currentKind}
                onChange={(event) => {
                  setKind(event.target.value);
                  setMode("every");
                  firstPage();
                }}
              >
                <option value="">{t("projects.graph.types")}</option>
                {kinds.map((value) => (
                  <option key={value} value={value}>
                    {t(`projects.graph.${value}`)}
                  </option>
                ))}
              </SelectControl>
            </>
          )}
        </div>
        {data && (
          <span aria-live="polite">
            {t("projects.graph.count", { count: groups.length })}
            {!!lines.length && " · " + t("projects.graph.edgeCount", { count: lines.length })}
          </span>
        )}
      </div>
      {!list && !!bundles.length && (
        <div className="pg-bundles">
          {bundles.map(({ from, to, count, kind }) => (
            <button
              type="button"
              key={[from, kind, to].join("/")}
              onClick={() => {
                setKind(kind);
                setMode("every");
              }}
            >
              {t(`projects.graph.${from}`)} <span>{t(`projects.graph.${kind}`)}</span> {t(`projects.graph.${to}`)}
              <b>{t("projects.graph.edgeCount", { count })}</b>
            </button>
          ))}
        </div>
      )}
      {!list && lines.some((edge) => edge.inferred) && (
        <small className="pg-inferred">{t("projects.graph.hint")}</small>
      )}
      {unavailable && (
        <p>
          <output>{t("projects.graph.fallback")}</output>
        </p>
      )}
      {(failed || data?.incomplete) && (
        <p>
          <output>
            {t("projects.graph.error")}{" "}
            <button type="button" onClick={refresh}>
              {t("projects.graph.retry")}
            </button>
          </output>
        </p>
      )}
      {!data && !failed && <LoadingBar label={t("projects.summary.loading")} />}
      {data && !groups.length && (
        <p>
          <output>
            {t("projects.graph.empty")}
            {(filterCount > 0 || query || common) && (
              <button
                type="button"
                onClick={() => {
                  setCategory("");
                  setQuery("");
                  setKind("");
                  setPeriod(0);
                  setCommon(false);
                  firstPage();
                }}
              >
                {t("projects.graph.clear")}
              </button>
            )}
          </output>
        </p>
      )}
      {data && focus && (
        <div className="pg-layout">
          <div className="pg-field">
            {!list && dense ? (
              <GraphBoundary fallback={fallback}>
                <Suspense fallback={<LoadingBar label={t("projects.graph.arrange")} />}>
                  <LargeProjectGraph
                    groups={groups}
                    projects={data.projects}
                    selected={focus}
                    choose={choose}
                    bundles={bundles}
                    lines={lines}
                    mode={mode}
                    fallback={fallback}
                    filter={(value) => {
                      setCategory(value);
                      firstPage();
                    }}
                  />
                </Suspense>
              </GraphBoundary>
            ) : (
              <div className={list ? "pg-list" : "pg-map"} key={list ? current : "map"}>
                {!list && (
                  <>
                    <svg className="pg-lines" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden>
                      {visible.map((group, i) =>
                        data.projects.map((project, j) => {
                          if (!group.rows.some((row) => row.project.id === project.id)) return null;
                          const { x, y } = positions[i];
                          const mid = (root(j) + x) / 2;
                          return (
                            <path
                              key={project.id + group.item.key}
                              data-active={focus === group}
                              d={`M ${root(j)} 50 C ${mid} 50, ${mid} ${y}, ${x} ${y}`}
                            />
                          );
                        }),
                      )}
                      {lines.map(({ i, j, inferred }) => {
                        const selected = visible[i] === focus || visible[j] === focus;
                        if (!selected && mode === "focus") return null;
                        return (
                          <path
                            key={i + "/" + j}
                            data-cross={inferred ? "inferred" : "direct"}
                            data-active={selected}
                            d={`M ${positions[i].x} ${positions[i].y} Q 50 28 ${positions[j].x} ${positions[j].y}`}
                          />
                        );
                      })}
                    </svg>
                    {data.projects.map((project, index) => (
                      <div className="pg-center" key={project.id} style={{ left: root(index) + "%" }}>
                        <FolderKanban size={24} />
                        <strong>{project.title}</strong>
                        {other && <small>{t(index ? "projects.graph.compare" : "projects.graph.current")}</small>}
                      </div>
                    ))}
                  </>
                )}
                {visible.map((group, index) => {
                  const { item } = group;
                  const Icon = icons[item.category];
                  return (
                    <button
                      key={item.key}
                      type="button"
                      data-kind={item.category}
                      className="pg-node"
                      style={list ? undefined : { left: positions[index].x + "%", top: positions[index].y + "%" }}
                      data-muted={
                        !list &&
                        !!lines.length &&
                        mode === "focus" &&
                        focus !== group &&
                        !related.some((row) => row.path.key === item.key)
                      }
                      aria-pressed={focus === group && (!narrow || selected === item.key)}
                      aria-haspopup={narrow ? "dialog" : undefined}
                      onClick={() => choose(item.key)}
                    >
                      {!item.personId && (
                        <i>
                          <Icon size={20} />
                        </i>
                      )}
                      <span>
                        <small>
                          {t(`projects.graph.${item.category}`)}
                          {other && " · " + (group.shared ? t("projects.graph.both") : item.project.title)}
                        </small>
                        {item.personId ? (
                          <PersonChip id={item.personId} name={item.title} embedded defer />
                        ) : (
                          <strong title={item.title}>{item.title}</strong>
                        )}
                      </span>
                      {list && <ChevronRight size={16} />}
                    </button>
                  );
                })}
              </div>
            )}
            {list && last > 0 && (
              <div className="pg-pages">
                <button type="button" disabled={!current} onClick={() => setPage(current - 1)}>
                  {t("projects.graph.previous")}
                </button>
                {current + 1} / {last + 1}
                <button type="button" disabled={current === last} onClick={() => setPage(current + 1)}>
                  {t("projects.graph.next")}
                </button>
              </div>
            )}
          </div>
          {narrow
            ? viewing && (
                <Modal className="pg-dialog" labelledBy={heading} onClose={closeDetail}>
                  {evidence}
                </Modal>
              )
            : evidence}
        </div>
      )}
    </section>
  );
}

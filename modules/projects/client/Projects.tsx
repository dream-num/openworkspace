import { useFeatureSuite, useSession } from "@open-workspace/client-core/account";
import { AgentEntryMark } from "@open-workspace/client-core/AgentEntryMark";
import type { AppPageProps } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { PageSurface } from "@open-workspace/client-core/frames/PageSurface";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDateTime } from "@open-workspace/client-core/model";
import { useAssistantAvailable } from "@open-workspace/client-core/panels";
import { useProjectIdentity } from "@open-workspace/client-core/project-identity";
import { errorText } from "@open-workspace/client-core/shell";
import { focusSecretaryComposer } from "@open-workspace/client-core/surface";
import { UserText } from "@open-workspace/client-core/text";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { FolderKanban, Plus, Search } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { FEATURE_SUITES } from "@open-workspace/core/feature-suites";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { useEffect, useRef, useState } from "react";
import { Portfolio } from "./Portfolio";
import { projectApi } from "./project-api";
import type { ProjectListScope } from "./project-api";
import { ProjectDashboard } from "./ProjectDashboard";
import { ProjectForm } from "./ProjectForm";
import { FocusPage } from "./WorkReview";
import "./records.css";
import "./projects.css";

// Keep old citations usable without a second document browser.
interface LegacySource {
  title: string;
  versionNumber: number;
  rulesText: string;
  summary: string;
  driveFileId?: string;
  effectiveFrom?: string;
}

/** A policy starts on the same calendar day everywhere. */
function plainDate(day: string, locale: string) {
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" }).format(new Date(day));
}

function SourceLink({ id }: { id: string | null }) {
  const t = useT();
  const locale = useLocale();
  const [source, setSource] = useState<LegacySource>();
  useEffect(() => {
    if (!id) {
      location.replace("#/shared-drives");
      return;
    }
    let live = true;
    callCapability<LegacySource>("projects.policy.get", { policyId: id })
      .then((record) => {
        if (!live) return;
        if (record.driveFileId) location.replace("#/file/" + encodeURIComponent(record.driveFileId));
        else setSource(record);
      })
      .catch(() => {
        if (live) location.replace("#/shared-drives");
      });
    return () => {
      live = false;
    };
  }, [id]);
  if (!source) return <LoadingBar />;
  return (
    <Dialog
      open
      title={<UserText>{source.title}</UserText>}
      closeLabel={t("workspace.close")}
      onOpenChange={(open) => {
        if (!open) location.replace("#/shared-drives");
      }}
    >
      <span>{t("projects.policies.versionBadge", { version: source.versionNumber })}</span>
      {source.effectiveFrom && (
        <> · {t("projects.policies.effectiveFromLabel", { date: plainDate(source.effectiveFrom, locale) })}</>
      )}
      <p>
        <UserText>{source.summary}</UserText>
      </p>
      <div className="prj-source-text">
        <UserText>{source.rulesText}</UserText>
      </div>
    </Dialog>
  );
}

const home = "#/projects";
const href = (id: string) => home + "/p/" + encodeURIComponent(id);

export default function Projects(props: AppPageProps) {
  const { app, route, files } = props;
  const locale = useLocale();
  const identity = useProjectIdentity();
  const session = useSession();
  const [, view, id] = route.split("?")[0].split("/").filter(Boolean);
  const policies = useFeatureSuite(FEATURE_SUITES.policies);
  const params = new URLSearchParams(route.split("?")[1]);
  const currentUserId = identity.snapshot?.userId ?? session?.principal?.user.id;
  const workspaceId = identity.snapshot?.workspaceId ?? session?.principal?.workspace?.id;
  return (
    <PageSurface mode="workspace" app={app} className="ph prj-page" chrome={{ bodyClassName: "prj-layout" }}>
      <main className="prj-main">
        {view === "policies" && policies ? (
          <SourceLink key={workspaceId + route} id={params.get("policy")} />
        ) : view === "focus" || (view === "team" && id) ? (
          <FocusPage key={route} hub={view === "team" ? decodeURIComponent(id) : undefined} />
        ) : view === "portfolio" ? (
          <Portfolio key={currentUserId} />
        ) : view === "p" && id ? (
          <ProjectDashboard
            key={id}
            view={params.get("section")}
            projectId={decodeURIComponent(id)}
            files={files}
            locale={locale}
            currentUserId={currentUserId}
            onBack={() => {
              location.hash = home;
            }}
          />
        ) : (
          <ProjectList
            create={params.get("create") === "project"}
            workspaceId={workspaceId}
            currentUserId={currentUserId}
          />
        )}
      </main>
    </PageSurface>
  );
}

function ProjectList({
  workspaceId,
  currentUserId,
  create,
}: {
  workspaceId?: string;
  currentUserId?: string;
  create: boolean;
}) {
  const t = useT();
  const locale = useLocale();
  const identity = useProjectIdentity();
  const assistant = useAssistantAvailable();
  const [creating, setCreating] = useState(false);
  useEffect(() => {
    if (!create || !workspaceId || !identity.canInitiateGoal) return;
    // oxlint-disable-next-line react/set-state-in-effect -- Consume the creation URL and open its dialog once the workspace allows new projects.
    setCreating(true);
    window.history.replaceState(null, "", home);
  }, [create, workspaceId, identity.canInitiateGoal]);
  const [state, setState] = useState<"active" | "archived">("active");
  const [data, setData] = useState<Pick<ProjectRecord, "id" | "title" | "summary" | "updatedAt">[]>();
  const [error, setError] = useState("");
  const [attempt, setAttempt] = useState(0);
  const [scope, setScope] = useState<ProjectListScope>("all");
  const [search, setSearch] = useState("");
  const query = search.trim();
  type Cursor = { id: string; updatedAt: number };
  const [next, setNext] = useState<Cursor>();
  const [loading, setLoading] = useState(false);
  const generation = useRef(0);
  async function load(page: number, cursor?: Cursor) {
    setLoading(true);
    setError("");
    try {
      const result = await projectApi.listCards({ scope, state, query, limit: 100, suggestionCursor: cursor });
      if (page !== generation.current) return;
      setData((previous) =>
        cursor
          ? [...new Map([...(previous ?? []), ...result.cards].map((card) => [card.id, card])).values()]
          : result.cards,
      );
      setNext(result.nextCursor);
    } catch (reason) {
      if (page === generation.current) setError(errorText(reason));
    } finally {
      if (page === generation.current) setLoading(false);
    }
  }
  useEffect(
    () =>
      scheduleLoad(() => {
        const page = ++generation.current;
        setData(undefined);
        setNext(undefined);
        setError("");
        const timer = window.setTimeout(() => void load(page), query ? 180 : 0);
        return () => {
          generation.current++;
          window.clearTimeout(timer);
        };
      }),
    [state, scope, query, attempt, workspaceId, currentUserId],
  );
  const projects = data;
  return (
    <>
      <header className="prj-heading">
        <h1>{t("projects.mine")}</h1>
        <div className="prj-actions">
          <a href="#/projects/focus">{t("projects.pulse.focus")}</a>
          <a href="#/projects/portfolio">{t("projects.updates.portfolio")}</a>
          {identity.canInitiateGoal && assistant && (
            <button
              type="button"
              className="text-button"
              onClick={() => focusSecretaryComposer({ starter: t("projects.secretary.prompt") })}
            >
              <AgentEntryMark size={16} />
              {t("projects.secretary.start")}
            </button>
          )}
          {identity.canInitiateGoal && workspaceId && (
            <button type="button" className="primary" onClick={() => setCreating(true)}>
              <Plus size={18} aria-hidden />
              {t("projects.create")}
            </button>
          )}
        </div>
      </header>
      <div className="prj-bar">
        <div className="prj-actions">
          <SelectControl
            value={scope}
            aria-label={t("projects.filter.scope")}
            onChange={(e) => setScope(e.target.value as ProjectListScope)}
          >
            {(["all", "mine", "shared", "team"] as const).map((key) => (
              <option key={key} value={key}>
                {t(`projects.filter.${key}`)}
              </option>
            ))}
          </SelectControl>
          {(["active", "archived"] as const).map((filter) => (
            <button
              type="button"
              className="text-button"
              key={filter}
              aria-pressed={state === filter}
              onClick={() => setState(filter)}
            >
              {t(filter === "active" ? "projects.active" : "projects.archived")}
            </button>
          ))}
        </div>
        <label className="prj-search">
          <Search size={18} aria-hidden />
          <input
            type="search"
            maxLength={240}
            placeholder={t("projects.search")}
            aria-label={t("projects.search")}
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </label>
      </div>
      {!projects ? (
        error ? (
          <div className="error" role="alert">
            {error}
            <button className="text-button" onClick={() => setAttempt((n) => n + 1)}>
              {t("workspace.tryAgain")}
            </button>
          </div>
        ) : (
          <LoadingBar placement="list" label={t("projects.loading")} />
        )
      ) : projects.length ? (
        <ul className="prj-list">
          {projects.map((project) => (
            <li key={project.id}>
              <a href={href(project.id)} className="prj-row">
                <FolderKanban size={24} aria-hidden />
                <div className="prj-info">
                  <strong>
                    <UserText>{project.title}</UserText>
                  </strong>
                  {project.summary && (
                    <span>
                      <UserText>{project.summary}</UserText>
                    </span>
                  )}
                </div>
                <span className="prj-muted">
                  {t("projects.updated", { date: displayDateTime(Date.parse(project.updatedAt), locale) })}
                </span>
              </a>
            </li>
          ))}
        </ul>
      ) : (
        <div className="prj-empty">
          <FolderKanban size={48} aria-hidden />
          <p>{t(query ? "projects.noMatches" : state === "active" ? "projects.empty" : "projects.noArchive")}</p>
        </div>
      )}
      {next && (
        <div className="prj-actions">
          {error && <span role="alert">{error}</span>}
          <button
            type="button"
            className="text-button"
            disabled={loading}
            onClick={() => void load(generation.current, next)}
          >
            {t("projects.work.more")}
          </button>
        </div>
      )}
      {creating && workspaceId && (
        <ProjectForm
          workspaceId={workspaceId}
          currentUserId={currentUserId}
          close={() => setCreating(false)}
          saved={(project) => {
            location.hash = href(project.id);
          }}
        />
      )}
    </>
  );
}

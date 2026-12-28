import { useSession } from "@open-workspace/client-core/account";
import type { AppPageProps } from "@open-workspace/client-core/apps";
import { PageSurface, SurfaceSidebar } from "@open-workspace/client-core/frames/PageSurface";
import { useT } from "@open-workspace/client-core/i18n";
import { UnifiedSearch } from "@open-workspace/client-core/knowledge";
import { Modal } from "@open-workspace/client-core/shell";
import {
  ArrowLeft,
  ChevronRight,
  Clock3,
  FactCheck,
  ListChecks,
  Menu,
  MessageSquarePlus,
  Minimize,
  Search,
  Settings,
  X,
} from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { lazy, Suspense, useEffect, useState } from "react";
import { useAgent } from "./agent-store";
import { WorkSummary } from "./BackgroundWork";
import { BriefingPanel } from "./BriefingPanel";
import { Conversation } from "./Conversation";
import { DeckCreator } from "./DeckCreator";
import { GemsPanel } from "./GemsPanel";
import { History } from "./History";
import { ImageStudio } from "./ImageStudio";
import { dockToSide } from "./page-navigation";
import { ResearchPanel } from "./ResearchPanel";
import { startOver } from "./store";
import { useWorkStatus } from "./work-store";
import "./copilot.css";

const Notebooks = lazy(() => import("./Notebooks"));
const TaskOverview = lazy(() => import("./AgentPage").then((module) => ({ default: module.TaskOverview })));
const NeedsApproval = lazy(() => import("./AgentPage").then((module) => ({ default: module.NeedsApproval })));
const ScheduledReports = lazy(() =>
  import("./WorkPreferences").then((module) => ({ default: module.ScheduledReports })),
);
const ScheduledActions = lazy(() =>
  import("./ScheduledActions").then((module) => ({ default: module.ScheduledActions })),
);

// Keep bookmarked tools reachable without putting a mode switcher above the conversation.
const tools = ["gems", "research", "briefing", "images", "decks"] as const;

export default function Page({ app, route, files }: AppPageProps) {
  const t = useT();
  const session = useSession();
  const { agent } = useAgent();
  const title = agent ? t("copilot.askNamed", { name: agent.name }) : t("copilot.pageTitle");
  const [, , section, sub] = route.split("?")[0].split("/");
  const [menuOpen, setMenuOpen] = useState(false);
  const work = useWorkStatus({ ensureAgent: true });
  const taskStatus = work.status;
  const member = session?.principal?.workspace && session.principal.workspace.role !== "guest";
  const taskPages = [
    { id: "tasks", label: t("copilot.nav.tasks"), Icon: ListChecks, count: taskStatus?.current.length },
    { id: "approvals", label: t("copilot.nav.approvals"), Icon: FactCheck, count: taskStatus?.waiting },
    { id: "scheduled", label: t("copilot.scheduled.title"), Icon: Clock3, count: undefined },
  ];
  const taskPage = taskPages.find((item) => item.id === section);
  const mode = tools.find((id) => id === section && (id !== "briefing" || session?.modelsConfigured));
  const showBack = taskPage || section === "search" || section === "notebooks" || Boolean(mode);
  const heading = taskPage
    ? taskPage.label
    : section === "search"
      ? t("copilot.search.title")
      : section === "notebooks"
        ? t("copilot.notebooks.heading")
        : mode
          ? t(`copilot.bp29.mode.${mode}`)
          : title;
  // Preserve bookmarks from the old conversation settings dialog.
  useEffect(() => {
    const target =
      section === "agent"
        ? "profile"
        : section === "profile"
          ? "instructions"
          : section === "connectors"
            ? "apps"
            : section === "skills"
              ? sub === "new"
                ? "skills/new"
                : "skills"
              : undefined;
    if (target) location.replace("#/agent/" + target);
  }, [section, sub]);

  function navigate(path = "") {
    setMenuOpen(false);
    location.hash = path ? `#/copilot/${path}` : "#/copilot";
  }

  const navigation = (
    <SurfaceSidebar
      as={menuOpen ? "div" : "aside"}
      className="cp-sources"
      action={
        <button
          type="button"
          className="cp-new"
          onClick={() => {
            navigate();
            startOver();
          }}
        >
          <MessageSquarePlus size={20} aria-hidden />
          {t("copilot.newConversation")}
        </button>
      }
    >
      <nav className="cp-tabs" aria-label={t("copilot.nav.title")}>
        <button
          type="button"
          aria-current={section === "search" ? "page" : undefined}
          onClick={() => navigate("search")}
        >
          <Search size={18} aria-hidden />
          {t("copilot.search.title")}
        </button>
        {member &&
          taskPages.map(({ id, label, Icon, count }) => (
            <button
              key={id}
              type="button"
              aria-current={section === id ? "page" : undefined}
              onClick={() => navigate(id)}
            >
              <Icon size={18} aria-hidden />
              {label}
              {count !== undefined && count > 0 && (
                <span className="ag-count">
                  {t(id === "approvals" ? "copilot.nav.waiting" : "copilot.nav.running", { count })}
                </span>
              )}
            </button>
          ))}
      </nav>
      <h2 className="cp-recent">{t("copilot.nav.history")}</h2>
      <div className="cp-sources-body">
        <History onOpen={() => navigate()} />
      </div>
      <a className="cp-preferences" href={member ? "#/agent/profile" : "#/settings/personal"}>
        <Settings size={18} aria-hidden />
        {t("workspace.settings")}
        <ChevronRight size={16} aria-hidden />
      </a>
    </SurfaceSidebar>
  );

  return (
    <PageSurface
      mode="workspace"
      app={app}
      title={heading}
      className="cp-page"
      sidebar={menuOpen ? undefined : navigation}
      chrome={{ bodyClassName: "cp-page-body" }}
      overlays={
        menuOpen && (
          <Modal className="cp-nav-dialog" labelledBy="cp-nav-title" onClose={() => setMenuOpen(false)}>
            <header className="cp-settings-header">
              <h2 id="cp-nav-title">{t("copilot.nav.title")}</h2>
              <button
                type="button"
                className="cp-icon"
                aria-label={t("copilot.close")}
                onClick={() => setMenuOpen(false)}
              >
                <X size={20} />
              </button>
            </header>
            {navigation}
          </Modal>
        )
      }
    >
      <main className="cp-main" aria-label={heading}>
        <div className="cp-page-head">
          <button
            type="button"
            className="cp-icon cp-nav-toggle"
            aria-label={t("copilot.nav.title")}
            onClick={() => setMenuOpen(true)}
          >
            <Menu size={20} />
          </button>
          {showBack && (
            <button
              type="button"
              className="cp-back-chat"
              aria-label={t("copilot.nav.backToChat")}
              onClick={() => navigate()}
            >
              <ArrowLeft size={18} aria-hidden />
              <span>{t("copilot.nav.backToChat")}</span>
            </button>
          )}
          <button
            type="button"
            className="cp-dock-button"
            aria-label={t("copilot.nav.dock")}
            title={t("copilot.nav.dock")}
            onClick={dockToSide}
          >
            <Minimize size={20} aria-hidden />
            <span>{t("copilot.nav.dock")}</span>
          </button>
        </div>
        {taskPage ? (
          <div key={section} className="ag-main">
            {!member ? (
              <p>
                <output>{t("copilot.work.proactiveOff")}</output>
              </p>
            ) : (
              <Suspense fallback={<LoadingBar label={t("copilot.loading")} />}>
                {section === "tasks" && <TaskOverview work={work} files={files} />}
                {section === "approvals" && <NeedsApproval work={work} />}
                {section === "scheduled" && (
                  <>
                    <ScheduledActions />
                    <ScheduledReports />
                  </>
                )}
              </Suspense>
            )}
          </div>
        ) : section === "search" ? (
          <UnifiedSearch files={files} />
        ) : section === "notebooks" ? (
          <Suspense fallback={<LoadingBar />}>
            <Notebooks initialId={sub ? decodeURIComponent(sub) : undefined} />
          </Suspense>
        ) : (
          <>
            {!mode && (
              <>
                <WorkSummary {...work} href="#/copilot/tasks" />
                <Conversation wide />
              </>
            )}
            {mode === "gems" && <GemsPanel />}
            {mode === "research" && <ResearchPanel />}
            {mode === "briefing" && <BriefingPanel />}
            {mode === "images" && <ImageStudio />}
            {mode === "decks" && <DeckCreator />}
          </>
        )}
      </main>
    </PageSurface>
  );
}

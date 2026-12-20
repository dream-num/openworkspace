import { useEffect, useRef, useState } from "react";
import type { SidePanelProps } from "@open-workspace/client-core/apps";
import { watchSecretaryRequests } from "@open-workspace/client-core/surface";
import { useT } from "@open-workspace/client-core/i18n";
import { composing } from "@open-workspace/client-core/text";
import {
  ArrowLeft,
  EllipsisVertical,
  History as HistoryIcon,
  Maximize,
  Minimize,
  Plus,
  SlidersHorizontal,
  X,
} from "@open-workspace/client-core/ui/icons";
import { AgentMark } from "./AgentIntro";
import { useAgent } from "./agent-store";
import { BackgroundWork } from "./BackgroundWork";
import { Conversation } from "./Conversation";
import { History } from "./History";
import { PersonalSettingsModal, type PersonalSettingsTab } from "./PersonalSettingsModal";
import { openFullPage } from "./page-navigation";
import { startOver } from "./store";
import "./copilot.css";

type PanelView = "conversation" | "history";

export default function Panel({ close, expanded, toggleExpand }: SidePanelProps) {
  const t = useT();
  const { agent } = useAgent();
  const [view, setView] = useState<PanelView>("conversation");
  const [toolsOpen, setToolsOpen] = useState(false);
  const [toolsMenu, setToolsMenu] = useState<HTMLDivElement | null>(null);
  const [settingsTab, setSettingsTab] = useState<PersonalSettingsTab>();
  const toolsRef = useRef<HTMLDivElement>(null);
  useEffect(() => watchSecretaryRequests(() => { setToolsOpen(false); setView("conversation"); }), []);

  useEffect(() => {
    if (!toolsOpen) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!toolsRef.current?.contains(event.target as Node)) setToolsOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || composing(event)) return;
      event.preventDefault();
      event.stopPropagation();
      setToolsOpen(false);
      toolsRef.current?.querySelector("button")?.focus();
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [toolsOpen]);

  const openFullCopilot = () => {
    setToolsOpen(false);
    openFullPage();
    close();
  };

  return <div className="cp-panel" data-expanded={expanded ? "true" : undefined}>
    <header className="cp-header">
      {view === "conversation"
        ? <span className="cp-mark"><AgentMark/></span>
        : <button type="button" className="cp-icon" aria-label={t("copilot.back")} title={t("copilot.back")} onClick={() => setView("conversation")}><ArrowLeft size={20} aria-hidden/></button>}
      <h2 className="cp-title">{view === "history" ? t("copilot.conversations") : agent?.name ?? t("copilot.panelTitle")}</h2>
      {view === "conversation" && <div className="cp-header-actions">
        <button type="button" className="cp-icon" aria-label={t("copilot.newConversation")} title={t("copilot.newConversation")} onClick={startOver}><Plus size={20} aria-hidden/></button>
        <button type="button" className="cp-icon" aria-label={t("copilot.conversations")} title={t("copilot.conversations")} onClick={() => setView("history")}><HistoryIcon size={20} aria-hidden/></button>
        <div className="cp-menu-wrap" ref={toolsRef}>
          <button
            type="button"
            className="cp-icon"
            aria-label={t("copilot.tools.menu")}
            title={t("copilot.tools.menu")}
            aria-haspopup="menu"
            aria-expanded={toolsOpen}
            onClick={() => setToolsOpen((open) => !open)}
          >
            <EllipsisVertical size={20} aria-hidden/>
          </button>
          {toolsOpen && <div ref={setToolsMenu} className="cp-popover-menu" role="menu" aria-label={t("copilot.tools.menu")}>
            <button type="button" role="menuitem" className="cp-menu-item" aria-haspopup="dialog"
              onClick={() => { setToolsOpen(false); setSettingsTab("agent"); }}>
              <SlidersHorizontal size={16} aria-hidden/>
              <span>{t("copilot.settings.title")}</span>
            </button>
          </div>}
        </div>
      </div>}
      {expanded && toggleExpand ? (
        <button type="button" className="cp-icon" aria-label={t("copilot.dockToSide")} title={t("copilot.dockToSide")} onClick={toggleExpand}>
          <Minimize size={20} aria-hidden/>
        </button>
      ) : view === "conversation" && (
        <button type="button" className="cp-icon" aria-label={t("copilot.tools.openFull")} title={t("copilot.tools.openFull")} onClick={openFullCopilot}>
          <Maximize size={20} aria-hidden/>
        </button>
      )}
      <button type="button" className="cp-icon" aria-label={t("copilot.close")} title={t("copilot.close")} onClick={close}><X size={20} aria-hidden/></button>
    </header>
    {view === "conversation" && <>
      <BackgroundWork/>
      <Conversation wide={expanded} tools={toolsMenu ? { menu: toolsMenu, close: () => setToolsOpen(false) } : undefined}/>
    </>}
    {view === "history" && <div className="cp-pane"><History onOpen={() => setView("conversation")}/></div>}
    <PersonalSettingsModal open={settingsTab} onClose={() => setSettingsTab(undefined)}/>
  </div>;
}

import { AgentEntryMark } from "@open-workspace/client-core/AgentEntryMark";
import { modelFeature } from "@open-workspace/client-core/apps";
import type { AppManifest } from "@open-workspace/client-core/apps";
import { capabilityAvailability } from "@open-workspace/client-core/capabilities";
import { registerMessages } from "@open-workspace/client-core/i18n";
import {
  Assistant,
  BookOpen,
  Clock3,
  Link,
  Mic,
  SlidersHorizontal,
  Sparkles,
} from "@open-workspace/client-core/ui/icons";
import { lazy } from "react";
import { PanelIdentity, PersonalAgentMark, PersonalIdentity, PersonalRequestIdentity } from "./agent-mark";
import { AgentFaceView } from "./face";
import OrganizationRequestIdentity from "./OrganizationRequestIdentity";

registerMessages(
  "copilot",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

const model = modelFeature("copilot.run.start");
/**
 * Where the organization has no model, a person's assistant is still there when a program on their own computer answers
 * for it (decision 0152).
 */
const ownProgram = async (refresh: boolean) => {
  if ((await capabilityAvailability("copilot.device.start"))?.state !== "ready") return false;
  const { ownProgramAnswers } = await import("./device-store");
  return ownProgramAnswers(refresh).catch(() => false);
};

/**
 * Copilot: the workspace's own assistant (C1). Its button sits in every app's header and opens its panel beside the
 * page. The full page opens from that panel or an existing link, without an app tile.
 */
export const copilot: AppManifest = {
  id: "copilot",
  notificationReview: { resourceType: "copilot.notice", Content: lazy(() => import("./Reminder")) },
  name: "Copilot",
  color: "#0b57d0",
  icon: Assistant,
  Mark: PersonalAgentMark,
  Identity: PersonalIdentity,
  namedLabel: "copilot.askNamed",
  launcher: false,
  offeredEvents: [...model.offeredEvents, "copilot.device.*"],
  offered: async (options) => (await model.offered(options)) || (await ownProgram(options.refresh)),
  Page: lazy(() => import("./Page")),
  embeddedPages: { skills: lazy(() => import("./Skills").then((m) => ({ default: m.SkillsPage }))) },
  AgentFace: AgentFaceView,
  AgentIdentityFields: lazy(() => import("./AgentIdentityFields")),
  ProgramWork: lazy(() => import("./ProgramWork")),
  ReplyControl: lazy(() => import("./ReplyControl")),
  widgets: { "copilot.secretary": { View: lazy(() => import("./SecretaryWidget")) } },
  requestIdentity: (request) =>
    request.asker.kind === "service" && request.asker.face ? OrganizationRequestIdentity : undefined,
  memberWelcome: lazy(() => import("./MemberIntroduction")),
  personalOnboarding: {
    AgentStep: lazy(() => import("./SetupAgent").then((m) => ({ default: m.AgentIdentityStep }))),
    SkillsStep: lazy(() => import("./SetupAgent").then((m) => ({ default: m.AgentWorkAndSkillsStep }))),
  },
  header: lazy(() => import("./AgentCallHeader")),
  sessionOverlay: lazy(() => import("./VoiceSummon")),
  sidePanel: {
    label: "Ask Copilot",
    icon: AgentEntryMark,
    Identity: PanelIdentity,
    namedLabel: "copilot.askNamed",
    Panel: lazy(() => import("./Panel")),
  },
  title: (_route, _files, t) => t("copilot.pageTitle"),
  // A person's skill is a Drive file of its own kind (WA6): opened from Drive, it is Copilot's skill editor.
  kinds: [
    {
      id: "skill",
      label: "Skill",
      plural: "Skills",
      title: "Untitled skill",
      color: "#0b57d0",
      icon: BookOpen,
      creatable: false,
      View: lazy(() => import("./SkillFile")),
    },
  ],
};

/** Individual settings pages remain available even when background work is off. */
export const agent: AppManifest = {
  id: "agent",
  routeAliases: ["/chat/agent"],
  name: "Agent profile",
  messages: "copilot",
  service: "copilot",
  color: "#0b57d0",
  icon: Assistant,
  Mark: PersonalAgentMark,
  Identity: PersonalIdentity,
  account: (workspace) => workspace?.role !== "guest",
  accountPages: [
    { path: "/agent/profile", label: "copilot.work.settings", group: "agents", order: 10 },
    {
      path: "/agent/instructions",
      label: "copilot.settings.tab.profile",
      group: "agents",
      order: 20,
      icon: SlidersHorizontal,
    },
    { path: "/agent/memory", label: "copilot.memory.title", group: "agents", order: 30, icon: BookOpen },
    { path: "/agent/background", label: "copilot.work.title", group: "agents", order: 40, icon: Clock3 },
    { path: "/agent/voice", label: "copilot.settings.tab.voice", group: "agents", order: 70, icon: Mic },
    {
      path: "/agent/skills",
      label: "copilot.settings.tab.skills",
      group: "agents",
      order: 80,
      icon: Sparkles,
      requiresModel: true,
    },
    { path: "/agent/apps", label: "copilot.settings.tab.connected", group: "connections", order: 30, icon: Link },
    { path: "/agent/models", label: "copilot.keys.title", group: "connections", order: 40, icon: Assistant },
  ],
  embeddedPages: { permissions: lazy(() => import("./Agent").then((m) => ({ default: m.AgentPermissions }))) },
  requestIdentity: (request) => (request.app?.client.startsWith("agent:") ? PersonalRequestIdentity : undefined),
  Page: lazy(() => import("./AgentPage")),
  title: (route, _files, t) =>
    route.split("?")[0] === "/chat/agent"
      ? t("copilot.pageTitle")
      : t(agent.accountPages?.find((page) => page.path === route)?.label ?? "workspace.settings"),
};

import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { DEVICE_RULE } from "@open-workspace/copilot-contracts";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { FEATURE_SUITES } from "@open-workspace/core/feature-suites";
import { platformSteps } from "@open-workspace/core/setup";
import { lazy } from "react";

registerMessages(
  "copilot",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/*
 * Admin › Apps › AI & knowledge (WSA-041): shared agents and each employee's assistant. The rules for the
 * organization and each group are Copilot's settings, which the console draws beside it with their locks, and which a
 * group's administrators see for their group. Admin › Apps › Skills lists the skills the organization published (WA6).
 */
export const copilotPages: AdminPage[] = [
  {
    id: "copilot.agents",
    section: "ai",
    topic: 1,
    name: "Shared agents",
    messages: "copilot",
    order: 45,
    requiresModel: true,
    requiresSuite: FEATURE_SUITES.aiAssistant,
    privileges: { organization: [ids.copilotAgentsManage, ids.adminSettingsManage] },
    Page: lazy(() => import("./AdminAgents")),
    setup: [{ step: platformSteps.agent, Step: lazy(() => import("./SetupAgent")) }],
  },
  // Drawn among the assistant's settings, which an organization without a model reaches too: it is the one that needs a
  // person's own program most (decision 0152).
  {
    id: "copilot.devices",
    section: "ai",
    topic: 1,
    name: "Agents on people’s computers",
    messages: "copilot",
    order: 48,
    unlisted: true,
    managedSettings: [DEVICE_RULE],
    privileges: { organization: [ids.copilotAgentsManage, ids.adminSettingsManage] },
    Page: lazy(() => import("./DeviceRulePanel").then((module) => ({ default: module.DeviceRulePanel }))),
  },
  {
    id: "copilot.setup",
    section: "ai",
    topic: 1,
    name: "Setup help",
    messages: "copilot",
    order: 47,
    unlisted: true,
    requiresModel: true,
    requiresSuite: FEATURE_SUITES.aiAssistant,
    setupHelp: true,
    Page: lazy(() => import("./SetupHelp")),
  },
  // The organization's published skills (WA6), each taken away from here.
  {
    id: "copilot.skills",
    section: "ai",
    topic: 1,
    name: "Skills",
    messages: "copilot",
    order: 46,
    requiresModel: true,
    requiresSuite: FEATURE_SUITES.aiAssistant,
    privileges: { organization: [ids.copilotSkillsManage] },
    Page: lazy(() => import("./AdminSkills")),
  },
];

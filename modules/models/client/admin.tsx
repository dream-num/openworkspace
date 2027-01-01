import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { FEATURE_SUITES } from "@open-workspace/core/feature-suites";
import { platformSteps } from "@open-workspace/core/setup";
import { lazy } from "react";

registerMessages(
  "models",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/*
 * The models module has no app of its own: what a person sees of it is Admin › AI & agents › AI models, where Google's Admin
 * console keeps its generative AI settings (docs/design/models.md, section 6). One page, with a tab for each part.
 */
export const modelsPages: AdminPage[] = [
  {
    id: "models.ai",
    section: "ai",
    shortcuts: [
      {
        id: "roles",
        label: "models.tab.roles",
        aliases: "默认模型 主模型 秘书用的大模型 切换模型 default model Copilot primary model",
        requiresModel: true,
        privileges: { organization: [ids.modelsBudgetManage] },
      },
      {
        id: "connections",
        label: "models.tab.connections",
        aliases: "模型连接 模型供应商 模型密钥 model providers API key",
        privileges: { organization: [ids.modelsConnectionsManage] },
      },
      {
        id: "features",
        label: "models.tab.features",
        aliases: "启用秘书 开启 AI 功能 AI features enable Copilot",
        privileges: { organization: [ids.modelsFeaturesManage] },
      },
    ],
    name: "AI models and policies",
    messages: "models",
    order: 30,
    privileges: {
      department: [ids.adminReportsRead, ids.reportsRead],
      organization: [
        ids.modelsConnectionsManage,
        ids.modelsBudgetManage,
        ids.modelsFeaturesManage,
        ids.modelsLearningManage,
        ids.modelsAssetsManage,
        ids.modelsTraceRead,
      ],
    },
    Page: lazy(() => import("./Models")),
    settingsInPage: true,
    // The first set-up's models steps (FR1), drawn by the set-up pages beside this page's tabs.
    setup: [
      {
        step: platformSteps.connection,
        Step: lazy(() => import("./Setup").then((module) => ({ default: module.Connection }))),
      },
      {
        step: platformSteps.speech,
        Step: lazy(() => import("./Setup").then((module) => ({ default: module.Speech }))),
      },
      {
        step: platformSteps.features,
        Step: lazy(() => import("./Setup").then((module) => ({ default: module.Features }))),
      },
    ],
  },
  {
    id: "models.disclosure",
    section: "ai",
    name: "AI disclosure",
    messages: "models",
    order: 31,
    privileges: { organization: [ids.modelsDisclosureManage] },
    Page: lazy(() => import("./AiDisclosurePage")),
  },
  {
    id: "models.processes",
    section: "reporting",
    aliases: "流程报告 业务流程分析 process analytics",
    name: "Processes",
    messages: "models",
    order: 25,
    requiresModel: true,
    requiresSuite: FEATURE_SUITES.aiOperations,
    privileges: { organization: [ids.modelsProcessManage, ids.modelsReleasePromote, ids.modelsTraceRead] },
    Page: lazy(() => import("./ProcessesPage")),
  },
];

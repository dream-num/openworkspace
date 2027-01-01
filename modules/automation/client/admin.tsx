import { PEOPLE_ADD_SERVERS } from "@open-workspace/automation-contracts/connectors";
import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { lazy } from "react";

registerMessages(
  "flows",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/**
 * Admin › Apps › Flows (FLW-041): every flow of the organization, pausing one, and the settings beside it; Admin ›
 * Connections › Outside services and agents (X8, AGF-028): connectors to
 * outside agents and MCP servers, who they are offered to, the organization's connections and the servers people
 * added; and Admin › Connections › Connections for flows (X6, AGF-013): the outside HTTP services flows may call, and the
 * approvals they wait for.
 */
export const flowsPages: AdminPage[] = [
  {
    id: "automation.flows",
    section: "apps",
    group: "automation",
    aliases: "组织的流程 自动化 工作流 流程卡住 workflow",
    name: "Flows of the organization",
    messages: "flows",
    order: 40,
    privileges: { organization: [ids.automationFlowsManage] },
    Page: lazy(() => import("./AdminFlows")),
  },
  {
    id: "automation.connectors",
    section: "connections",
    topic: 1,
    aliases:
      "外部服务和智能体 接入外部 MCP 服务器 添加连接器 MCP 服务连接 外部智能体 external agents MCP server connector",
    managedSettings: [PEOPLE_ADD_SERVERS],
    name: "Outside services and agents",
    messages: "flows",
    order: 20,
    fullPage: (route) => {
      const [id, page, from] = route.split("/");
      if (page === "audience")
        return { title: "flows.connectors.changeAudience", backRoute: from === "list" ? "" : id };
    },
    privileges: { organization: [ids.automationConnectionsManage] },
    Page: lazy(() => import("./AdminConnectors")),
  },
  {
    id: "automation.connections",
    section: "connections",
    aliases: "流程的连接 HTTP 接口 API webhook",
    name: "Connections for flows",
    messages: "flows",
    order: 42,
    privileges: { organization: [ids.automationConnectionsManage] },
    Page: lazy(() => import("./AdminConnections")),
  },
  {
    id: "automation.datasync",
    section: "connections",
    name: "Data connections & nodes",
    messages: "flows",
    order: 43,
    privileges: {
      organization: [ids.automationConnectionsManage, ids.departmentsConnections, ids.departmentsNodeGrants],
      department: [ids.departmentsConnections, ids.departmentsNodeGrants],
    },
    Page: lazy(() => import("./AdminDataSync")),
  },
];

import type { AdminPage } from "@open-workspace/client-core/admin";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { platformSteps } from "@open-workspace/core/setup";
import { lazy } from "react";

/**
 * Account › Interface (U8-4): lets organization administrators choose the workspace's installed interface pack
 * (layout & visual skin) and default color palette (optionally locked for members). Also draws the first-run Setup
 * layout step when two or more interface packs are installed. Loads when opened.
 */
export const interfacePage: AdminPage = {
  id: "console.interface",
  section: "account",
  topic: 1,
  name: "Interface",
  messages: "admin",
  order: 40,
  privileges: { organization: [ids.adminInterfaceManage] },
  Page: lazy(() => import("./interface")),
  setup: [{ step: platformSteps.interface, Step: lazy(() => import("./SetupInterface")) }],
};

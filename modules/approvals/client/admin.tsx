import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { lazy } from "react";

registerMessages(
  "approvals",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

export const approvalsPage: AdminPage = {
  id: "approvals.management",
  section: "apps",
  name: "Approvals",
  messages: "approvals",
  order: 44,
  privileges: {
    organization: [
      ids.approvalsCategoriesManage,
      ids.approvalsAnalyticsRead,
      ids.approvalsTemplatesManage,
      ids.organizationRolesManage,
    ],
    department: [ids.approvalsAnalyticsRead, ids.approvalsTemplatesManage],
  },
  Page: lazy(() => import("./AdminApprovals")),
};

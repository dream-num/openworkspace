import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { lazy } from "react";

registerMessages(
  "calendar",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

export const calendarPages: AdminPage[] = [
  {
    id: "calendar.settings",
    section: "apps",
    group: "collaboration",
    topic: 1,
    name: "Calendar",
    messages: "calendar",
    order: 31,
    privileges: { organization: [ids.calendarProvidersManage] },
    Page: lazy(() => import("./AdminCalendarProviders")),
  },
  {
    id: "calendar.resources",
    section: "apps",
    group: "collaboration",
    topic: 1,
    name: "Calendar resources",
    messages: "calendar",
    order: 32,
    privileges: { organization: [ids.calendarResourcesManage] },
    Page: lazy(() => import("./AdminResources")),
  },
];

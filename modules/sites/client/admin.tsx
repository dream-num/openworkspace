import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { lazy } from "react";

registerMessages(
  "sites",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/*
 * Admin › Apps › Sites (S4, SITE-12): the organization's company home, the Site its administrators designate, with its
 * name, logo, colors, navigation, audience and publishers. It is the module's own settings page, so the console draws
 * Sites' settings under it: whether people land on the company home, whether programs publish, a draft's limits.
 */
export const sitesPages: AdminPage[] = [
  {
    id: "sites.settings",
    section: "apps",
    group: "documents",
    topic: 1,
    name: "Sites",
    messages: "sites",
    order: 70,
    privileges: { organization: [ids.sitesHomeManage] },
    Page: lazy(() => import("./AdminSites")),
  },
];

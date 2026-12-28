import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { lazy } from "react";

registerMessages(
  "contacts",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

export const contactsAdminPages: AdminPage[] = [
  {
    id: "contacts.external",
    section: "apps",
    name: "Contacts",
    messages: "contacts",
    order: 65,
    privileges: { organization: [ids.contactsExternalManage] },
    Page: lazy(() => import("./AdminContacts")),
  },
];

import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { lazy } from "react";

registerMessages(
  "office",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/*
 * Admin › Apps › Univer Office settings (N4): how the editors' collaboration runs across the deployment's machines
 * and what the Univer license allows there. It is the exchange module's own settings page, so the console draws that
 * module's settings under Advanced settings: where documents are worked on and how many threads work on them.
 */
export const officePages: AdminPage[] = [
  {
    id: "exchange.settings",
    section: "apps",
    group: "documents",
    topic: 1,
    name: "Univer Office settings",
    messages: "office",
    order: 10,
    deployment: true,
    managedSettings: ["exchange.clusterLicense"],
    settingsInPage: true,
    Page: lazy(() => import("./AdminCollaboration")),
  },
  {
    id: "office.document-management",
    section: "apps",
    group: "documents",
    topic: 1,
    name: "Template library",
    messages: "office",
    order: 40,
    privileges: {
      organization: [ids.officeTemplatesManage, ids.officeLibraryManage],
      department: [ids.officeLibraryManage],
    },
    Page: lazy(() => import("./AdminDocumentManagement")),
  },
  {
    id: "office.document-branding",
    section: "apps",
    group: "documents",
    topic: 1,
    name: "Document branding",
    messages: "office",
    order: 50,
    privileges: { organization: [ids.officeTemplatesManage] },
    Page: lazy(() => import("./AdminDocumentBranding")),
  },
];

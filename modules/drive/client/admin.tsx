import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { lazy } from "react";

registerMessages(
  "drive",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/*
 * Drive's pages in the Admin console let organization administrators manage files and team Drives
 * without opening their content (W13, W15). The capabilities decide who may use them.
 */
export const drivePages: AdminPage[] = [
  {
    id: "drive.files",
    section: "apps",
    group: "documents",
    name: "Files",
    messages: "drive",
    order: 10,
    privileges: { organization: [ids.driveSharingManage] },
    Page: lazy(() => import("./AdminFiles")),
    setupCompletion: lazy(() => import("./SampleFiles")),
  },
  {
    id: "drive.team-drives",
    section: "apps",
    group: "documents",
    name: "Manage shared drives",
    messages: "drive",
    order: 30,
    privileges: { organization: [ids.driveDrivesManage] },
    Page: lazy(() => import("./AdminTeamDrives")),
  },
  {
    id: "drive.labels",
    section: "apps",
    group: "documents",
    name: "Classification labels",
    messages: "drive",
    order: 50,
    privileges: { organization: [ids.driveLabelsManage] },
    Page: lazy(() => import("./AdminLabels")),
  },
  // EN2: protected Team Drives, folders and files, and the browsers approved for them.
  {
    id: "drive.protected",
    section: "security",
    group: "protection",
    name: "Protected files",
    messages: "drive",
    order: 20,
    Page: lazy(() => import("./AdminProtected")),
  },
];

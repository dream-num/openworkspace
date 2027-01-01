import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import {
  mailExternalPolicySettingKeys,
  mailGatewayEndpointKeys,
  mailPolicySettingKeys,
} from "@open-workspace/mail-contracts";
import { lazy } from "react";

registerMessages(
  "mail",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/*
 * Admin › Apps › Mail (MAIL-010): how the organization's mail server stands, the ways to set one up, its domains and
 * the connection test. It is the module's own settings page, so the console draws Mail's settings under it: the mode,
 * the instance's address, its administrator and secret.
 */
export const mailPages: AdminPage[] = [
  {
    id: "mail.settings",
    section: "apps",
    group: "collaboration",
    aliases: "员工邮箱 邮件服务器 收件箱 IMAP mailbox",
    name: "Mail",
    messages: "mail",
    order: 30,
    privileges: { organization: [ids.mailPolicyManage] },
    panels: {
      title: "mail.admin.title",
      items: [
        { id: "overview", label: "mail.admin.tabs.overview", help: "mail.admin.tabs.overviewHelp" },
        {
          id: "external",
          label: "mail.admin.tabs.external",
          help: "mail.admin.tabs.externalHelp",
          picker: {
            label: "mail.admin.providerSettings",
            group: (key) => (key.endsWith(".selfHosted") ? "native" : key.split(".")[1]),
            options: {
              native: "mail.admin.tabs.server",
              google: "mail.provider.gmail",
              microsoft: "mail.provider.microsoft",
              imap: "mail.admin.imapSettings",
            },
          },
        },
        { id: "mailboxes", label: "mail.admin.tabs.mailboxes", help: "mail.admin.tabs.mailboxesHelp" },
        { id: "rules", label: "mail.admin.tabs.rules", help: "mail.admin.tabs.rulesHelp" },
        { id: "migration", label: "mail.admin.tabs.migration", help: "mail.admin.tabs.migrationHelp" },
        { id: "delivery", label: "mail.admin.tabs.delivery", help: "mail.admin.tabs.deliveryHelp" },
      ],
      setting: (key) => {
        if (/^mail\.(google|microsoft|imap|connect|externalAccounts)\./.test(key)) return "external";
        if (key.startsWith("mail.import.")) return "migration";
        if (key.startsWith("mail.delivery.")) return "delivery";
        if (/^mail\.(native\.|selfHosted$)/.test(key)) return "external";
        return "rules";
      },
    },
    managedSettings: [...mailPolicySettingKeys, ...mailExternalPolicySettingKeys, ...mailGatewayEndpointKeys],
    Page: lazy(() => import("./AdminMail")),
  },
];

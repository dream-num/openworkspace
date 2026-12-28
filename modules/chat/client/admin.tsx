import { chatAdminManagedSettings } from "@open-workspace/chat-contracts/settings";
import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { lazy } from "react";

registerMessages(
  "chat",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/*
 * Chat in the Admin console, under Apps (CHAT-072): whether the message server runs, the
 * conversations and their members without their messages, and the policies and settings an administrator manages.
 * ChatPolicyPanel and ForwardPolicy already edit the policy and forwarding keys directly.
 */
// A department's administrator sets the message style of the department, and nothing else of Chat.
const organization = { organization: [ids.chatPolicyManage] };
export const chatPages: AdminPage[] = [
  {
    id: "chat.settings",
    section: "apps",
    name: "Chat",
    messages: "chat",
    order: 40,
    panels: {
      title: "chat.adminTitle",
      items: [
        { id: "policy", label: "chat.admin.tabs.policy", help: "chat.admin.tabs.policyHelp", privileges: organization },
        { id: "style", label: "chat.admin.tabs.style", help: "chat.admin.tabs.styleHelp" },
        { id: "spaces", label: "chat.admin.tabs.spaces", help: "chat.admin.tabs.spacesHelp", privileges: organization },
        {
          id: "connections",
          label: "chat.admin.tabs.connections",
          help: "chat.admin.tabs.connectionsHelp",
          privileges: organization,
        },
        { id: "emoji", label: "chat.admin.tabs.emoji", help: "chat.admin.tabs.emojiHelp", privileges: organization },
        {
          id: "service",
          label: "chat.admin.tabs.service",
          help: "chat.admin.tabs.serviceHelp",
          privileges: organization,
        },
      ],
      setting: (key) => (/^chat\.(agents|thirdPartyApps|guests)\./.test(key) ? "connections" : "service"),
    },
    managedSettings: chatAdminManagedSettings,
    privileges: { ...organization, department: [ids.chatPolicyManage] },
    Page: lazy(() => import("./AdminChat")),
  },
];

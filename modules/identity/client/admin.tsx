import type { AdminPage } from "@open-workspace/client-core/admin";
import { registerMessages } from "@open-workspace/client-core/i18n";
import { passwordPolicyKeys, signInRequirementKeys } from "@open-workspace/core/accounts";
import { adminPrivilegeIds as ids } from "@open-workspace/core/admin-privileges";
import { sessionSettingKeys } from "@open-workspace/core/session-control";
import { transportSettingKeys } from "@open-workspace/core/transport";
import { lazy } from "react";

registerMessages(
  "identity",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

/*
 * The identity module's pages in the Admin console, where Google's console has them: Security › Authentication,
 * Security › Password management, Security › Session control,
 * Security › API controls › App access control, and Apps › Web and mobile apps for the tools people sign in to with their workspace account (K8);
 * and Connections › Chat platforms, which Google's console has no place for.
 * The capabilities behind them (modules/identity/server/apps.ts, openid.ts) decide what the caller may do.
 */
export const identityPages: AdminPage[] = [
  {
    id: "identity.sharedagents",
    section: "ai",
    topic: 1,
    name: "Shared agents",
    messages: "identity",
    order: 46,
    privileges: {
      organization: [ids.identitySharedAgentsManage, ids.identityServiceAccountsManage],
      department: [ids.identitySharedAgentsManage],
    },
    Page: lazy(() => import("./SharedAgents")),
  },
  // Security › Session control, for Google's "Google session control" and "Google Cloud session control" (BP18).
  // Security › Authentication, for Google's 2-Step Verification and security-key policy (BP18); it takes the console's
  // placeholder of the same id.
  {
    id: "identity.authentication",
    section: "security",
    group: "signIn",
    aliases: "登录 双重验证 2FA",
    name: "Authentication",
    messages: "identity",
    order: 10,
    privileges: { organization: [ids.identityAppsManage] },
    Page: lazy(() => import("./Authentication")),
    managedSettings: Object.values(signInRequirementKeys),
  },
  // Security › Password management, for Google's password policy and its password report (BP18).
  {
    id: "identity.passwords",
    section: "security",
    group: "signIn",
    name: "Password management",
    messages: "identity",
    order: 15,
    privileges: { organization: [ids.identityAppsManage] },
    Page: lazy(() => import("./Passwords")),
    managedSettings: Object.values(passwordPolicyKeys),
  },
  {
    id: "identity.sessions",
    section: "security",
    group: "signIn",
    name: "Session control",
    messages: "identity",
    order: 25,
    privileges: { organization: [ids.identitySessionsManage] },
    Page: lazy(() => import("./SessionControl")),
    managedSettings: Object.values(sessionSettingKeys),
  },
  // Security › Encrypted connections, for requiring TLS on sign-ins and API calls (BP18, ADP-030).
  {
    id: "identity.transport",
    section: "security",
    group: "protection",
    name: "Encrypted connections",
    messages: "identity",
    order: 10,
    privileges: { organization: [ids.identityTransportRead] },
    Page: lazy(() => import("./EncryptedConnections")),
    managedSettings: Object.values(transportSettingKeys),
  },
  // Security › Single sign-on, for external OIDC/SAML 2.0 identity providers and workspace OIDC relying-party apps (BP18, ADP-060).
  {
    id: "identity.sso",
    section: "security",
    aliases: "SSO SAML OIDC 单点登陆 身份提供商",
    group: "signIn",
    name: "Single sign-on",
    messages: "identity",
    order: 20,
    privileges: { organization: [ids.identitySsoManage] },
    Page: lazy(() => import("./SingleSignOn")),
  },
  // Security › SCIM provisioning, for inbound SCIM 2.0 directory sync tokens (Okta, Entra ID, Google Cloud Identity; BP31).
  {
    id: "identity.scim",
    section: "security",
    group: "signIn",
    name: "SCIM provisioning",
    messages: "identity",
    order: 32,
    privileges: { organization: [ids.identityScimManage] },
    Page: lazy(() => import("./ScimProvisioning")),
  },
  {
    id: "identity.serviceaccounts",
    section: "security",
    group: "access",
    aliases: "服务号 机器人 Bot 服务账户 service account 客户端密钥 密钥 凭据 轮换 更换密钥 secret credentials",
    name: "Service accounts",
    messages: "identity",
    order: 26,
    privileges: { organization: [ids.identityServiceAccountsManage] },
    Page: lazy(() => import("./ServiceAccounts")),
  },
  {
    id: "security.apps",
    section: "security",
    group: "access",
    topic: 1,
    name: "App access control",
    messages: "identity",
    order: 30,
    privileges: { organization: [ids.identityAppsManage] },
    Page: lazy(() => import("./Apps")),
  },
  // Apps › Web and mobile apps, where Google's console keeps the custom apps people sign in to with their account (K8).
  {
    id: "apps.web",
    section: "apps",
    name: "Web and mobile apps",
    messages: "identity",
    order: 20,
    privileges: { organization: [ids.identitySsoManage] },
    Page: lazy(() => import("./SignInApps")),
  },
  // Admin › Connections › Chat platforms (decision 0071):
  // the apps installed on chat platforms and the targets, beside automation's Outside services and agents.
  {
    id: "identity.platforms",
    section: "connections",
    topic: 1,
    aliases: "聊天平台 钉钉 飞书 Slack",
    name: "Chat platforms",
    messages: "identity",
    order: 10,
    privileges: { organization: [ids.identityAppsManage] },
    Page: lazy(() => import("./ChatPlatforms")),
  },
];

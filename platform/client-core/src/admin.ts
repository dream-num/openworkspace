import type { AdminPrivilegeId } from "@open-workspace/core/admin-privileges";
import type { AdminRoleAssignment } from "@open-workspace/core/admin-roles";
import type { AdminScope } from "@open-workspace/core/departments";
import type { FeatureSuiteId } from "@open-workspace/core/feature-suites";
import { platformSteps } from "@open-workspace/core/setup";
import type { SetupStepView } from "@open-workspace/core/setup";
import { createContext, useContext, useEffect, useLayoutEffect, useState } from "react";
import type { ComponentType, ReactNode } from "react";
import { mayOpenAdminPage } from "./admin-access";
import type { AdminGrants } from "./admin-access";
import { callCapability } from "./capabilities";

export { useAdminList } from "./admin-list";
export {
  administersOrganization,
  adminPanels,
  holdsPrivilege,
  holdsPrivilegeSomewhere,
  isSuperAdministrator,
  mayOpenAdminPage,
  type AdminGrants,
} from "./admin-access";

/*
 * What modules add to the Admin console (ADM-02). A module contributes a page to a section by
 * saying so in its package.json (`"openWorkspace": { "admin": [...] }`, scripts/modules.mjs), and the console shows
 * it without being edited. The console itself keeps the pages Google's has and nothing here has built yet, greyed,
 * each naming the work package that brings it; a contributed page with the same id takes such a page's place.
 * Every module's settings are pages too, under Apps, drawn by the console from their definitions.
 */

export type AdminSection =
  | "directory"
  | "devices"
  | "ai"
  | "operations"
  | "apps"
  | "connections"
  | "security"
  | "reporting"
  | "billing"
  | "account";
export const adminSections: readonly AdminSection[] = [
  "directory",
  "apps",
  "ai",
  "connections",
  "security",
  "devices",
  "reporting",
  "operations",
  "billing",
  "account",
];

/** What an Admin page is given: the address after `#/admin/p/<id>`, if any. */
export interface AdminPageProps {
  route: string;
  panel?: string;
  settingsRevision?: number;
  settings?: ReactNode;
  delegatedScopes?: AdminScope[];
  roleAssignments?: AdminRoleAssignment[];
}

/** In-memory editor state is scoped to the mounted console, never to the browser or module singleton. */
export const AdminPageMemory = createContext<Map<symbol, unknown> | undefined>(undefined);

export function adminDraft<T>(initial: T) {
  const key = Symbol();
  return function useAdminDraft() {
    const memory = useContext(AdminPageMemory);
    const [value, setValue] = useState<T>(() => (memory?.has(key) ? (memory.get(key) as T) : initial));
    useLayoutEffect(() => {
      memory?.set(key, value);
    }, [memory, value]);
    return [value, setValue] as const;
  };
}

/** Resolves the signed-in member's active delegated department admin scopes and BP57 admin role assignments. */
export function useDelegatedAdminScopes(identity?: string, route = "", watch = false) {
  const [result, setResult] = useState<{
    identity: string;
    route: string;
    scopes: AdminScope[];
    roleAssignments: AdminRoleAssignment[];
  }>();
  useEffect(() => {
    if (!identity) return;
    let current = true;
    let version = 0;
    let timer: number | undefined;
    const check = () => {
      if (!document.hidden) read();
    };
    const read = () => {
      window.clearTimeout(timer);
      const pass = ++version;
      void Promise.all([
        callCapability<{ scopes: AdminScope[] }>("organization.adminscope.list", { mine: true }).then(
          (a) => a.scopes ?? [],
          () => [] as AdminScope[],
        ),
        callCapability<{ assignments: AdminRoleAssignment[] }>("admin.role.assignment.list", { mine: true }).then(
          (a) => a.assignments ?? [],
          () => [] as AdminRoleAssignment[],
        ),
      ]).then(([scopes, roleAssignments]) => {
        if (!current || pass !== version) return;
        setResult({ identity, route, scopes, roleAssignments });
        // Delegates cannot subscribe to organization-wide admin changes. Only watch their own grants
        // while the console is open, and wait for the current pair of reads to settle first.
        if (watch) timer = window.setTimeout(check, 15_000);
      });
    };
    read();
    window.addEventListener("focus", check);
    if (watch) document.addEventListener("visibilitychange", check);
    return () => {
      current = false;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", check);
      window.removeEventListener("focus", check);
    };
  }, [identity, route, watch]);
  return result?.identity === identity && result?.route === route ? result : undefined;
}

/** The grants of the person the console is drawn for; absent for the organization's owners and administrators. */
export const AdminGrantsContext = createContext<AdminGrants | undefined>(undefined);
export const useAdminGrants = () => useContext(AdminGrantsContext);

export type AdminPrivileges =
  | "any"
  | { organization?: readonly AdminPrivilegeId[]; department?: readonly AdminPrivilegeId[] };

/** Shared placement contract for contributed pages and the forms generated from settings. */
export const adminGroups = [
  "documents",
  "collaboration",
  "meetings",
  "automation",
  "services",
  "signIn",
  "protection",
  "access",
] as const;
export interface AdminPlacement {
  section: AdminSection;
  /** A disclosure within the section. Direct links precede disclosures. */
  group?: (typeof adminGroups)[number];
  /** Links in the same topic stay together. Topics are ordered within their group, starting at zero. */
  topic?: number;
  /** Order within a topic. */
  order: number;
  /** Extra search terms, shared with the assistant only when the destination is visible. */
  aliases?: string;
}

/** A module may place its generated settings form without contributing a component. */
export interface AdminSettingsPage extends AdminPlacement {
  settingsFor: string;
  /** Optional localized title instead of the service display name. */
  label?: string;
}

export interface AdminPage extends AdminPlacement {
  /** `<module>.<page>`, such as organization.users. The page's address is `#/admin/p/<id>`. */
  id: string;
  /** English; translated under `<messages>.admin.<id>.name` and `.description`, `messages` being the module's namespace. */
  name: string;
  description?: string;
  messages: string;
  /** For the deployment's administrators alone: the console does not offer it to an organization's. */
  deployment?: boolean;
  /**
   * Who opens the page besides the organization's owners and administrators (BP57): whoever holds one of these
   * privileges over the whole organization, or one of `department` over any department; "any" is everyone who
   * administers something. Without it the page is the owners' and administrators' alone, so a page whose capabilities
   * ask for that membership leaves it out.
   */
  privileges?: AdminPrivileges;
  /** Accept authorized bookmarks, but omit the page from navigation, Home, and search. */
  unlisted?: boolean;
  /** Hidden from Admin navigation when the organization has no configured AI model (BP70 / Part P.3). */
  requiresModel?: boolean;
  /** Hidden from Admin navigation and routes when this workspace Feature Suite is disabled (BP93). */
  requiresSuite?: FeatureSuiteId;
  /** Setting keys this page draws itself, omitted from its automatically generated module form. */
  managedSettings?: readonly string[];
  /** Pass the console's generated form to the page for placement, instead of appending it. */
  settingsInPage?: true;
  /** Searchable tabs rendered and routed by the page itself. Labels come from its own catalog. */
  shortcuts?: readonly {
    id: string;
    label: string;
    aliases?: string;
    privileges?: AdminPrivileges;
    requiresModel?: boolean;
  }[];
  /** Each panel has its own address. The module groups its registered settings alongside its own controls. */
  panels?: {
    title: string;
    items: readonly {
      id: string;
      label: string;
      help: string;
      aliases?: string;
      /** Who sees this panel, read as the page's own `privileges`. Without it, whoever opens the page. */
      privileges?: AdminPrivileges;
      /** Optional picker for mutually independent groups of credentials. Ungrouped settings stay visible. */
      picker?: { label: string; options: Record<string, string>; group: (key: string) => string | undefined };
    }[];
    setting: (key: string) => string;
  };
  /** For routes with their own task bar. The title is a message id; backRoute is relative to this Admin page. */
  fullPage?: (route: string) => { title: string; backRoute: string } | undefined;
  Page: ComponentType<AdminPageProps>;
  /**
   * The steps of the first set-up this module draws (FR1), each by the server's step id: the set-up pages show the
   * component for the step, and a step no page draws shows what it decides and the capabilities that do it.
   */
  setup?: SetupStepPage[];
  /** This Admin page also offers help beside the first-run steps once a model has answered. */
  setupHelp?: true;
  /** An installed module's own contribution to the completed setup page. */
  setupCompletion?: ComponentType<{ servicesOff?: readonly string[] }>;
}

/** The wizard and Admin hide the same model-dependent choices until a model is available. */
export function setupStepAvailable(id: string, modelReady: boolean) {
  if (id === platformSteps.agent || id === platformSteps.speech || id === platformSteps.features) return modelReady;
  return true;
}

/** What a set-up step's page is handed by the frame (platform/client-core/src/setup). */
export interface SetupStepProps {
  step: SetupStepView;
  /** The caller has a pending return. Finish inside the wizard instead of taking a shortcut into an app. */
  stayInSetup?: boolean;
  /** Stage the layout locally. The frame runs the save only after sign-in succeeds for the new organization. */
  prepareLayout?(save: (workspace: string) => Promise<void>): void;
  /** The step is done: the frame reads the list again and turns to the next step. */
  done(): void;
  /** "Later": the frame records it and turns to the next step. Absent for a required step. */
  later?(): void | Promise<void>;
  /** Something answered for the first time, as a model does: the still page comes alive (SET-027). */
  alive(): void;
}
export interface SetupStepPage {
  /** `<module>.<name>`, as the module's server declares it. */
  step: string;
  Step: ComponentType<SetupStepProps>;
}

/** The set-up's step pages every installed module draws, by step id. */
export const setupStepPages = () =>
  new Map(installed.flatMap((page) => page.setup ?? []).map((entry) => [entry.step, entry.Step]));

let installed: AdminPage[] = [];
let settingsPages = new Map<string, AdminSettingsPage>();
export const adminSettingsPage = (module: string) => settingsPages.get(module);

/** Sets the pages modules contribute. Called once, before the first page, beside the apps. */
export function installAdminPages(pages: AdminPage[], settings: AdminSettingsPage[] = []) {
  const ids = new Set<string>();
  for (const page of pages) {
    if (ids.has(page.id)) throw new Error(`Two Admin pages have the id ${page.id}.`);
    if (!adminSections.includes(page.section))
      throw new Error(`The Admin page ${page.id} names the section ${page.section}, which the console does not have.`);
    ids.add(page.id);
  }
  settingsPages = new Map(settings.map((page) => [page.settingsFor, page]));
  installed = [...pages];
}

export const adminPages = () => installed;

/** Keep cross-links to organization settings in sync with the target page's grants. */
export function useOrganizationAdminLink(href: `#/admin/p/${string}`) {
  const grants = useAdminGrants();
  return adminPages().some(
    (page) => `#/admin/p/${page.id}` === href && !page.deployment && (!grants || mayOpenAdminPage(page, grants)),
  )
    ? href
    : undefined;
}

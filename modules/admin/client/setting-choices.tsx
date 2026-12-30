import { useSession } from "@open-workspace/client-core/account";
import { appName, apps, describe, kindById, startPageApps } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { locales, localeNames, translate, useLocale, useT } from "@open-workspace/client-core/i18n";
import type { Locale } from "@open-workspace/client-core/i18n";
import { launcherGroupOf } from "@open-workspace/client-core/shell";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { departmentCapabilities, departmentSettingKeys } from "@open-workspace/core/departments";
import type { Department } from "@open-workspace/core/departments";
import { CREATION_KINDS, CREATION_KIND_LABELS } from "@open-workspace/core/document-management";
import { localizationSettingKeys } from "@open-workspace/core/localization-settings";
import type { Group } from "@open-workspace/core/organization";
import { useEffect, useMemo, useState } from "react";
import { visibleServices } from "./console";
import type { Listed } from "./console";
import { useAdminDirectoryRevision } from "./useAdminDirectory";

export function workspaceSettingKey(name: "startPage" | "servicesOff") {
  return `workspace.${name}`;
}

export function useStartPageOptions(companyHomeAvailable?: boolean) {
  const t = useT();
  const locale = useLocale();
  const off = useSession()?.servicesOff;
  return useMemo(() => {
    const options = startPageApps(off).map((app) => ({ id: app.id, label: appName(app, locale) }));
    if (companyHomeAvailable) options.unshift({ id: "company", label: t("admin.startPage.companyHome") });
    return options;
  }, [companyHomeAvailable, off, locale, t]);
}

export function StartPageOptions({ value }: { value: string }) {
  const [company, setCompany] = useState(false);
  const options = useStartPageOptions(company);
  useEffect(() => {
    let current = true;
    void callCapability<{ companyHomeAvailable: boolean }>("workspace.startpage.get", {}).then(
      (result) => {
        if (current) setCompany(result.companyHomeAvailable);
      },
      () => {
        if (current) setCompany(false);
      },
    );
    return () => {
      current = false;
    };
  }, []);
  return (
    <>
      {value && !options.some((option) => option.id === value) && <option value={value}>{value}</option>}
      {options.map((option) => (
        <option key={option.id} value={option.id}>
          {option.label}
        </option>
      ))}
    </>
  );
}

const languages = new Map(locales.map((tag) => [tag, localeNames[tag]]));

const searches = {
  services: { prompt: "admin.overview.filter", empty: "admin.overview.empty" },
  modules: { prompt: "admin.filterModules", empty: "workspace.admin.noMatches" },
  departments: { prompt: "admin.filterDepartments", empty: "admin.noDepartments" },
  groups: { prompt: "workspace.people.findGroup", empty: "workspace.admin.noMatches" },
  regions: { prompt: "admin.filterRegions", empty: "workspace.admin.noMatches" },
};
type Directory = keyof typeof searches;
type ChoiceSetting = { source: Directory | "languages" | "creationKinds"; hint?: string };

// Only lists of references use a picker. Other lists can contain domains, patterns or structured rules.
const choiceSettings = new Map<string, ChoiceSetting>([
  [workspaceSettingKey("servicesOff"), { source: "services" }],
  [localizationSettingKeys.allowedUiLocales, { source: "languages", hint: "admin.languagesHint" }],
  [departmentSettingKeys.directoryVisibleDepartments, { source: "departments", hint: "admin.visibleDepartmentsHint" }],
  ["automation.blockedModules", { source: "modules", hint: "admin.blockedModulesHint" }],
  ["automation.personalConnections.departmentIds", { source: "departments", hint: "admin.connectionDepartmentsHint" }],
  ["automation.personalConnections.groupIds", { source: "groups", hint: "admin.connectionGroupsHint" }],
  ["region.storeRegions", { source: "regions" }],
  ["region.processRegions", { source: "regions" }],
  ["files.allowedCreationKinds", { source: "creationKinds", hint: "admin.creationKindsHint" }],
]);

/** A name should identify the same choice in the picker, preview and saved value. */
function namedChoices(entries: [string, string][]) {
  const names = new Set<string>();
  const duplicates = new Set<string>();
  for (const [, name] of entries) {
    if (names.has(name)) duplicates.add(name);
    names.add(name);
  }
  return new Map(entries.map(([id, name]) => [id, duplicates.has(name) ? `${name} (${id})` : name]));
}

async function loadOptions(source: Directory, group: boolean, locale: Locale, signal: AbortSignal) {
  if (source === "departments") {
    const { departments } = await callCapability<{ departments: Department[] }>(
      departmentCapabilities.list.id,
      {},
      { signal },
    );
    return namedChoices(
      departments.filter((item) => item.state === "active").map((item) => [item.id, item.displayPath ?? item.name]),
    );
  }
  if (source === "groups") {
    const groups = await callCapability<Group[]>("organization.group.list", {}, { signal });
    return namedChoices(groups.map((item) => [item.id, item.email ? `${item.name} (${item.email})` : item.name]));
  }
  if (source === "regions") {
    const { regions } = await callCapability<{ regions: { id: string; name: string }[] }>(
      "region.region.list",
      {},
      { signal },
    );
    return namedChoices(regions.map((item) => [item.id, item.name]));
  }
  const listed = await callCapability<Listed[]>("workspace.module.list", {}, { signal });
  // Flows check module ids independently, including essential modules and both files and drive.
  let items = listed.filter((item) => item.state === "running");
  if (source === "services") {
    // Group exclusions only affect start pages. Drive uses the files service and Tasks uses todos.
    const targets = new Set(startPageApps().map((app) => (app.id === "drive" ? "files" : (app.service ?? app.id))));
    items = visibleServices(items).filter(
      (item) => !item.essential && (!group || (item.on !== false && targets.has(item.id))),
    );
  }
  const names = items.map<[string, string]>((item) => {
    const name = item.translations?.[locale] ?? item.name ?? item.id;
    if (source === "modules" && item.id === "files")
      return [item.id, `${name} · ${translate("admin.driveFileEvents", locale)}`];
    if (source === "modules" && item.id === "drive")
      return [item.id, `${name} · ${translate("admin.driveActions", locale)}`];
    return [item.id, name];
  });
  names.sort((a, b) => a[1].localeCompare(b[1], locale));
  return source === "modules" ? namedChoices(names) : new Map(names);
}

// A service may back several apps, and a service turned off here is absent from the current user's launcher.
function moduleGroups(choices: ReadonlyMap<string, string>) {
  const other: string[] = [];
  const groups = new Map<string, string[]>([
    ["communication", []],
    ["files", []],
    ["workspace", []],
    ["more", other],
  ]);
  const byModule = new Map<string, string[]>();
  for (const app of apps()) {
    const group = groups.get(launcherGroupOf(app));
    // A secondary entry in More must not override a named group for the same service.
    if (!group || group === other) continue;
    byModule.set(app.service ?? app.id, group);
    if (app.id === "drive") byModule.set("files", group);
  }
  for (const id of choices.keys()) (byModule.get(id) ?? other).push(id);
  return groups;
}

export function useSettingChoices(key: string, needed: boolean, group: boolean) {
  const locale = useLocale();
  const t = useT();
  const spec = choiceSettings.get(key);
  const source = spec?.source;
  const local = useMemo(() => {
    if (source === "languages") return languages;
    if (source === "creationKinds")
      return new Map(
        CREATION_KINDS.map((kind) => {
          if (kind === "upload") return [kind, t("workspace.picker.upload")];
          const label = kind === "folder" || kindById(kind) ? describe(kind, locale).label : CREATION_KIND_LABELS[kind];
          return [kind, label];
        }),
      );
  }, [source, locale, t]);
  const [options, setOptions] = useState<Map<string, string>>();
  const [failed, setFailed] = useState(false);
  const [revision, setRevision] = useState(0);
  const directory = source === "languages" || source === "creationKinds" ? undefined : source;
  // Subscribe with the row. Opening the picker starts just one read, so a failed attempt stays visible for retry.
  const live = useAdminDirectoryRevision(directory === "groups" || directory === "departments" ? directory : undefined);
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!directory || !needed) return;
        const controller = new AbortController();
        const { signal } = controller;
        setFailed(false);
        void loadOptions(directory, group, locale, signal).then(
          (result) => {
            if (!signal.aborted) setOptions(result);
          },
          () => {
            if (signal.aborted) return;
            setOptions(undefined);
            setFailed(true);
          },
        );
        return () => controller.abort();
      }),
    [needed, directory, group, locale, revision, live],
  );

  const choices = local ?? options;
  const groups = useMemo(() => {
    if (!choices || (source !== "modules" && source !== "services")) return;
    return Array.from(moduleGroups(choices), ([key, ids]) => ({ label: t(`workspace.apps.group.${key}`), ids }));
  }, [choices, source, t]);
  return {
    choices,
    groups,
    hint: spec?.hint,
    search: directory && searches[directory],
    showIds: source === "services" || source === "languages",
    pending: needed && Boolean(directory) && !choices,
    failed,
    retry: () => setRevision((value) => value + 1),
  };
}

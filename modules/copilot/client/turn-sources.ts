import { appById, appName, apps } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { BookOpen, ClipboardList, ExternalLink, FileAudio } from "@open-workspace/client-core/ui/icons";
import { meetingPreviewSourceChanges, secretarySourceChanges } from "@open-workspace/copilot-contracts";
import type { RunSourceSelection } from "@open-workspace/copilot-contracts";
import { PROJECT_EVENTS } from "@open-workspace/core/projects";
import { CONTEXT_MAX_RESOURCES } from "@open-workspace/core/surface";
import { useLayoutEffect, useCallback, useEffect, useRef, useState } from "react";
import { isComposerApp } from "./composer-apps";
import type { PromptToken } from "./project-references";
import type { conversationStore } from "./store";

export interface SourceOption {
  selection: RunSourceSelection;
  name: string;
  detail: string;
  app?: string;
  icon?: typeof BookOpen;
  alias?: string;
  searchOnly?: boolean;
}

export const sourceKey = (item: RunSourceSelection) =>
  JSON.stringify(
    item.kind === "project"
      ? [item.kind, item.projectId]
      : item.kind === "workspace"
        ? [item.kind, item.type]
        : [item.kind, item.connector, item.connection],
  );
export const sourceName = (option: SourceOption) => [option.name, option.detail].filter(Boolean).join(" · ");
export function matchesSource(option: SourceOption, query: string) {
  const term = query.trim().toLocaleLowerCase();
  return [sourceName(option), option.app, option.alias].some((value) => value?.toLocaleLowerCase().includes(term));
}

// App search lists resource types. Both composer shortcuts offer each app once,
// with projects handled by their own picker.
const appOrder = new Map(["drive", "calendar", "mail", "chat", "tasks"].map((id, index) => [id, index]));
export function appSources(options: SourceOption[]) {
  const byApp = new Map<string, SourceOption>();
  for (const option of options) {
    if (!option.app || option.selection.kind !== "workspace" || option.searchOnly) continue;
    if (!byApp.has(option.app)) byApp.set(option.app, option);
  }
  const rank = (source: SourceOption) => appOrder.get(source.app ?? "") ?? appOrder.size;
  return [...byApp.values()].sort((a, b) => rank(a) - rank(b));
}

const sourceChanges = [
  "authorization.access.changed",
  "knowledge.indexing.changed",
  "automation.connector.changed",
  "automation.connection.connected",
  "automation.connection.disconnected",
  "automation.connection.changed",
];

const sourceEvents = [
  ...meetingPreviewSourceChanges,
  PROJECT_EVENTS.goalUpdated,
  PROJECT_EVENTS.goalArchived,
  PROJECT_EVENTS.resourceBound,
  "minutes.summary.edited",
  "recording.recording.deleted",
  "authorization.access.changed",
  "todos.item.changed",
  "todos.item.assigned",
  "todos.item.completed",
  "todos.item.deleted",
  "todos.item.dismissed",
  "todos.list.deleted",
  ...secretarySourceChanges,
];

const answerEvents = [...new Set([...sourceEvents, ...sourceChanges, ...Object.values(PROJECT_EVENTS)])];

/** Recheck visible answers and notices after a permission change or a return to this tab. */
export function useSourceRefresh(answers?: typeof conversationStore.checkedAnswers, load?: () => Promise<void>) {
  const refreshSources = useCallback(
    (invalidate: boolean) => {
      if (load && !document.hidden) void load();
      void answers?.refresh(document.hidden ? "hidden" : invalidate ? "invalidate" : "check");
    },
    [answers, load],
  );
  useLiveEvents(
    answers ? answerEvents : load ? sourceEvents : [],
    () => refreshSources(true),
    () => refreshSources(true),
  );
  useEffect(() => {
    if (!load && !answers) return;
    const focus = () => refreshSources(true);
    const timer = window.setInterval(() => {
      if (!document.hidden) refreshSources(false);
    }, 30_000);
    window.addEventListener("focus", focus);
    document.addEventListener("visibilitychange", focus);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", focus);
      document.removeEventListener("visibilitychange", focus);
    };
  }, [load, answers, refreshSources]);
}

interface Offered {
  id: string;
  enabled: boolean;
  connection?: { id: string; account?: string; state: string };
  organization: { id: string; name: string }[];
}
interface ReadOperation {
  connector: string;
  connectorName: string;
  connection: string;
  authorization?: string;
  kind: "personal" | "organization";
  reads: boolean;
}
// A source with its own symbol is searchable but has no independent app in the launcher.
interface WorkspaceSource {
  label: string;
  icon?: SourceOption["icon"];
  alias?: string;
  searchOnly?: boolean;
}
const workspaceSources: Record<string, Record<string, WorkspaceSource>> = {
  automation: { externalRef: { label: "copilot.source.externalRecords", icon: ExternalLink } },
  projects: {
    project: { label: "copilot.source.projects", searchOnly: true },
    policy: { label: "copilot.source.policies", icon: BookOpen, alias: "copilot.source.policiesAlias" },
  },
  minutes: { summary: { label: "copilot.source.minutes", icon: ClipboardList } },
  transcription: { transcript: { label: "copilot.source.transcripts", icon: FileAudio } },
  chat: { message: { label: "copilot.source.chat" } },
  drive: { file: { label: "copilot.source.files", alias: "copilot.source.driveAlias" } },
  mail: { message: { label: "copilot.source.mail" } },
  calendar: { event: { label: "copilot.source.calendar" } },
  contacts: { contact: { label: "copilot.source.contacts" } },
  todos: { item: { label: "copilot.source.tasks", alias: "copilot.source.tasksAlias" } },
};

async function options(t: ReturnType<typeof useT>) {
  const [outside, operations, workspace] = await Promise.allSettled([
    callCapability<{ connectors: Offered[] }>("automation.connector.list"),
    callCapability<ReadOperation[]>("automation.connection.operations", { forQuestion: true }),
    callCapability<{ sources: { type: string; module: string }[] }>("knowledge.source.list"),
  ]);
  const found = new Map<string, SourceOption>();
  const add = (option: SourceOption) => found.set(sourceKey(option.selection), option);
  if (workspace.status === "fulfilled")
    for (const { type, module } of workspace.value.sources) {
      const app = appById(module) ?? apps().find((item) => item.service === module);
      const source = workspaceSources[module]?.[type.slice(module.length + 1)];
      const name = source ? t(source.label) : app ? appName(app) : t("copilot.source.unnamed");
      add({
        selection: { kind: "workspace", type },
        name,
        detail: "",
        searchOnly: source?.searchOnly,
        app: source?.icon ? undefined : app?.id,
        icon: source?.icon,
        alias: source?.alias && t(source.alias),
      });
    }
  if (operations.status === "fulfilled") {
    const connectors = new Map(
      outside.status === "fulfilled" ? outside.value.connectors.map((c) => [c.id, c] as const) : [],
    );
    for (const op of operations.value) {
      if (!op.reads) continue;
      const offered = connectors.get(op.connector);
      if (!offered && !op.connector.startsWith("api:")) continue;
      const own = offered?.connection?.id === op.connection ? offered.connection : undefined;
      const shared = offered?.organization.find((c) => c.id === op.connection);
      if (
        offered &&
        (!offered.enabled || (own && own.state !== "connected") || (!own && !shared && op.connection !== op.connector))
      )
        continue;
      const detail =
        own?.account ||
        shared?.name ||
        (op.connection === op.connector
          ? t("copilot.source.noAccount")
          : t(op.kind === "personal" ? "copilot.source.personalAccount" : "copilot.source.organizationAccount"));
      add({
        selection: {
          kind: "connection",
          connector: op.connector,
          connection: op.connection,
          ...(op.authorization && { authorization: op.authorization }),
        },
        name: op.connectorName,
        detail,
      });
    }
  }
  const entries = [...found.values()];
  const labels = new Map<string, string[]>();
  for (const [key, option] of found) {
    const label = sourceName(option);
    const group = labels.get(label);
    if (group) group.push(key);
    else labels.set(label, [key]);
  }
  for (const group of labels.values()) {
    if (group.length < 2) continue;
    // Keep duplicate names distinct across refreshes without showing private connection IDs.
    group.sort().forEach((key, i) => {
      const option = found.get(key)!;
      option.name = t("copilot.source.numbered", { name: option.name, index: i + 1 });
    });
  }
  const error = [outside, operations, workspace].some(
    (result) => result.status === "rejected" && result.reason?.code !== "not_found",
  );
  return {
    entries,
    error,
    manage: outside.status === "fulfilled" && Boolean(appById("connections")?.connectionManager),
  };
}

function updateSource(selected: RunSourceSelection[], item: RunSourceSelection, include: boolean) {
  const key = sourceKey(item);
  if (!include) return selected.filter((s) => sourceKey(s) !== key);
  // Reauthorizing an account can replace its authorization without changing its key.
  const same = selected.find((s) => sourceKey(s) === key);
  if (same) return selected.map((s) => (s === same ? item : s));
  return selected.length >= CONTEXT_MAX_RESOURCES ? selected : [...selected, item];
}

export function useTurnSources(identity: string | undefined, requested: boolean) {
  const t = useT(),
    locale = useLocale();
  const translate = useRef(t);
  useLayoutEffect(() => {
    translate.current = t;
  });
  const [catalog, setCatalog] = useState<Awaited<ReturnType<typeof options>>>();
  const [selected, setSelected] = useState<RunSourceSelection[]>([]);
  const scope = requested || selected.length ? identity : undefined;
  const version = useRef(0),
    loading = useRef(false),
    mounted = useRef(false);
  const refresh = useCallback(() => {
    if (!scope || !mounted.current) return;
    ++version.current;
    setCatalog(undefined);
    if (document.hidden || loading.current) return;
    loading.current = true;
    void (async () => {
      try {
        while (mounted.current && !document.hidden) {
          const current = version.current;
          const result = await options(translate.current);
          if (current === version.current) {
            if (mounted.current) setCatalog(result);
            break;
          }
        }
      } finally {
        loading.current = false;
      }
    })();
  }, [scope, locale]);
  useEffect(() => {
    if (!scope) return;
    mounted.current = true;
    refresh();
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      mounted.current = false;
      ++version.current;
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [refresh, scope]);
  useLiveEvents(scope ? sourceChanges : [], refresh, refresh);
  const available = new Map(catalog?.entries.map((option) => [sourceKey(option.selection), option]));
  function current(item: RunSourceSelection) {
    const option = available.get(sourceKey(item));
    if (
      item.kind === "connection" &&
      option?.selection.kind === "connection" &&
      option.selection.authorization !== item.authorization
    )
      return;
    return option;
  }
  const chosen = new Set(selected.filter(current).map(sourceKey));
  const ready = chosen.size === selected.length;
  const canAdd = (option: SourceOption) =>
    selected.length < CONTEXT_MAX_RESOURCES || selected.some((item) => sourceKey(item) === sourceKey(option.selection));
  function add(option: SourceOption) {
    setSelected((previous) => updateSource(previous, option.selection, true));
  }
  function remove(item: RunSourceSelection) {
    setSelected((previous) => updateSource(previous, item, false));
  }
  return { catalog, available, current, chosen, selected, ready, canAdd, add, remove, setSelected, refresh };
}

const draftKey = "ows.privateSecretary.sourceAuthorization";
interface PendingDraft {
  scope: string;
  session?: string;
  text: string;
  tokens?: PromptToken[];
  dictated: boolean;
  selected: RunSourceSelection[];
}

function validSources(value: unknown): value is RunSourceSelection[] {
  return (
    Array.isArray(value) &&
    value.length <= CONTEXT_MAX_RESOURCES &&
    value.every(
      (s) =>
        s &&
        ((s.kind === "workspace" && typeof s.type === "string") ||
          (s.kind === "connection" &&
            typeof s.connection === "string" &&
            typeof s.connector === "string" &&
            (s.authorization === undefined || typeof s.authorization === "string"))),
    )
  );
}

/** Kept in this tab only, for a sign-in that leaves the workspace. Never restore another person's or an earlier secretary's conversation. */
export function saveSourceDraft(draft: PendingDraft) {
  sessionStorage.setItem(draftKey, JSON.stringify(draft));
}
export function takeSourceDraft(scope: string): PendingDraft | undefined {
  try {
    const raw = sessionStorage.getItem(draftKey);
    if (!raw) return;
    const draft: PendingDraft = JSON.parse(raw);
    if (draft.scope !== scope) return;
    sessionStorage.removeItem(draftKey);
    if (
      (draft.session !== undefined && typeof draft.session !== "string") ||
      typeof draft.text !== "string" ||
      typeof draft.dictated !== "boolean" ||
      !validSources(draft.selected)
    )
      return;
    if (
      !Array.isArray(draft.tokens) ||
      !draft.tokens.every(
        (token, i, tokens) =>
          token &&
          Number.isInteger(token.start) &&
          Number.isInteger(token.end) &&
          token.start >= (tokens[i - 1]?.end ?? 0) &&
          token.end > token.start + 2 &&
          (token.kind === "skill" ||
            (token.kind === "app" && isComposerApp(token.app)) ||
            (token.kind === "project" &&
              typeof token.projectId === "string" &&
              !!token.projectId &&
              (token.linkedSince === undefined || Number.isFinite(token.linkedSince)))) &&
          (draft.text[token.start] === "@" || draft.text.startsWith(" @", token.start)) &&
          draft.text[token.end - 1] === " ",
      )
    )
      delete draft.tokens;
    return draft;
  } catch {
    /* The browser may have discarded its tab storage. */
  }
}

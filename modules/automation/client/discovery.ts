import type { FlowDocument, FlowFunction, FlowStarter } from "@open-workspace/automation-contracts";
import { aiSteps, isAiStep } from "@open-workspace/automation-contracts/ai";
import { chatMessageCreated } from "@open-workspace/automation-contracts/chat";
import { connectorCalls } from "@open-workspace/automation-contracts/connectors";
import type { OfferedConnector, UsableOperation } from "@open-workspace/automation-contracts/connectors";
import { decisionSteps, waitUntilStep } from "@open-workspace/automation-contracts/durable";
import { startsOnIncomingWebhook } from "@open-workspace/automation-contracts/incoming-webhooks";
import { AGENT_STEP, startsOnAgent, watchedFilters } from "@open-workspace/automation-contracts/judgment";
import { ADD_RECORD, TABLE_RECORD_ADDED, tableSteps } from "@open-workspace/automation-contracts/tables";
import {
  checkIfTask,
  exportAs,
  insertTask,
  listFilterOf,
  listFilterTask,
  listenTask,
  loopTask,
  readFlow,
  tryTask,
  uniqueName,
  waitTask,
  walk,
} from "@open-workspace/automation-contracts/tree";
import { translate } from "@open-workspace/client-core/i18n";
import { calendarOccurrenceDue } from "@open-workspace/core/calendar-occurrence";
import { folderItemAdded } from "@open-workspace/core/files";
import { FALLBACK_LANGUAGE } from "@open-workspace/core/localization";
import { chatFlowSend } from "@open-workspace/core/recipient";
import { translationCapabilities } from "@open-workspace/core/translation";
import { isTimed, stepName, stepTitle } from "./Chart";
import { appOfModule, moduleLabel } from "./FlowMarks";
import { githubStarter, githubStarters } from "./github-starters";
import { actionDescription, actionHint, eventName } from "./labels";
import { fieldTerms, operationId, operationInput } from "./operation-fields";

type Translate = (key: string, values?: Record<string, string>) => string;
export const types = {
  event: "flows.catalog.event",
  query: "flows.catalog.query",
  action: "flows.catalog.action",
  ai: "flows.ai.group",
  logic: "flows.add.logic",
  data: "flows.catalog.data",
  human: "flows.catalog.human",
  wait: "flows.catalog.wait",
};
export type StepType = keyof typeof types;

/** Use module IDs so the same apps stay together in every language and interface pack. */
const appGroups = {
  "flows.groups.communication": ["mail", "outbound", "chat", "calendar", "contacts", "notifications"],
  "flows.groups.files": ["drive", "files", "office", "exchange", "sites", "forms", "nextcloud", "media"],
  "flows.groups.meetings": ["meet", "rtc", "minutes", "recording", "transcription", "translation"],
  "flows.groups.work": ["automation", "projects", "approvals", "decisions", "todos", "workbench"],
  "flows.groups.ai": ["copilot", "knowledge", "models", "agent", "agents", "skills"],
  "flows.groups.workspace": [
    "workspace",
    "organization",
    "identity",
    "admin",
    "authorization",
    "region",
    "localization",
    "security",
  ],
};

export function appGroup(module: string) {
  if (module === "identity" && appOfModule(module)?.id === "agents") return "flows.groups.ai";
  return Object.entries(appGroups).find(([, modules]) => modules.includes(module))?.[0] ?? "flows.groups.other";
}

export const controls = {
  checkIf: ["logic", "flows.step.checkIf", "flows.add.checkIfLine"],
  loop: ["logic", "flows.step.forEach", "flows.add.loopLine"],
  filter: ["data", "flows.step.filter", "flows.add.filterLine"],
  wait: ["wait", "flows.step.wait", "flows.add.waitLine"],
  listen: ["wait", "flows.step.listen", "flows.add.listenLine"],
  try: ["logic", "flows.step.try", "flows.add.tryLine"],
} as const;

export type Choice =
  | {
      kind: "call";
      fn: FlowFunction;
      operation?: ReturnType<typeof operationInput>;
      watch?: true;
      parameters?: UsableOperation["input"];
    }
  | { kind: keyof typeof controls; list?: string };
export type Capability =
  | Choice
  | { kind: "event"; starter: FlowStarter }
  | { kind: "webhook"; preset: (typeof githubStarters)[number] };

export function taskFor(definition: FlowDocument, choice: Choice, t: Translate) {
  switch (choice.kind) {
    case "wait":
      return waitTask(definition);
    case "filter":
      return listFilterTask(definition, choice.list);
    case "listen":
      return listenTask(definition, "");
    case "try":
      return tryTask(definition);
    case "loop":
      return loopTask(definition, choice.list);
    case "checkIf":
      return checkIfTask(definition, { yes: t("flows.panel.yesPath"), no: t("flows.panel.otherwisePath") });
    case "call": {
      const base = choice.operation?.operation.slice(0, 50) ?? choice.fn.id.split(".").slice(1).join(" ");
      const name = uniqueName(definition, base);
      return { name, task: { call: choice.fn.name, with: { ...choice.operation }, export: exportAs(name) } };
    }
  }
}

export const isIncomingMail = (capability?: string) => capability === "mail.message.arrived";

/** Leave the read in the chart so its arguments, permissions and exported result work like any other step. */
export function startWithWatch(definition: FlowDocument, choice: Extract<Choice, { kind: "call" }>, t: Translate) {
  const { name, task } = taskFor(definition, choice, t);
  const next = insertTask(definition, "/do", 0, name, task).document;
  delete next.input;
  next.schedule = { every: "PT15M" };
  next.document = { ...next.document, metadata: { ...next.document.metadata, connectorWatch: name } };
  return next;
}

/** Search terms use the control or published ID, independently of the Common filter. */
const searchAliasKeys = new Map<string, string>([
  ["checkIf", "flows.search.condition"],
  ["loop", "flows.search.loop"],
  ["filter", "flows.search.filter"],
  ["wait", "flows.search.wait"],
  ["listen", "flows.search.listen"],
  ["try", "flows.search.onFailure"],
  [decisionSteps.ask.id, "flows.search.approval"],
  [waitUntilStep.id, "flows.search.waitUntil"],
  [chatFlowSend, "flows.catalog.sendChat"],
  [chatMessageCreated, "flows.catalog.receiveChat"],
  [ADD_RECORD, "flows.search.appendRow"],
  [tableSteps.find.id, "flows.search.findRows"],
  [TABLE_RECORD_ADDED, "flows.search.rowAdded"],
  [calendarOccurrenceDue.type, "flows.search.meetingDue"],
  [folderItemAdded, "flows.search.folderItemAdded"],
  [translationCapabilities.document.id, "flows.search.translateDocument"],
  [translationCapabilities.message.id, "flows.search.translateMessage"],
  [aiSteps.ask.id, "flows.search.ask"],
  [aiSteps.extract.id, "flows.search.extract"],
  [aiSteps.summarize.id, "flows.search.summarize"],
  [aiSteps.classify.id, "flows.search.classify"],
  [aiSteps.write.id, "flows.search.write"],
  [aiSteps.decide.id, "flows.search.decide"],
  [aiSteps.document.id, "flows.search.writeDocument"],
  [aiSteps.research.id, "flows.search.research"],
  [AGENT_STEP, "flows.search.askAgent"],
]);

function aliasKey(capability: string) {
  if (capability === "mail.message.send") return "flows.catalog.sendMail";
  if (isIncomingMail(capability)) return "flows.catalog.receiveMail";
  if (capability === "calendar.event.create") return "flows.search.scheduleMeeting";
  if (capability === "files.file.created") return "flows.search.fileCreated";
  if (capability === "drive.folder.create") return "flows.search.createFolder";
  if (capability === "office.document.create") return "flows.search.createFile";
  if (capability === "todos.item.create") return "flows.search.createTask";
  return searchAliasKeys.get(capability);
}

function searchAliases(id: string, t: Translate) {
  const key = aliasKey(id);
  if (!key) return [];
  // Keep English shortcuts available alongside the active language, including after a language switch.
  const local = t(key);
  const english = translate(key, FALLBACK_LANGUAGE);
  const words = local === english ? local : `${local}|${english}`;
  return words
    .toLowerCase()
    .split("|")
    .map((word) => word.trim())
    .filter(Boolean);
}

function commonChoice(capability: string) {
  return (
    capability === "mail.message.send" ||
    isIncomingMail(capability) ||
    capability === chatFlowSend ||
    capability === chatMessageCreated ||
    capability === "files.file.created" ||
    capability === calendarOccurrenceDue.type ||
    capability === "office.document.create" ||
    capability === "calendar.event.create"
  );
}

export function callType(id: string, effect?: FlowFunction["effect"]): StepType {
  if (isAiStep(id) || id === AGENT_STEP) return "ai";
  if (id === decisionSteps.ask.id) return "human";
  if (id === waitUntilStep.id || id === "automation.connection.wait") return "wait";
  return effect === "none" ? "query" : "action";
}

export interface Entry {
  id: string;
  choice: Capability;
  type: StepType;
  app: string;
  group: string;
  label: string;
  hint: string;
  common: boolean;
  names: string[];
  terms: string;
}

export function catalog(
  functions: FlowFunction[] | undefined,
  starters: FlowStarter[],
  t: Translate,
  connected?: { operations: UsableOperation[]; connectors: OfferedConnector[] },
  includeWebhooks = false,
  eventsOnly = false,
) {
  const entries: Entry[] = [];
  const logic = t(types.logic);
  function add(
    choice: Capability,
    id: string,
    type: StepType,
    app: string,
    group: string,
    label: string,
    hint: string,
    extra = "",
  ) {
    const names = [label.toLowerCase(), id.toLowerCase(), ...searchAliases(id, t)];
    const terms = [...names, app, t(types[type]), hint, extra].join(" ").toLowerCase();
    const common = group === logic || type === "ai" || commonChoice(id);
    entries.push({ choice, id, type, app, group, label, hint, common, names, terms });
  }
  if (functions && !eventsOnly) {
    for (const kind of Object.keys(controls) as (keyof typeof controls)[]) {
      const [type, label, hint] = controls[kind];
      add({ kind }, kind, type, "", logic, t(label), t(hint));
    }
    for (const fn of functions) {
      if (isAiStep(fn.id) && fn.availability.state === "not_enabled") continue;
      const type = callType(fn.id, fn.effect);
      const app = moduleLabel(fn.id.split(".")[0]);
      const description = actionDescription(fn);
      let hint = actionHint(fn, t, description);
      let group = type === "ai" ? t(types.ai) : app;
      if (fn.id === decisionSteps.ask.id || fn.id === waitUntilStep.id) {
        group = logic;
        hint = t(fn.id === decisionSteps.ask.id ? "flows.add.askLine" : "flows.add.waitUntilLine");
      }
      add(
        { kind: "call", fn },
        fn.id,
        type,
        app,
        group,
        stepName(fn.name, t),
        hint,
        [stepTitle(fn.name), fn.description, description, fieldTerms(fn.input)].join(" "),
      );
    }
  }
  if (functions && connected) {
    const read = functions.find((fn) => fn.id === connectorCalls.read.id);
    const write = functions.find((fn) => fn.id === connectorCalls.write.id);
    const byId = new Map(connected.connectors.map((item) => [item.id, item]));
    for (const item of connected.operations) {
      const fn = item.reads ? read : write;
      if (!fn || fn.availability.state !== "ready") continue;
      const connector = byId.get(item.connector);
      const app = item.connectorName;
      const account = connector?.organization.find((each) => each.id === item.connection);
      const group =
        item.kind === "organization"
          ? t("flows.connectors.orgChoice", { app, name: account?.name ?? item.connection })
          : connector?.signIn === "none"
            ? app
            : t("flows.connectors.runnerChoice", { app });
      const operation = operationInput(item);
      const label = item.title && item.title !== item.operation ? item.title + " · " + item.operation : item.operation;
      const terms = [group, item.operation.replaceAll("_", " "), fieldTerms(item.input)].join(" ");
      const choice = { kind: "call" as const, fn, operation, parameters: item.input };
      if (includeWebhooks && item.reads)
        add(
          { ...choice, watch: true },
          "watch:" + operationId(operation),
          "event",
          app,
          group,
          t("flows.connectors.watch", { operation: label }),
          t("flows.connectors.watchHint"),
          terms,
        );
      if (!eventsOnly)
        add(
          choice,
          operationId(operation),
          item.reads ? "query" : "action",
          app,
          group,
          label,
          item.description || actionDescription(fn),
          terms,
        );
    }
  }
  for (const starter of starters) {
    const app = moduleLabel(starter.module);
    add(
      { kind: "event", starter },
      starter.type,
      "event",
      app,
      app,
      eventName(starter.type, t, starter.description),
      t(types.event),
      starter.description + " " + fieldTerms(starter.data),
    );
  }
  if (includeWebhooks) {
    for (const preset of githubStarters) {
      add(
        { kind: "webhook", preset },
        preset.id,
        "event",
        "GitHub",
        "GitHub",
        t(preset.label),
        t("flows.webhook.githubSetup"),
        fieldTerms(preset.schema) + " webhook GitHub " + preset.id.replaceAll("_", " "),
      );
    }
  }
  return entries;
}

export function rank(entry: Entry, query: string) {
  if (!query) return 0;
  if (entry.names.includes(query)) return 1;
  if (entry.names.some((name) => name.startsWith(query))) return 2;
  if (entry.names.some((name) => name.includes(query))) return 3;
  if (entry.app.toLowerCase() === query) return 4;
  if (entry.terms.includes(query)) return 5;
  return query.split(/\s+/).every((word) => entry.terms.includes(word)) ? 6 : -1;
}

export const starterKinds = {
  manual: "flows.starter.manual",
  schedule: "flows.starter.schedule",
  event: types.event,
  webhook: "flows.starter.incomingWebhook",
  agent: "flows.starter.agent",
};

export function starterKind(definition: FlowDocument) {
  if (startsOnAgent(definition)) return "agent";
  if (startsOnIncomingWebhook(definition)) return "webhook";
  if (isTimed(definition)) return "schedule";
  return definition.schedule?.on ? "event" : "manual";
}

/** Include nested calls and watched events even when the tile only shows the first four icons. */
export function describeFlow(definition: FlowDocument, t: Translate, effects?: Map<string, FlowFunction["effect"]>) {
  const starter = starterKind(definition);
  const apps = new Map<string, string>();
  const steps = new Set<StepType>();
  const usedControls = new Set<string>();
  const calls = new Set<string>();
  const events = new Set<string>();
  const terms = [t(starterKinds[starter])];
  function include(id: string) {
    const module = id.split(".")[0];
    const app = moduleLabel(module);
    apps.set(app, appGroup(module));
    terms.push(id, app, ...searchAliases(id, t));
  }
  if (starter === "agent") {
    for (const filter of watchedFilters(definition)) if (typeof filter.type === "string") events.add(filter.type);
  } else if (definition.schedule?.on?.one?.with?.type) events.add(definition.schedule.on.one.with.type);
  else if (starter === "webhook") {
    const preset = githubStarter(definition);
    if (preset) events.add(preset.id);
  }
  for (const node of walk(readFlow(definition))) {
    if (node.kind === "call") {
      const id = node.function.split(":")[0];
      include(id);
      calls.add(id);
      if (id === connectorCalls.read.id || id === connectorCalls.write.id) {
        const input = (node.task as { with?: Record<string, unknown> }).with;
        if (input && typeof input.operation === "string") {
          calls.add(operationId(input));
          if (definition.document.metadata?.connectorWatch === node.name) events.add("watch:" + operationId(input));
          terms.push(input.operation);
        }
      }
      steps.add(callType(id, effects?.get(id)));
      terms.push(stepName(node.function, t), stepTitle(node.function));
    } else if (node.kind === "listen" || node.kind === "wait") {
      usedControls.add(node.kind);
      steps.add("wait");
      if (node.kind === "listen" && node.event) events.add(node.event);
    } else if (node.kind === "set") {
      if (listFilterOf(node.task)) usedControls.add("filter");
      else terms.push(t("flows.step.set"));
      steps.add("data");
    } else {
      usedControls.add(node.kind === "branch" ? "checkIf" : node.kind);
      steps.add("logic");
    }
  }
  for (const kind of Object.keys(controls) as (keyof typeof controls)[]) {
    if (usedControls.has(kind)) terms.push(t(controls[kind][1]), ...searchAliases(kind, t));
  }
  for (const event of events) {
    include(event);
    terms.push(eventName(event, t));
  }
  return { starter, apps, steps, calls, events, controls: usedControls, terms: terms.join(" ").toLowerCase() };
}

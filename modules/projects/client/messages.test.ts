import assert from "node:assert/strict";
import { test } from "node:test";
import { projectCommunicationKinds } from "@open-workspace/client-core/project-communication";
import { approvalRequestStatuses, approvalStepStatuses } from "@open-workspace/core/approvals";
import { interfaceLanguages } from "@open-workspace/core/localization";
import {
  fieldKinds,
  workArithmetic,
  workAggregates,
  workColumns,
  GOAL_REPORT_FORMATS,
  PROJECT_STATES,
} from "@open-workspace/core/projects";
import { taskStates } from "@open-workspace/core/task";
import { argumentsOf, compareCatalogs, formatMessage, loadMessageRuntime } from "@open-workspace/intl/messages";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";

test("every supported project communication source has a label in both languages", () => {
  for (const kind of projectCommunicationKinds) {
    const id = `projects.communication.kind.${kind}` as const;
    assert.ok(english[id], id);
    assert.ok(chinese[id], id);
  }
});

test("each approval state, step and inbox filter has a label in both languages", () => {
  const labels = [
    ...approvalRequestStatuses.map((status) => `projects.approval.state.${status}` as const),
    ...approvalStepStatuses.map((status) => `projects.approval.step.${status}` as const),
    ...(["all", "mine", "others", "closed"] as const).map((name) => `projects.approval.filter.${name}` as const),
  ];
  for (const id of labels) {
    assert.ok(english[id], id);
    assert.ok(chinese[id], id);
  }
});

test("linked project, workflow, run and retrospective labels exist in both languages", () => {
  const labels = [
    ...[...PROJECT_STATES, "enabled" as const, "disabled" as const].map(
      (status) => `projects.panel.status.${status}` as const,
    ),
    ...[...taskStates, "suppressed" as const].map((state) => `projects.panel.run.${state}` as const),
    ...GOAL_REPORT_FORMATS.map((format) => `projects.retro.format.${format}` as const),
    ...(["tasks", "files", "meetings", "approvals", "findings"] as const).map(
      (kind) => `projects.retro.totals.${kind}` as const,
    ),
  ];
  for (const id of labels) {
    assert.ok(english[id], id);
    assert.ok(chinese[id], id);
  }
});

test("Projects's Chinese catalog has every message, with its English source's arguments (GLB-021)", async () => {
  for (const field of ["name", "description"] as const) {
    const key = `projects.app.projects.${field}` as const;
    assert.ok(chinese[key], key);
  }
  const own = Object.fromEntries(Object.entries(chinese).filter(([id]) => id in english));
  assert.deepEqual(await compareCatalogs(english, own), []);
  // The others translate texts whose English is kept in code: the app's name and what it does.
  for (const [id, text] of Object.entries(chinese).filter(([id]) => !(id in english))) {
    assert.match(id, /^projects\.(app|kind|template|menu|widget)\./);
    assert.equal((await argumentsOf(text)).size, 0, id);
  }
});

test("project field types, calculations and built-in columns have localized display names", () => {
  for (const key of [
    ...fieldKinds,
    ...workArithmetic,
    ...workAggregates,
    ...workColumns,
    "completion",
    "previous",
    "current",
    "next",
    "moveToStart",
    "moveEarlier",
    "moveLater",
    "moveToEnd",
    "selectColumn",
    "pin",
    "unpinColumn",
    "freeze",
    "autoWidth",
    "freezeLimited",
  ] as const) {
    if (key === "createdAt") continue;
    const id = `projects.work.${key}` as const;
    assert.ok(english[id], id);
    assert.ok(chinese[id], id);
  }
});

test("progress grid actions and dynamic values render in every interface language (GLB-021)", async () => {
  await loadMessageRuntime();
  const keys = [
    "copyAs",
    "groupBoundary",
    "clearNotice",
    "showing",
    "resizePanel",
    "halfPanel",
    "restorePanel",
    "currentAssignee",
    "columnSettings",
    "columnName",
    "reassignFirst",
    "notSet",
    "checked",
    "unchecked",
    "clearGroups",
    "addSubgroup",
    "replaceGroup",
    "groupLimit",
    "columnPixels",
  ] as const;
  const ids = keys.map((key) => `projects.work.${key}` as const);
  const source = Object.fromEntries(ids.map((id) => [id, english[id]]));
  for (const { tag } of interfaceLanguages) {
    const messages: Record<string, string> =
      tag === "en-US" ? english : tag === "zh-CN" ? chinese : (await import(`./locales/${tag}.ts`)).default;
    const target = Object.fromEntries(ids.map((id) => [id, messages[id]]));
    assert.deepEqual(await compareCatalogs(source, target), [], tag);
    for (const id of ids) {
      assert.ok(messages[id]?.trim(), tag + " " + id);
      const text = formatMessage(tag, messages[id], {
        count: 5,
        width: 168,
        field: "Review",
        name: "Review",
        shown: 3,
        total: 8,
      });
      assert.doesNotMatch(text, /[{}#]/, tag + " " + id);
      if (id === "projects.work.clearNotice" || id === "projects.work.replaceGroup") assert.match(text, /Review/, tag);
    }
  }
});

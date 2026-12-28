import { resolvedInputCorrections } from "../../modules/copilot/contracts/delivery.ts";

/**
 * End-to-end secretary contract for CLI and MCP clients. The transport owns authentication.
 * Use the compact discovery interface for setup and writes and the native read for full run history.
 */
export type SecretaryTransport = {
  agent(tool: string, args: object): Promise<unknown>;
  read(id: string, input: object): Promise<unknown>;
  pause(ms: number): Promise<void>;
};

export type SecretaryStep = {
  capability: string;
  outcome: string;
  call?: string;
  issue?: { code: string };
  retried?: boolean;
  corrects?: string;
  outputFile?: string;
  outputWorktree?: string;
};
export type SecretaryRun = {
  id: string;
  session: string;
  state: string;
  steps: SecretaryStep[];
  answer: string;
  startedAt: number;
  endedAt?: number;
};

export async function discoverOperation(transport: SecretaryTransport, name: string, targetKind?: string) {
  const page = (await transport.agent("find_workspace_tools", { query: name, ...(targetKind && { targetKind }) })) as {
    tools: { name: string; effect: string; targetKinds?: string[] }[];
  };
  const match = page.tools.find((item) => item.name === name);
  if (!match) throw Error("Operation unavailable to this caller: " + name);
  type Schema = {
    name: string;
    effect: string;
    inputSchema: object;
    targetKinds?: string[];
    inputByKind?: Record<string, string[]>;
  };
  type Page = { items: string[]; next?: number };
  const describe = (offset: number) =>
    transport.agent("describe_workspace_tool", { name, offset }) as Promise<Schema | Page>;
  let schema = await describe(0);
  if ("items" in schema) {
    const chunks = [...schema.items];
    while (schema.next !== undefined) {
      if (schema.next !== chunks.length || !schema.items.length) throw Error("Incomplete schema for " + name);
      const page = await describe(schema.next);
      if (!("items" in page)) throw Error("Schema changed while reading " + name);
      chunks.push(...page.items);
      schema = page;
    }
    schema = JSON.parse(chunks.join("")) as Schema;
  }
  if (schema.name !== name || !schema.inputSchema || schema.effect !== match.effect) {
    throw Error("Check the complete schema before using " + name);
  }
  if (targetKind && (!match.targetKinds?.includes(targetKind) || !schema.targetKinds?.includes(targetKind))) {
    throw Error("The operation does not support " + targetKind + ": " + name);
  }
  return schema;
}

export async function startSecretary(
  transport: SecretaryTransport,
  prompt: string,
  idempotencyKey: string,
  session?: string,
) {
  await discoverOperation(transport, "copilot_run_start");
  const started = (await transport.agent("call_workspace_tool", {
    name: "copilot_run_start",
    input: { prompt, ...(session && { session }) },
    idempotencyKey,
  })) as SecretaryRun;
  if (!started.id || !started.session) throw Error("Missing run receipt. Check history before retrying.");
  return started;
}

/** Only repeat a read whose server explicitly allows a retry. Never repeat a start or decision. */
async function readRun(transport: SecretaryTransport, input: object) {
  try {
    return await transport.read("copilot.run.read", input);
  } catch (error) {
    const issue = error as { code?: string; retryable?: boolean; retryAfter?: number } | undefined;
    if (!issue?.retryable || (issue.code !== "unavailable" && issue.code !== "rate_limited")) throw error;
    const wait = issue.retryAfter ?? (issue.code === "unavailable" ? 1 : undefined);
    if (wait === undefined || !Number.isSafeInteger(wait) || wait < 0 || wait > 30) throw error;
    await transport.pause(wait * 1000);
    return transport.read("copilot.run.read", input);
  }
}

export async function followSecretary(transport: SecretaryTransport, id: string, polls = 150) {
  for (let index = 0; index < polls; index++) {
    const result = (await readRun(transport, { id, after: 0 })) as {
      run: SecretaryRun;
      events: { type: string; outcome?: string; outputFile?: string; modelCalls?: number }[];
    };
    if (result.run.id !== id) throw Error("Different run returned.");
    // A pending confirmation belongs to the user. Never approve or resubmit on a timeout.
    if (result.run.state !== "running") return result;
    await transport.pause(2000);
  }
  throw Error("Still running. Resume with the same run ID: " + id);
}

/** A missing end event means usage is unknown. It must not dilute the mean. */
export function secretaryMetrics(result: Awaited<ReturnType<typeof followSecretary>>) {
  const { run, events } = result;
  const calls = events.find((event) => event.type === "run.finished")?.modelCalls;
  return {
    modelCalls: calls !== undefined && Number.isSafeInteger(calls) && calls > 0 ? calls : undefined,
    toolCalls: run.steps.length,
    attempts: run.steps.length + run.steps.filter((step) => step.retried).length,
    unsuccessful: run.steps.filter((step) => step.outcome !== "done").length,
    durationMs: run.endedAt === undefined ? undefined : run.endedAt - run.startedAt,
  };
}

/** Compare the event stream and the persisted steps with independently located Drive files. */
export function verifySecretaryOutputs(result: Awaited<ReturnType<typeof followSecretary>>, files: string[]) {
  const ids = (items: { outcome?: string; outputFile?: string }[]) =>
    [...new Set(items.flatMap((item) => (item.outcome === "done" && item.outputFile ? [item.outputFile] : [])))].sort();
  const expected = [...files].sort();
  const persisted = ids(result.run.steps);
  const streamed = ids(result.events.filter((event) => event.type === "tool.ended"));
  const matches = (values: string[]) =>
    values.length === expected.length && expected.every((id, i) => id === values[i]);
  const resolved = resolvedInputCorrections(result.run.steps);
  const complete = result.run.steps.every(
    (step) => step.outcome === "done" || (!!step.call && resolved.has(step.call)),
  );
  const passed =
    complete && expected.length > 0 && result.run.state === "done" && matches(persisted) && matches(streamed);
  return { expected, persisted, streamed, passed, eventsAvailable: result.events.length > 0 };
}

export type ExpectedFile = {
  kind: string;
  id?: string;
  name?: string;
  parentId?: string | null;
  minimumItems?: number;
};
type FileCheck = { run: SecretaryRun & { taskOutcome?: string; verified?: string[]; missing?: number[] } };

/** The plan must come from the task, before execution. Verify content using a separate, authorized read. */
export async function checkSecretaryDelivery(
  transport: SecretaryTransport,
  result: Awaited<ReturnType<typeof followSecretary>>,
  expectedFiles: ExpectedFile[],
  check: (ids: string[]) => Promise<boolean>,
) {
  if (!expectedFiles.length) throw Error("Supply the expected files before checking a delivery.");
  const { run } = (await readRun(transport, { id: result.run.id, expectedFiles })) as FileCheck;
  if (run.id !== result.run.id || run.session !== result.run.session) throw Error("Different run returned.");
  const ids = run.verified ?? [];
  const receipt = verifySecretaryOutputs(result, ids);
  const complete = run.taskOutcome === "success" || run.taskOutcome === "recovered";
  const matched = ids.length === expectedFiles.length && run.missing?.length === 0;
  const content = complete && matched && receipt.passed ? await check(ids) : undefined;
  return { receipt, taskOutcome: run.taskOutcome, missing: run.missing, content, passed: content === true };
}

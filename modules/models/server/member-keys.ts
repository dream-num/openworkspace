import { createHash, randomUUID } from "node:crypto";
import type { CapabilityDefinition, JsonSchema } from "@open-workspace/core/capability";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { SecretStore } from "@open-workspace/server-core/config/secrets";
import { placesOf } from "@open-workspace/server-core/config/service";
import type { ConfigurationService } from "@open-workspace/server-core/config/service";
import { dataKinds } from "@open-workspace/server-core/data-policy";
import type { Events } from "@open-workspace/server-core/events";
import type { Memberships } from "@open-workspace/server-core/memberships";
import type { MemberChat, Message } from "@open-workspace/server-core/models";
import { getGlobalDispatcher } from "undici";
import type { Calls, DeclaredUse } from "./calls.ts";
import { entryOf } from "./catalog.ts";
import type { ModelNetwork } from "./network.ts";
import { memberProviders, memberRule, policyKeys } from "./policy.ts";
import type { ModelPolicy } from "./policy.ts";
import { startingLimits } from "./presets.ts";
import { providerFor } from "./providers/index.ts";
import type { GenerateRequest } from "./providers/index.ts";
import { refusalMessages } from "./refusals.ts";
import type { ModelConnection, ModelsRepository } from "./repository.ts";

interface Options {
  configuration: ConfigurationService;
  policy: ModelPolicy;
  uses: Map<string, DeclaredUse>;
  repository: ModelsRepository;
  memberships?: Memberships;
  secrets: SecretStore;
  network: ModelNetwork;
  events?: Events;
  calls: Calls;
  feature(use: DeclaredUse, context: ExecutionContext): Promise<string | undefined>;
  stopped(workspace: string): Promise<boolean> | undefined;
}

interface Credential {
  preset: string;
  model: string;
  key: string;
}
interface Binding extends Credential {
  workspace: string;
  owner: string;
  revision: string;
  verifiedAt: number;
}
interface Grant {
  mode: MemberChat["mode"];
  sources: string[];
  providers: string[];
  models: string[];
  revision: string;
  use: DeclaredUse;
}

const digest = (...parts: unknown[]) => createHash("sha256").update(JSON.stringify(parts)).digest("hex");
// Sealed with the same server key as organization credentials, but never a connection, setting or selectable fallback.
const reference = (workspace: string, owner: string) =>
  "secret:" + digest("models.key.v1", workspace, owner).slice(0, 36);
const ticket = (grant: Grant, saved: Binding) => digest(grant.revision, saved.revision);
const validModel = (id: string) => /^[\w][\w.:/-]{0,199}$/.test(id) && !id.includes("..") && !id.endsWith(":batch");
const permitted = (grant: Grant, model: string) =>
  validModel(model) && (!grant.models.length || grant.models.includes(model));
const privateOnly = "Only the member's own interactive session may use a personal credential.";
const common = {
  version: 1,
  module: "models",
  execution: "inline",
  channels: ["http"],
  leftOut: { mcp: privateOnly, cli: privateOnly, automation: privateOnly },
} satisfies Partial<CapabilityDefinition>;
const change = {
  ...common,
  kind: "command",
  effect: "external",
  openWorld: true,
  idempotent: false,
  requires: { scopes: ["write"] },
  acts: [{ act: "edit", resource: "models.preference" }],
} satisfies Partial<CapabilityDefinition>;
const object = (
  properties: Record<string, JsonSchema>,
  required = Object.keys(properties),
): JsonSchema & { type: "object" } => ({ type: "object", properties, required, additionalProperties: false });
const string = { type: "string" };
const strings = { type: "array", items: string };
const secret = { preset: string, key: { type: "string", minLength: 1, maxLength: 4096, writeOnly: true } };
const stateSchema = object(
  {
    mode: { enum: ["off", "text", "custom", "full"] },
    sources: strings,
    saved: { type: "boolean" },
    providers: { type: "array", items: object({ id: string, name: string }) },
    active: object({ preset: string, model: string, verifiedAt: { type: "integer" }, ticket: string }),
  },
  ["mode", "providers", "sources", "saved"],
);

export function memberKeys(options: Options) {
  const { configuration, repository, memberships, secrets, calls } = options;
  const use = options.uses.get("copilot.chat");
  const denied = async (context: ExecutionContext) =>
    new WorkspaceError("forbidden", (await refusalMessages(context))("models.member.denied"));
  const failed = async (context: ExecutionContext) =>
    new WorkspaceError("unavailable", (await refusalMessages(context))("models.member.failed"));

  async function person(context: ExecutionContext) {
    if (
      context.channel !== "http" ||
      context.actor.kind !== "person" ||
      context.actor.agent ||
      !context.workspace ||
      context.delegation ||
      context.flowStep ||
      context.taskId ||
      context.setup ||
      context.privateSource ||
      context.preview ||
      context.idempotencyKey
    ) {
      throw await denied(context);
    }
    const member = await memberships?.membership?.(context.workspace, context.actor.id);
    if (!member || member.state !== "active" || member.role === "guest") throw await denied(context);
  }

  async function binding(context: ExecutionContext) {
    const value = await secrets.read(reference(context.workspace, context.actor.id));
    if (!value) return;
    const saved: Binding = JSON.parse(value);
    if (saved.workspace !== context.workspace || saved.owner !== context.actor.id) throw await denied(context);
    return saved;
  }

  async function grant(context: ExecutionContext): Promise<Grant | undefined> {
    await person(context);
    const { workspace, actor } = context;
    const at = placesOf(workspace);
    const record = await configuration.stored(policyKeys.memberKeys, "organization", at);
    const rule = memberRule((await configuration.value<string[]>(policyKeys.memberKeys, at)) ?? []);
    if (
      !rule.length ||
      !use ||
      !memberships ||
      (await options.stopped(workspace)) ||
      (await options.feature(use, context)) ||
      (await repository.use(workspace, use.declaration.id))?.enabled === false
    )
      return;
    const values = (prefix: string) => rule.filter((id) => id.startsWith(prefix)).map((id) => id.slice(prefix.length));
    if (!rule.includes("everyone")) {
      const groups = await memberships.groupsOf(workspace, actor.id);
      let included = values("group:").some((id) => groups.includes(id));
      for (const id of values("department:")) {
        if (included) break;
        included = !!(await memberships.departmentMemberUserIds?.(workspace, id, false))?.includes(actor.id);
      }
      if (!included) return;
    }
    const mode = rule[0] as Grant["mode"];
    const sources = values("source:");
    // Treat the entire permitted set as outbound, even if the first turn has no tool results.
    const sends = dataKinds.filter(
      (kind) =>
        kind === "typed" ||
        mode === "full" ||
        (kind === "messages" && sources.some((id) => id !== "drive")) ||
        ((kind === "documents" || kind === "files") && sources.includes("drive")),
    );
    // A deployment connection allowlist never implicitly authorizes an external account.
    if (await configuration.value<string[]>(policyKeys.allowedModels, at)) return;
    const kept = await configuration.value<string[]>(policyKeys.privateData, at);
    if (sends.some((kind) => kept?.includes(kind))) return;
    return {
      mode,
      sources,
      providers: values("provider:"),
      models: values("model:"),
      revision: digest(record.version, rule),
      use: { ...use, declaration: { ...use.declaration, sends } },
    };
  }

  async function state(context: ExecutionContext) {
    const access = await grant(context);
    const saved = await binding(context);
    const providers = memberProviders
      .filter((item) => access?.providers.includes(item.id))
      .map(({ id, name }) => ({ id, name }));
    const active =
      access && saved && access.providers.includes(saved.preset) && permitted(access, saved.model)
        ? { preset: saved.preset, model: saved.model, verifiedAt: saved.verifiedAt, ticket: ticket(access, saved) }
        : undefined;
    return {
      mode: access?.mode ?? "off",
      sources: access?.sources ?? [],
      saved: !!saved,
      providers,
      ...(active && { active }),
    };
  }

  // No enterprise routing, fallback, prompt traces, replay or learning. Only non-content usage leaves this closure.
  async function request(
    context: ExecutionContext,
    credential: Credential,
    access: Grant,
    expected: string | undefined,
    request?: GenerateRequest,
    signal?: AbortSignal,
    authorize?: () => Promise<void>,
  ) {
    const preset = memberProviders.find((item) => item.id === credential.preset);
    const { key, model } = credential;
    if (
      !preset?.address ||
      !access.providers.includes(preset.id) ||
      !/^[!-~]+$/.test(key) ||
      (request && (model.includes(key) || !permitted(access, model)))
    )
      throw await denied(context);
    const address = preset.address;
    const at = Date.now();
    const connection: ModelConnection = {
      id: "member-" + preset.id,
      preset: preset.id,
      name: preset.name,
      private: false,
      enabled: true,
      limits: startingLimits(preset),
      version: 1,
      createdAt: at,
      changedAt: at,
      changedBy: context.actor.id,
    };
    const candidate = { connection, model: entryOf(connection.id, { id: model }) };
    const check = async () => {
      await authorize?.();
      const current = await grant(context);
      const saved = await binding(context);
      if (
        current?.revision !== access.revision ||
        saved?.revision !== expected ||
        (await options.policy.refuses(candidate, access.use.declaration, context, { check: true }))
      )
        throw await denied(context);
    };
    await check();
    const route = await options.network.transport(connection, address);
    const send: typeof fetch = async (input, init) => {
      const url = new URL(input instanceof Request ? input.url : input);
      if (!url.href.startsWith(address + "/") || url.username || url.password) throw await denied(context);
      await check();
      return (route?.send ?? fetch)(input, { ...init, redirect: "error" });
    };
    const provider = providerFor({
      family: preset.family,
      address,
      key,
      preset: preset.id,
      transport: { dispatcher: route?.dispatcher ?? getGlobalDispatcher(), send },
    });
    const deadline = AbortSignal.timeout(connection.limits.timeoutMs);
    const caller = signal ? AbortSignal.any([deadline, signal]) : deadline;
    const slot = await calls.memberSlot(candidate, access.use, context, caller);
    if ("refused" in slot) throw await failed(context);
    const active = AbortSignal.any([caller, slot.signal]);
    let usage;
    let answer;
    try {
      if (!request) {
        const listed = await provider.listModels(active);
        await check();
        return listed
          .filter(
            (item) =>
              permitted(access, item.id) &&
              !item.id.includes(key) &&
              entryOf(connection.id, item).capabilities.includes("chat"),
          )
          .map((item) => item.id);
      }
      const result = await provider.generate(model, request, active);
      await check();
      active.throwIfAborted();
      if (JSON.stringify(result).includes(key)) throw await failed(context);
      usage = result.usage;
      answer = result;
    } catch {
      throw await failed(context);
    } finally {
      slot.release();
      if (request)
        await repository.addUsage({
          id: randomUUID(),
          workspace: context.workspace,
          actor: context.actor,
          requestId: context.requestId,
          at,
          durationMs: Date.now() - at,
          connection: connection.id,
          model,
          use: "copilot.memberChat",
          module: "copilot",
          meter: "conversation",
          operation: "generate",
          outcome: usage ? "done" : "failed",
          attempt: 0,
          ...usage,
        });
    }
    // Accounting can block on another transaction. Revalidate after it before any text or binding is released.
    await check();
    active.throwIfAborted();
    return answer;
  }

  async function chat(context: ExecutionContext, stamp: string): Promise<MemberChat> {
    const access = await grant(context);
    const saved = await binding(context);
    if (!access || !saved || ticket(access, saved) !== stamp) throw await denied(context);
    return {
      mode: access.mode,
      sources: access.sources,
      async generate(input, caller) {
        if (
          caller.actor.id !== context.actor.id ||
          caller.workspace !== context.workspace ||
          input.use !== access.use.declaration.id ||
          input.priority === "batch" ||
          (access.mode === "text" &&
            (input.tools ||
              input.output ||
              input.messages.some((m) => typeof m.content !== "string" || m.role === "tool")))
        )
          throw await denied(context);
        const { messages, tools, output, temperature, maxOutputTokens } = input;
        const result = await request(
          context,
          saved,
          access,
          saved.revision,
          { messages, tools, output, temperature, maxOutputTokens },
          input.signal,
          input.authorize,
        );
        if (Array.isArray(result)) throw await failed(context);
        // Release text only after the final authorization check, including for streaming callers.
        if (result.text) input.onText?.(result.text);
        return result;
      },
    };
  }

  memberships?.registerDuties?.({
    preview: async () => [],
    async release(context, user, reason) {
      if (reason === "leaving" && (await secrets.read(reference(context.workspace, user))))
        await secrets.write("", reference(context.workspace, user));
    },
  });

  const capability = <I>(
    definition: CapabilityDefinition,
    run: (input: I, context: ExecutionContext) => unknown,
  ): Capability => ({ definition, retainResult: false, run: run as Capability["run"] });
  const capabilities = [
    capability(
      {
        ...common,
        id: "models.key.get",
        description: "Show permitted personal providers and this member's verified binding without any credential.",
        kind: "query",
        effect: "none",
        openWorld: false,
        idempotent: true,
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: "models.preference" }],
        input: object({}),
        output: stateSchema,
      },
      (_, context) => state(context),
    ),
    capability<Omit<Credential, "model">>(
      {
        ...change,
        id: "models.key.list",
        description: "Discover personal chat models at an approved fixed endpoint without storing a key.",
        input: object(secret),
        output: object({ models: strings }),
      },
      async (input, context) => {
        const access = await grant(context);
        if (!access) throw await denied(context);
        const saved = await binding(context);
        return { models: await request(context, { ...input, model: "catalog" }, access, saved?.revision) };
      },
    ),
    capability<{ credential: Credential | null }>(
      {
        ...change,
        id: "models.key.set",
        description: "Verify with a fixed synthetic prompt and replace this member's key, or remove it with null.",
        input: object({ credential: { oneOf: [object({ ...secret, model: string }), { type: "null" }] } }),
        output: stateSchema,
      },
      async ({ credential }, context) => {
        await person(context);
        const { workspace, actor } = context;
        const ref = reference(workspace, actor.id);
        const version = await secrets.version?.(ref);
        const previous = await binding(context);
        let replacement = "";
        if (credential) {
          const access = await grant(context);
          if (version === undefined || !access) throw await denied(context);
          const result = await request(context, credential, access, previous?.revision, {
            messages: [{ role: "user", content: "Reply with OK." }],
            maxOutputTokens: 512,
          });
          if (Array.isArray(result) || !result.text.trim() || result.toolCalls.length) throw await failed(context);
          replacement = JSON.stringify({
            ...credential,
            workspace,
            owner: actor.id,
            revision: randomUUID(),
            verifiedAt: Date.now(),
          });
        }
        await secrets.write(replacement, ref, undefined, credential ? version : undefined);
        await options.events?.publish(
          context,
          "models.policy.changed",
          { scope: "person", settings: [policyKeys.memberKeys] },
          { subject: "person:" + actor.id },
        );
        return state(context);
      },
    ),
    capability<{ ticket: string; prompt: string; history: { prompt: string; answer: string }[] }>(
      {
        ...change,
        id: "models.key.ask",
        description:
          "Send only explicitly supplied text to this member's personal service without tools or workspace context.",
        input: object({
          ticket: string,
          prompt: { type: "string", minLength: 1, maxLength: 8000 },
          history: {
            type: "array",
            maxItems: 10,
            items: object({
              prompt: { type: "string", maxLength: 8000 },
              answer: { type: "string", maxLength: 32000 },
            }),
          },
        }),
        output: object({ text: string }),
      },
      async ({ ticket, prompt, history }, context) => {
        const personal = await chat(context, ticket);
        if (personal.mode !== "text") throw await denied(context);
        const messages: Message[] = [
          { role: "system", content: "You can use only the text provided here. You have no workspace access." },
        ];
        for (const turn of history)
          messages.push({ role: "user", content: turn.prompt }, { role: "assistant", content: turn.answer });
        messages.push({ role: "user", content: prompt });
        const result = await personal.generate({ use: "copilot.chat", messages }, context);
        if (!result.text.trim() || result.toolCalls.length) throw await failed(context);
        return { text: result.text };
      },
    ),
  ];
  return { capabilities, chat };
}

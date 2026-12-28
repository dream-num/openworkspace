import { randomUUID } from "node:crypto";
import { API } from "@open-workspace/core/api";
import { isWorkspaceError, WorkspaceError } from "@open-workspace/core/errors";
import type { ErrorCode } from "@open-workspace/core/errors";
import { contextFor } from "@open-workspace/server-core/capabilities";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { ServerContext } from "@open-workspace/server-core/module";
import type { FastifyInstance, FastifyReply, FastifyRequest } from "fastify";
import { POLICY_CAPABILITIES } from "./policy-capabilities.ts";

/*
 * BP84-Lite — Authenticated HTTP Routes for Policies in Force Lite.
 *
 * Every route enforces live identity via `allow("read" | "write", { pipeline: true })`
 * and dispatches exclusively through `CapabilityRegistry.execute(...)`.
 * Static policy routes are registered before `:policyId` parameter routes.
 */

const HTTP_STATUS: Record<ErrorCode, number> = {
  invalid_input: 400,
  unauthenticated: 401,
  forbidden: 403,
  not_found: 404,
  conflict: 409,
  precondition_failed: 412,
  unsupported: 501,
  not_enabled: 403,
  not_configured: 503,
  unavailable: 503,
  rate_limited: 429,
  internal: 500,
};

function sendError(request: FastifyRequest, reply: FastifyReply, error: unknown) {
  reply.header("Cache-Control", "no-store");
  if (isWorkspaceError(error) && error.code !== "internal") {
    const body = error.toBody();
    const code = HTTP_STATUS[error.code] ?? 500;
    if (body.retryAfter !== undefined) reply.header("Retry-After", String(body.retryAfter));
    return reply.code(code).send(body);
  }
  request.log.error(error, "Unhandled policies route error.");
  return reply.code(500).send({ code: "internal", message: "An internal error occurred." });
}

function requestContext(request: FastifyRequest) {
  const channel = request.headers["x-workspace-client"] === "cli" ? "cli" : "http";
  return contextFor(
    request.principal!,
    channel,
    (request.headers["x-request-id"] as string | undefined) ?? randomUUID(),
  );
}

function asPlainBody(body: unknown): Record<string, unknown> {
  if (body === undefined || body === null) return {};
  if (typeof body !== "object" || Array.isArray(body)) {
    throw new WorkspaceError("invalid_input", "Request body must be a JSON object.");
  }
  return body as Record<string, unknown>;
}

export function registerPolicyRoutes(options: {
  app: FastifyInstance;
  allow: ServerContext["allow"];
  capabilities: () => CapabilityRegistry | undefined;
}) {
  const { app, allow, capabilities } = options;

  const exec = async (request: FastifyRequest, capId: string, input: Record<string, unknown>) => {
    const registry = capabilities();
    if (!registry) {
      throw new WorkspaceError("unavailable", "Capability registry is not available.");
    }
    return registry.execute(capId, input, requestContext(request));
  };

  // --- Static policy paths first ---

  app.post<{ Body: Record<string, unknown> }>(
    `${API}/projects/policies/drafts`,
    {
      preHandler: allow("write", { pipeline: true }),
      schema: {
        tags: ["projects"],
        summary: "Create a draft policy version linked to a Drive file",
      },
    },
    async (request, reply) => {
      try {
        const body = asPlainBody(request.body);
        const created = await exec(request, POLICY_CAPABILITIES.createDraft, body);
        return reply.code(201).send(created);
      } catch (error) {
        return sendError(request, reply, error);
      }
    },
  );

  app.get<{
    Querystring: { asOf?: string; slug?: string; departmentId?: string; query?: string };
  }>(
    `${API}/projects/policies/in-force`,
    {
      preHandler: allow("read", { pipeline: true }),
      schema: {
        tags: ["projects"],
        summary: "List approved locked policies in force as of an optional date",
      },
    },
    async (request, reply) => {
      try {
        const q = request.query;
        return await exec(request, POLICY_CAPABILITIES.inForce, {
          ...(q.asOf ? { asOf: q.asOf } : {}),
          ...(q.slug ? { slug: q.slug } : {}),
          ...(q.departmentId ? { departmentId: q.departmentId } : {}),
          ...(q.query ? { query: q.query } : {}),
        });
      } catch (error) {
        return sendError(request, reply, error);
      }
    },
  );

  app.get<{
    Querystring: { asOf?: string; query?: string };
  }>(
    `${API}/projects/policies/mine`,
    {
      preHandler: allow("read", { pipeline: true }),
      schema: {
        tags: ["projects"],
        summary: "List active in-force policies applicable to the caller's organization and departments",
      },
    },
    async (request, reply) => {
      try {
        const q = request.query;
        return await exec(request, POLICY_CAPABILITIES.mine, {
          ...(q.asOf ? { asOf: q.asOf } : {}),
          ...(q.query ? { query: q.query } : {}),
        });
      } catch (error) {
        return sendError(request, reply, error);
      }
    },
  );

  app.post<{ Body: Record<string, unknown> }>(
    `${API}/projects/policies/answer`,
    {
      preHandler: allow("read", { pipeline: true }),
      schema: {
        tags: ["projects"],
        summary: "Answer a date-aware policy question strictly from the policy version in force on asOf",
      },
    },
    async (request, reply) => {
      try {
        const body = asPlainBody(request.body);
        return await exec(request, POLICY_CAPABILITIES.answerForDate, body);
      } catch (error) {
        return sendError(request, reply, error);
      }
    },
  );

  // --- Parameterized policy routes ---

  app.patch<{ Params: { policyId: string }; Body: Record<string, unknown> }>(
    `${API}/projects/policies/:policyId/draft`,
    {
      preHandler: allow("write", { pipeline: true }),
      schema: {
        tags: ["projects"],
        summary: "Update a draft policy version (refuses locked immutable versions)",
      },
    },
    async (request, reply) => {
      try {
        const body = asPlainBody(request.body);
        return await exec(request, POLICY_CAPABILITIES.updateDraft, {
          ...body,
          policyId: request.params.policyId,
        });
      } catch (error) {
        return sendError(request, reply, error);
      }
    },
  );

  app.post<{ Params: { policyId: string }; Body: Record<string, unknown> }>(
    `${API}/projects/policies/:policyId/approve-lock`,
    {
      preHandler: allow("write", { pipeline: true }),
      schema: {
        tags: ["projects"],
        summary: "Approve and lock a draft policy version with an effectiveFrom date",
      },
    },
    async (request, reply) => {
      try {
        const body = asPlainBody(request.body);
        return await exec(request, POLICY_CAPABILITIES.approveAndLock, {
          ...body,
          policyId: request.params.policyId,
        });
      } catch (error) {
        return sendError(request, reply, error);
      }
    },
  );

  app.post<{ Params: { policyId: string } }>(
    `${API}/projects/policies/:policyId/opened`,
    {
      preHandler: allow("write", { pipeline: true }),
      schema: {
        tags: ["projects"],
        summary: "Record that the caller opened a policy version so the Updated badge clears",
      },
    },
    async (request, reply) => {
      try {
        return await exec(request, POLICY_CAPABILITIES.markOpened, {
          policyId: request.params.policyId,
        });
      } catch (error) {
        return sendError(request, reply, error);
      }
    },
  );

  app.get<{ Params: { policyId: string } }>(
    `${API}/projects/policies/:policyId`,
    {
      preHandler: allow("read", { pipeline: true }),
      schema: {
        tags: ["projects"],
        summary: "Read a single policy version by id under caller department isolation",
      },
    },
    async (request, reply) => {
      try {
        return await exec(request, POLICY_CAPABILITIES.get, {
          policyId: request.params.policyId,
        });
      } catch (error) {
        return sendError(request, reply, error);
      }
    },
  );
}

import type { ModelUsage } from "@open-workspace/server-core/models";
import { APICallError, JSONParseError, NoObjectGeneratedError, RetryError, TypeValidationError } from "ai";

const limits = {
  requests: "Request rate limit.",
  burst: "Request rate increased too quickly.",
  tokens: "Token rate limit.",
  concurrency: "Concurrent request limit.",
  quota: "Token or account quota exceeded.",
  capacity: "Provider capacity exhausted.",
  unknown: "The provider did not specify a recognized limit.",
};
type Limit = keyof typeof limits;

// Only allow-listed categories leave the adapter. A provider can echo a prompt or a key
// in any field of its error, including the code. AllocationQuota has several meanings.
function limitOf(error: APICallError): Limit {
  let data: unknown = error.data;
  if (error.responseBody) {
    try {
      data = JSON.parse(error.responseBody);
    } catch {
      // Some gateways return plain text. Use only structured diagnostics from the SDK.
    }
  }
  if (!data || typeof data !== "object") return "unknown";
  const problem = "error" in data && data.error && typeof data.error === "object" ? data.error : data;
  const code = "code" in problem && typeof problem.code === "string" ? problem.code.toLowerCase() : "";
  const type = "type" in problem && typeof problem.type === "string" ? problem.type.toLowerCase() : "";
  const message = "message" in problem && typeof problem.message === "string" ? problem.message : "";
  for (const id of [code, type]) {
    switch (id) {
      case "throttling.ratequota":
      case "limitrequests":
      case "limit_requests":
      case "requests":
        return "requests";
      case "throttling.burstrate":
      case "limit_burst_rate":
        return "burst";
      case "throttling.concurrency":
        return "concurrency";
      case "throttling.resourceexhausted":
      case "throttling.serviceoverloaded":
        return "capacity";
      case "tokens":
      case "limit_tokens":
        return "tokens";
    }
  }
  if (/^request rate increased too quickly/i.test(message)) return "burst";
  if (/^requests rate limit exceeded/i.test(message)) return "requests";
  if (/^running requests reach the limit|^too many concurrent requests/i.test(message)) return "concurrency";
  if (/\btokens? (?:per (?:minute|second)|rate limit)\b|\b(?:TPM|TPS)\b/i.test(message)) return "tokens";
  if ([code, type].some((id) => id === "throttling.allocationquota" || id === "insufficient_quota")) return "quota";
  return "unknown";
}

/** Why a provider did not answer. `refused` and `failed` are its answer; `rate_limited` asks to come back later. */
export class ProviderFailure extends Error {
  readonly kind: "rate_limited" | "refused" | "failed" | "invalid_output" | "aborted";
  readonly status?: number;
  readonly temporary: boolean;
  readonly retryAfterMs?: number;
  readonly rateLimit?: Limit;
  readonly usage?: ModelUsage;
  constructor(
    kind: ProviderFailure["kind"],
    message: string,
    options: {
      status?: number;
      retryAfterMs?: number;
      rateLimit?: Limit;
      temporary?: boolean;
      usage?: ModelUsage;
    } = {},
  ) {
    super(message);
    this.name = "ProviderFailure";
    this.kind = kind;
    this.status = options.status;
    this.temporary = options.temporary ?? false;
    this.retryAfterMs = options.retryAfterMs;
    this.rateLimit = options.rateLimit;
    this.usage = options.usage;
  }
}

/** `Retry-After` in seconds or as a date, or the `retry-after-ms` some providers send. */
export function retryAfterOf(
  headers: Record<string, string | undefined> | undefined,
  now = Date.now(),
): number | undefined {
  const lower = Object.fromEntries(Object.entries(headers ?? {}).map(([name, value]) => [name.toLowerCase(), value]));
  const milliseconds = Number(lower["retry-after-ms"]);
  if (lower["retry-after-ms"] && Number.isFinite(milliseconds)) return Math.max(0, milliseconds);
  const value = lower["retry-after"]?.trim();
  if (!value) return undefined;
  if (/^\d+(\.\d+)?$/.test(value)) return Math.round(Number(value) * 1000);
  const date = Date.parse(value);
  return Number.isNaN(date) ? undefined : Math.max(0, date - now);
}

/** What went wrong, in the module's terms. The key is never part of a message. */
export function failureOf(error: unknown, signal?: AbortSignal): ProviderFailure {
  if (error instanceof ProviderFailure) return error;
  if (RetryError.isInstance(error)) return failureOf(error.lastError, signal);
  if (NoObjectGeneratedError.isInstance(error)) {
    const invalid =
      error.finishReason === "stop" &&
      (JSONParseError.isInstance(error.cause) || TypeValidationError.isInstance(error.cause));
    return new ProviderFailure(
      invalid ? "invalid_output" : "failed",
      "The provider did not return a complete value matching the requested schema.",
      { usage: error.usage },
    );
  }
  if (signal?.aborted || (error instanceof Error && error.name === "AbortError"))
    return new ProviderFailure("aborted", "The call was stopped.");
  if (APICallError.isInstance(error)) {
    const status = error.statusCode;
    if (status === 429) {
      const rateLimit = limitOf(error);
      return new ProviderFailure("rate_limited", `Provider HTTP 429. ${limits[rateLimit]}`, {
        status,
        rateLimit,
        retryAfterMs: retryAfterOf(error.responseHeaders),
      });
    }
    if (status === 401) return new ProviderFailure("refused", "The provider refused the key (401).", { status });
    if (status === 403) return new ProviderFailure("refused", "The provider denied access (403).", { status });
    if (status !== undefined && status >= 400 && status < 500)
      return new ProviderFailure("refused", `The provider did not accept the request (${status}).`, { status });
    if (status !== undefined)
      return new ProviderFailure("failed", `The provider failed (${status}).`, { status, temporary: status >= 500 });
    return new ProviderFailure("failed", "The provider could not be reached.", { temporary: true });
  }
  return new ProviderFailure("failed", "The provider could not complete the request.");
}

export function httpFailure(response: Response): ProviderFailure {
  const status = response.status;
  if (status === 429) {
    const headers: Record<string, string | undefined> = {};
    response.headers.forEach((value, key) => {
      headers[key] = value;
    });
    return new ProviderFailure("rate_limited", `Provider HTTP 429. ${limits.unknown}`, {
      status,
      rateLimit: "unknown",
      retryAfterMs: retryAfterOf(headers),
    });
  }
  if (status === 401) return new ProviderFailure("refused", "The provider refused the key (401).", { status });
  if (status === 403) return new ProviderFailure("refused", "The provider denied access (403).", { status });
  if (status >= 400 && status < 500)
    return new ProviderFailure("refused", `The provider did not accept the request (${status}).`, { status });
  return new ProviderFailure("failed", `The provider failed (${status}).`, { status, temporary: status >= 500 });
}

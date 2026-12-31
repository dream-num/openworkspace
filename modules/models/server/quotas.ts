import { createHmac, randomBytes } from "node:crypto";
import type { SecretStore } from "@open-workspace/server-core/config/secrets";
import { presetOf } from "./presets.ts";
import type { ModelConnection, ModelQuota, ModelsRepository } from "./repository.ts";

type Limits = Omit<ModelQuota, "model">;
type Priority = "interactive" | "batch";
type Start = { at?: number; tokens: number };

export interface QuotaPermit {
  /** Commit the reserved capacity only when the connection queue dispatches the call. */
  start(): boolean;
  /** A long-lived stream can confirm recovery as soon as setup succeeds. */
  accepted(): void;
  release(): void;
}
type Admission = QuotaPermit | { refused: string };
interface Waiter {
  priority: Priority;
  tokens: number;
  deadline: number;
  skipCooling: boolean;
  finish(result: Admission): void;
}

// Mainland China only. The one-second window smooths the published TTS RPM over
// 60 seconds. It is a local policy, not an advertised per-second entitlement.
// https://help.aliyun.com/zh/model-studio/rate-limit
const bailian: ReadonlyMap<string, Limits> = new Map([
  ["qwen-audio-3.1-asr-flash-streaming", { requestsPerMinute: 1200, concurrency: 200 }],
  ["qwen-audio-3.1-tts-flash", { requestsPerMinute: 180, requestsPerSecond: 3, concurrency: 100 }],
  ["qwen-audio-3.1-tts-plus", { requestsPerMinute: 180, requestsPerSecond: 3, concurrency: 30 }],
  ["qwen3-tts-flash", { requestsPerMinute: 180, requestsPerSecond: 3 }],
]);

function provider(connection: ModelConnection) {
  const address = connection.address ?? presetOf(connection.preset)?.address;
  return [connection.preset, address?.replace(/\/+$/, "")];
}

/** A pending W14 slot reserves capacity but cannot age out and join a later burst. */
function bucket(now: () => number) {
  let limits: Limits = {};
  let active = 0;
  let drafts = 0;
  let lastUse = now();
  let recovering = false;
  let probe: Start | undefined;
  let until = 0;
  let starts: Start[] = [];
  let timer: NodeJS.Timeout | undefined;
  const waiting: Waiter[] = [];

  function earliest(at: number, tokens: number) {
    if (probe || active >= (limits.concurrency ?? Infinity)) return Infinity;
    let count = 0;
    let recent = 0;
    let total = tokens;
    let ready = until;
    // Reservations have no expiry until dispatched. Committed starts are ordered by dispatch time.
    for (let i = starts.length - 1; i >= 0; i--) {
      const start = starts[i]!;
      const time = start.at ?? Infinity;
      total += start.tokens;
      if (++count >= (limits.requestsPerMinute ?? Infinity) || total > (limits.tokensPerMinute ?? Infinity))
        ready = Math.max(ready, time + 60_000);
      if (time > at - 1000 && ++recent >= (limits.requestsPerSecond ?? Infinity)) ready = Math.max(ready, time + 1000);
    }
    return ready;
  }

  function grant(tokens: number): QuotaPermit {
    active++;
    const entry: Start = { tokens };
    if (recovering) probe = entry;
    const metered = recovering || limits.requestsPerSecond || limits.requestsPerMinute || limits.tokensPerMinute;
    if (metered) starts.push(entry);
    let released = false;
    function remove() {
      const index = starts.indexOf(entry);
      if (index >= 0) starts.splice(index, 1);
    }
    return {
      start() {
        if (released || now() < until || (recovering && probe !== entry)) return false;
        lastUse = now();
        if (metered && entry.at === undefined) {
          remove();
          entry.at = now();
          const next = starts.findIndex((start) => start.at === undefined);
          starts.splice(next < 0 ? starts.length : next, 0, entry);
          pump();
        }
        return true;
      },
      accepted() {
        if (probe !== entry || entry.at === undefined || entry.at < until) return;
        probe = undefined;
        recovering = false;
        pump();
      },
      release() {
        if (released) return;
        released = true;
        active--;
        if (probe === entry) probe = undefined;
        if (entry.at === undefined) remove();
        pump();
      },
    };
  }

  function pump() {
    clearTimeout(timer);
    const at = now();
    const window = limits.requestsPerMinute || limits.tokensPerMinute ? 60_000 : 1000;
    starts = starts.filter((entry) => entry.at === undefined || entry.at > at - window);
    // Finishing a waiter removes it from this list.
    for (let i = waiting.length - 1; i >= 0; i--) {
      const request = waiting[i]!;
      if (request.skipCooling && until > at)
        request.finish({ refused: "The provider asked to wait before using this model." });
      else if (request.deadline <= at || request.deadline <= until)
        request.finish({ refused: "The provider quota was unavailable within the queue deadline." });
      else if (request.tokens > (limits.tokensPerMinute ?? Infinity))
        request.finish({ refused: "The request exceeds the model token rate limit." });
    }
    let wake = Infinity;
    while (waiting.length) {
      const request = waiting[0]!;
      const ready = earliest(at, request.tokens);
      if (Number.isFinite(ready) && ready >= request.deadline) {
        request.finish({ refused: "The model rate limit exceeds the queue deadline." });
        continue;
      }
      if (ready > at) {
        wake = waiting.reduce((next, item) => Math.min(next, item.deadline), ready);
        break;
      }
      request.finish(grant(request.tokens));
    }
    if (Number.isFinite(wake)) timer = setTimeout(pump, wake - at);
  }

  return {
    idle(at: number) {
      return !active && !drafts && !waiting.length && at >= until && at - lastUse > 60_000;
    },
    reserveDraft(lifetime: AbortSignal, share: number) {
      // Leave room for recognition and committed answers, even when several meetings start together.
      const capacity = Math.min(share, limits.concurrency ?? Infinity);
      if (
        capacity <= 2 ||
        drafts >= Math.floor(capacity / 2) ||
        lifetime.aborted ||
        waiting.length ||
        recovering ||
        earliest(now(), 0) > now()
      )
        return false;
      drafts++;
      lifetime.addEventListener(
        "abort",
        () => {
          drafts--;
        },
        { once: true },
      );
      return true;
    },
    get busy() {
      return active > 1 || recovering || waiting.length > 0;
    },
    get until() {
      return until;
    },
    hold(deadline: number) {
      recovering = true;
      until = Math.max(until, deadline);
      pump();
    },
    configure(next: Limits) {
      lastUse = now();
      limits = next;
    },
    acquire(
      priority: Priority,
      deadline: number,
      signal?: AbortSignal,
      tokens = 0,
      skipCooling = false,
    ): Promise<Admission> {
      if (signal?.aborted) return Promise.resolve({ refused: "The caller stopped before dispatch." });
      if (waiting.length >= 10_000) return Promise.resolve({ refused: "The provider quota queue is full." });
      return new Promise((resolve) => {
        const cancel = () => {
          request.finish({ refused: "The caller stopped before dispatch." });
          pump();
        };
        const request: Waiter = {
          priority,
          deadline,
          skipCooling,
          tokens,
          finish(result) {
            signal?.removeEventListener("abort", cancel);
            const index = waiting.indexOf(request);
            if (index >= 0) waiting.splice(index, 1);
            resolve(result);
          },
        };
        signal?.addEventListener("abort", cancel, { once: true });
        const before = priority === "interactive" ? waiting.findIndex((entry) => entry.priority === "batch") : -1;
        waiting.splice(before < 0 ? waiting.length : before, 0, request);
        pump();
      });
    },
  };
}

export type ProviderQuota = ReturnType<typeof bucket>;

/** One dispatcher per model service. No credential, fingerprint or alias is part of a task or usage record. */
export function providerQuotas(repository: ModelsRepository, secrets: SecretStore, now: () => number) {
  const salt = randomBytes(32);
  const buckets = new Map<string, ProviderQuota>();
  const seen = new Map<string, string>();
  let sweepAt = now() + 60_000;
  return async (connection: ModelConnection, model: string) => {
    const [preset, address] = provider(connection);
    const alias = connection.limits.quota?.account;
    const key = !alias && connection.keyRef ? await secrets.read(connection.keyRef) : undefined;
    const account = alias
      ? ["alias", alias]
      : key
        ? ["key", createHmac("sha256", salt).update(key).digest("hex")]
        : ["connection", connection.id];
    const group = JSON.stringify([preset, address, account]);
    const id = JSON.stringify([group, model]);
    const at = now();
    if (at >= sweepAt) {
      for (const [name, item] of buckets) if (item.idle(at)) buckets.delete(name);
      sweepAt = at + 60_000;
    }
    seen.set(connection.id, group);
    const defaults = preset === "qwen" && address === presetOf("qwen")?.address ? bailian.get(model) : undefined;
    // Only read a key for the connection being used. For unnamed accounts, combine
    // overrides once both connections have been observed with that credential.
    const shared = alias || [...seen].some(([other, name]) => other !== connection.id && name === group);
    const peers = shared
      ? (await repository.connections()).filter((entry) => {
          if (!entry.enabled || entry.preset !== preset || provider(entry)[1] !== address) return false;
          return alias ? entry.limits.quota?.account === alias : seen.get(entry.id) === group;
        })
      : [connection];
    // Explicit limits may be set once for all keys of an account. Resolve conflicting overrides conservatively.
    const overrides: Limits = {};
    for (const entry of peers) {
      const override = entry.limits.quota?.models?.find((item) => item.model === model);
      if (!override) continue;
      for (const field of ["concurrency", "requestsPerSecond", "requestsPerMinute", "tokensPerMinute"] as const) {
        const value = override[field];
        if (value !== undefined) overrides[field] = Math.min(value, overrides[field] ?? Infinity);
      }
    }
    const quota = buckets.get(id) ?? bucket(now);
    quota.configure({ ...defaults, ...overrides });
    buckets.set(id, quota);
    return quota;
  };
}

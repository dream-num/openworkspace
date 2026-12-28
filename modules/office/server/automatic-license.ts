import type { Bus } from "@open-workspace/server-core/bus";
import type { ConfigurationService } from "@open-workspace/server-core/config/service";
import type { GuardedOutsideTransport } from "@open-workspace/server-core/outside-transport";
import { productManifest, readFreeLicense, requestFreeLicense } from "./derivative-license.ts";
import type { FreeLicense } from "./derivative-license.ts";
import { officeLicenseSetting } from "./managed-license.ts";
import type { LicensePair } from "./managed-license.ts";

// Keep the installation identity and grant together, separate from the administrator's upload and its revision.
const installation = { installation: "office-automatic" };
const channel = "exchange.license.renewed";
const minute = 60_000;
const day = 24 * 60 * minute;

export interface AutomaticLicenseStatus {
  state: "checking" | "ready" | "retry";
  lastCheckAt?: number;
  nextCheckAt?: number;
  expiresAt?: number;
}

interface Options {
  configuration: ConfigurationService;
  transport: GuardedOutsideTransport;
  bus?: Bus;
  now?: () => number;
  check(pair: LicensePair): Promise<number | null>;
  warn(): void;
}

const credentials = ({ license, licenseKey }: LicensePair): LicensePair => ({ license, licenseKey });

/** Only sealed local storage is consulted before the SDK starts. No network request holds up startup. */
export async function automaticOfficeLicense({ configuration, transport, bus, now = Date.now, check, warn }: Options) {
  const product = await productManifest();
  const key = officeLicenseSetting.key;
  let active: FreeLicense | undefined;
  let version = -1;
  let lastCheckAt: number | undefined;
  let failures = 0;
  let stopped = false;
  let timer: NodeJS.Timeout | undefined;
  let running: Promise<void> | undefined;
  let unsubscribe: (() => void) | undefined;
  let report: AutomaticLicenseStatus = { state: "checking" };
  let apply: (pair?: LicensePair) => Promise<void>;

  async function read() {
    const stored = await configuration.stored(key, "installation", installation);
    if (!stored.set) return { version: stored.version };
    const value = await configuration.secret(key, installation);
    if (!value) throw new Error("Cannot open the sealed Office installation.");
    const cached = readFreeLicense(value);
    return {
      version: stored.version,
      changedAt: stored.changedAt,
      cached: cached.manifestDigest === product.manifestDigest ? cached : undefined,
    };
  }

  function valid(grant?: FreeLicense): grant is FreeLicense {
    return !!grant && grant.notAfter * 1000 > now();
  }

  try {
    const saved = await read();
    if (valid(saved.cached)) {
      await check(credentials(saved.cached));
      active = saved.cached;
      version = saved.version;
      lastCheckAt = saved.changedAt;
    }
  } catch {
    warn();
  }

  function schedule(at: number, state: AutomaticLicenseStatus["state"], manual = false) {
    if (stopped) return;
    const expiresAt = active && active.notAfter * 1000;
    const nextCheckAt = Math.min(at, expiresAt ?? Infinity);
    report = { state, lastCheckAt, nextCheckAt, expiresAt };
    clearTimeout(timer);
    // Wake at least daily so a distant server deadline never overflows a Node timer.
    timer = setTimeout(() => void update(manual), Math.min(day, Math.max(1000, nextCheckAt - now()))).unref();
  }

  async function activate(grant: FreeLicense, revision: number) {
    if (stopped) return;
    if (!valid(grant)) throw new Error("Expired Office license.");
    if (active?.license !== grant.license || active.licenseKey !== grant.licenseKey) await apply(credentials(grant));
    active = grant;
    version = revision;
    failures = 0;
  }

  async function expire() {
    if (active && !valid(active) && !stopped) {
      await apply();
      active = undefined;
    }
  }

  async function attempt(manual: boolean) {
    try {
      await expire();
      const saved = await read();
      if (stopped) return;
      if (valid(saved.cached) && saved.version !== version) {
        // A newer SDK may reject a still-dated cached grant. Refresh its existing identity in that case.
        const accepted = await check(credentials(saved.cached)).then(
          () => true,
          () => false,
        );
        if (accepted) {
          await activate(saved.cached, saved.version);
          lastCheckAt = saved.changedAt;
          manual = false;
        }
      }
      if (!manual && active && active.refreshAfter * 1000 > now()) {
        schedule(active.refreshAfter * 1000, "ready");
        return;
      }
      // Only one process should contact Univer. Peers pick up the sealed result from the database.
      if (bus?.shared && !(await bus.admit(channel, 1, 30_000))) {
        schedule(now() + 30_000, "checking", manual);
        return;
      }
      if (stopped) return;
      report = { state: "checking", lastCheckAt, expiresAt: active && active.notAfter * 1000 };
      lastCheckAt = now();
      const next = await requestFreeLicense(transport, product, Math.floor(now() / 1000), saved.cached);
      if (stopped) return;
      if (!valid(next)) throw new Error("Expired Office license.");
      await check(credentials(next));
      if (stopped) return;
      const stored = await configuration.change(key, "installation", installation, {
        actor: "exchange",
        expectedVersion: saved.version,
        value: JSON.stringify(next),
      });
      await activate(next, stored.version);
      schedule(Math.max(now() + minute, next.refreshAfter * 1000), "ready");
      await bus?.publish(channel, String(stored.version)).catch(() => undefined);
    } catch {
      if (stopped) return;
      // A rejected refresh may be an intentional revocation. Keep the identity and never re-enroll on failure.
      await expire().catch(warn);
      warn();
      const retry = Math.min(60, 2 ** Math.min(failures++, 6)) * minute;
      schedule(now() + retry, "retry", manual);
    }
  }

  function update(manual = false) {
    if (stopped) return Promise.resolve();
    if (running) return running;
    clearTimeout(timer);
    running = attempt(manual).finally(() => {
      running = undefined;
    });
    return running;
  }

  function stop() {
    stopped = true;
    clearTimeout(timer);
    unsubscribe?.();
  }

  return {
    initial: active && credentials(active),
    status: () => (stopped ? undefined : report),
    async refresh() {
      await update(true);
      return stopped ? undefined : report;
    },
    start(onChange: typeof apply) {
      if (stopped) return Promise.resolve();
      apply = onChange;
      unsubscribe = bus?.subscribe(channel, (value) => {
        if (Number(value) > version) void update();
      });
      return update();
    },
    stop,
    async close() {
      stop();
      await running;
    },
  };
}

import { session, sessionScope, useSession } from "@open-workspace/client-core/account";
import { callCapability, CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { DEVICE_SEEN_SECONDS, deviceChanged } from "@open-workspace/copilot-contracts";
import type { DeviceList, DeviceUpdate, DeviceView } from "@open-workspace/copilot-contracts";
import { useEffect, useSyncExternalStore } from "react";
import { obstacle, trouble } from "./device-choice";

/*
 * The programs a person connected on their computers (decision 0152), as the settings, the composer and the
 * conversation show them at once: read once, and again when one of them changed.
 */

interface State {
  list?: DeviceList;
  error: string;
}
const empty: State = { error: "" };
/** Where nobody may use one, or the module is not installed, there is nothing to show and nothing went wrong. */
const none: DeviceList = { devices: [] };
const absent = new Set(["not_found", "forbidden", "not_enabled", "not_configured", "unsupported"]);

let current = empty;
let scope: string | undefined;
let loading: Promise<void> | undefined;
// A list that was asked for before a change was made says how it was before it.
let turn = 0;
const listeners = new Set<() => void>();
const set = (next: State) => {
  current = next;
  for (const listener of listeners) listener();
};
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};
const read = () => current;

export async function loadDevices(force = false): Promise<void> {
  const who = await session(),
    key = sessionScope(who);
  if (key !== scope) {
    scope = key;
    loading = undefined;
    turn++;
    set(empty);
  }
  if (!key || !who?.principal?.workspace || who.principal.workspace.role === "guest")
    return set({ list: none, error: "" });
  if (loading && !force) return loading;
  // What is shown is ahead of the server until the last change was taken. The list is read again then.
  if (changes) return;
  const mine = ++turn;
  const request = callCapability<DeviceList>("copilot.device.list").then(
    (list) => {
      if (mine === turn) set({ list, error: "" });
    },
    (failure: unknown) => {
      if (mine !== turn) return;
      if (failure instanceof CapabilityRefusal && absent.has(failure.code)) return set({ list: none, error: "" });
      loading = undefined;
      set({ list: current.list, error: failure instanceof Error ? failure.message : String(failure) });
    },
  );
  loading = request;
  return request;
}
const refresh = () => void loadDevices(true);

/** `watched` where a computer that went away has to be seen: nothing says so, it is only no longer heard of. */
export function useDevices({ watched = false, off = false }: { watched?: boolean; off?: boolean } = {}): State & {
  main?: DeviceView;
} {
  const who = useSession();
  const key = off ? undefined : sessionScope(who);
  const snapshot = useSyncExternalStore(subscribe, read);
  useEffect(() => {
    if (!off) void loadDevices();
  }, [key, off]);
  useLiveEvents(key ? [deviceChanged] : [], refresh, refresh);
  const view = key && key === scope ? snapshot : empty;
  const main = view.list?.devices.find((device) => device.main);
  const watching = watched && Boolean(view.list?.devices.length);
  useEffect(() => {
    if (!watching) return;
    const look = () => {
      if (!document.hidden) refresh();
    };
    const timer = setInterval(look, DEVICE_SEEN_SECONDS * 1000);
    document.addEventListener("visibilitychange", look);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", look);
    };
  }, [watching]);
  return { ...view, main };
}

/**
 * The connection that answers the person's assistant. A list that cannot be read is a failure and not "none": the
 * organization's model would otherwise answer without anybody having said so.
 */
export async function answeringDevice(refresh = false): Promise<DeviceView | undefined> {
  await loadDevices(refresh || (!current.list && !loading));
  if (!current.list) throw new Error(current.error);
  return current.list.devices.find((device) => device.main);
}

/** Offer the panel for a default or a connected program the person can explicitly pick here. */
export async function ownProgramAnswers(refresh: boolean): Promise<boolean> {
  const device = await answeringDevice(refresh);
  if (device) return trouble(device, current.list?.allowed) !== "refused";
  return current.list?.devices.some((entry) => !obstacle(entry, current.list?.allowed)) ?? false;
}

// Changes go one after the other, so that the last one said is the one that is kept.
let changes = 0;
let queue: Promise<unknown> = Promise.resolve();

/** Shows the change at once, and takes it back where it is refused. */
export function changeDevice(change: Omit<DeviceUpdate, "key">): Promise<void> {
  const before = current;
  const { id, main, folder: _folder, ...rest } = change;
  turn++;
  if (before.list)
    set({
      error: "",
      list: {
        ...before.list,
        devices: before.list.devices.map((device) =>
          device.id === id
            ? { ...device, ...rest, ...(main !== undefined && { main }) }
            : main
              ? { ...device, main: false }
              : device,
        ),
      },
    });
  changes++;
  const work = queue.then(async () => {
    try {
      await callCapability("copilot.device.update", change);
    } catch (failure) {
      if (changes === 1) set(before);
      throw failure;
    } finally {
      changes--;
      void loadDevices(true);
    }
  });
  queue = work.catch(() => {});
  return work;
}

export async function removeDevice(id: string): Promise<void> {
  await callCapability("copilot.device.remove", { id });
  await loadDevices(true);
}

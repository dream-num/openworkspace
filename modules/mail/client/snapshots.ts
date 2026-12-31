import { currentSession, sessionScope } from "@open-workspace/client-core/account";
import { CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import type { MailSummary } from "@open-workspace/mail-contracts";
import type { MailPageAnswer, ThreadAnswer } from "./api";
import { mergeChanges } from "./scope";

type Snapshot = MailPageAnswer | ThreadAnswer;
interface Sealed {
  saved: number;
  iv: Uint8Array<ArrayBuffer>;
  bytes: ArrayBuffer;
}

// Match desktop's idle lifetime. Bound both the number of snapshots and each stored answer.
const LIFETIME = 60 * 24 * 60 * 60 * 1000;
const MAX_BYTES = 2 * 1024 * 1024;
const LIMIT = 100;

// Opening IndexedDB can overlap the mailbox access check. No records are read until it passes.
let connection: Promise<IDBDatabase> | undefined;
export function openSnapshots() {
  if (connection) return connection;
  const pending = new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open("open-workspace-mail", 1);
    request.onupgradeneeded = () => {
      request.result.createObjectStore("keys");
      request.result.createObjectStore("snapshots").createIndex("saved", "saved");
    };
    request.addEventListener("error", () => reject(request.error));
    request.onblocked = () => {
      request.onsuccess = () => request.result.close();
      reject();
    };
    request.onsuccess = () => {
      const db = request.result;
      const close = () => {
        if (connection === pending) connection = undefined;
        db.close();
      };
      db.onversionchange = close;
      db.onclose = close;
      resolve(db);
    };
  });
  connection = pending;
  void pending.catch(() => {
    if (connection === pending) connection = undefined;
  });
  return pending;
}

async function access<T>(mode: IDBTransactionMode, run: (tx: IDBTransaction) => { readonly result: T }) {
  const db = await openSnapshots();
  return new Promise<T>((resolve, reject) => {
    const tx = db.transaction(["keys", "snapshots"], mode);
    const request = run(tx);
    tx.oncomplete = () => resolve(request.result);
    tx.addEventListener("abort", () => reject(tx.error));
  });
}

// The session and the authorized mailbox list must both match before a record can be used.
export function discardMail(owner: string | undefined, bindings?: Set<string>) {
  void access("readwrite", (tx) => {
    const keys = tx.objectStore("keys");
    const store = tx.objectStore("snapshots");
    const names = keys.getAllKeys();
    names.onsuccess = () => {
      for (const key of names.result) {
        if (!Array.isArray(key)) continue;
        if (key[0] === owner && (!bindings || bindings.has(String(key[1])))) continue;
        keys.delete(key);
        store.delete(IDBKeyRange.bound(key, [...key, []]));
      }
    };
    return names;
  }).catch(() => {});
}

async function openKey(scope: string[], current: () => boolean) {
  const existing: CryptoKey | undefined = await access("readonly", (tx) => tx.objectStore("keys").get(scope));
  if (existing) return existing;
  const key = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  // Another tab may have installed the key in the meantime.
  const concurrent: CryptoKey | undefined = await access("readwrite", (tx) => {
    const keys = tx.objectStore("keys");
    const read = keys.get(scope);
    read.onsuccess = () => {
      if (!read.result && current()) keys.put(key, scope);
    };
    return read;
  });
  return concurrent ?? key;
}

function trim(store: IDBObjectStore, now: number) {
  const index = store.index("saved");
  const expired = index.getAllKeys(IDBKeyRange.upperBound(now - LIFETIME));
  expired.onsuccess = () => {
    for (const key of expired.result) store.delete(key);
  };
  const kept = index.getAllKeys(IDBKeyRange.lowerBound(now - LIFETIME, true));
  kept.onsuccess = () => {
    for (const key of kept.result.slice(0, -LIMIT)) store.delete(key);
  };
}

function safe(page: Snapshot, mailbox: string) {
  return (
    page.mailbox === mailbox &&
    page.versions?.length === page.messages.length &&
    page.messages.every((message) => !message.cards?.length)
  );
}

export function mailSnapshots(owner: string, binding: string, mailbox: string) {
  const scope = [owner, binding];
  const current = () => sessionScope(currentSession()) === owner;
  const pending = new Map<string, symbol>();
  let opened: Promise<CryptoKey> | undefined;
  const key = () => (opened ??= openKey(scope, current));

  async function read<T extends Snapshot>(name: string[]): Promise<T | undefined> {
    // A cold browser can take longer to open IndexedDB than to decrypt an entire page.
    // Read the key and ciphertext together so the first visit opens the database only once.
    const { record, storedKey } = await access("readonly", (tx) => {
      const value = tx.objectStore("snapshots").get(name);
      const stored = tx.objectStore("keys").get(scope);
      return {
        get result() {
          return { record: value.result as Sealed | undefined, storedKey: stored.result as CryptoKey | undefined };
        },
      };
    });
    if (!storedKey || !record || !current() || record.saved <= Date.now() - LIFETIME) return;
    opened ??= Promise.resolve(storedKey);
    const additionalData = new TextEncoder().encode(JSON.stringify(name));
    const data = await crypto.subtle.decrypt(
      { name: "AES-GCM", iv: record.iv, additionalData },
      storedKey,
      record.bytes,
    );
    const page = JSON.parse(new TextDecoder().decode(data)) as T;
    if (safe(page, mailbox) && current()) return page;
  }

  async function write(name: string[], page: Snapshot | undefined, active: () => boolean) {
    let record: Sealed | undefined;
    if (page && safe(page, mailbox)) {
      const data = new TextEncoder().encode(JSON.stringify(page));
      if (data.length <= MAX_BYTES) {
        const iv = crypto.getRandomValues(new Uint8Array(12));
        const additionalData = new TextEncoder().encode(JSON.stringify(name));
        const bytes = await crypto.subtle.encrypt({ name: "AES-GCM", iv, additionalData }, await key(), data);
        record = { saved: Date.now(), iv, bytes };
      }
    }
    if (!active()) return;
    await access("readwrite", (tx) => {
      const store = tx.objectStore("snapshots");
      if (!active()) return store.getKey(name);
      if (!record) return store.delete(name);
      const put = store.put(record, name);
      trim(store, record.saved);
      return put;
    });
  }

  async function sync<T extends Snapshot>(
    id: string,
    request: (versions: string[]) => Promise<T>,
    preview: (page: T) => void,
    prepared?: Promise<T | undefined>,
  ): Promise<T> {
    const turn = Symbol();
    pending.set(id, turn);
    const active = () => pending.get(id) === turn && current();
    const name = [...scope, id];
    const persist = (page?: T) => {
      void write(name, page, active)
        .catch(() => {})
        .finally(() => {
          if (pending.get(id) === turn) pending.delete(id);
        });
    };
    // Start a full read if storage stalls, but still show a late preview until the network answers.
    let waiting = true;
    const local = (prepared ?? read<T>(name))
      .catch(() => undefined)
      .then((page) => {
        if (page && waiting && active()) preview(page);
        return page;
      });
    const previous = await Promise.race([local, new Promise<undefined>((resolve) => window.setTimeout(resolve, 500))]);
    try {
      const answer = await request(previous?.versions ?? []);
      const messages = mergeChanges<MailSummary>(previous, answer);
      const page = messages ? ({ ...answer, messages } as T) : await request([]);
      persist(page);
      return page;
    } catch (error) {
      if (error instanceof CapabilityRefusal) persist();
      else {
        if (pending.get(id) === turn) pending.delete(id);
        if (previous && current() && error instanceof TypeError) return { ...previous, local: true };
      }
      throw error;
    } finally {
      waiting = false;
    }
  }
  return {
    sync,
    // Start the first local read during shell startup. The delta must use the same base as the preview.
    prepare(folder: string) {
      const id = `page:${folder}:0`;
      return read<MailPageAnswer>([...scope, id]).catch(() => undefined);
    },
  };
}

import type { MailMessage, MailSummary } from "@open-workspace/mail-contracts";
import type { MailBindingRecord, MailSyncTarget } from "./repository.ts";

type Summary = { message: MailSummary; links?: string };
type Item = { owner: string; expires: number; size: number; content: Buffer };
const mailboxKey = ({ workspace, user, address }: MailSyncTarget) => JSON.stringify([workspace, user, address]);

/** The provider must still verify each ID, version and mutable flags. Never store raw MIME, files or resolved access cards. */
export function recentMail(now: () => number, budget = 64 * 1024 * 1024, perMailbox = 2 * 1024 * 1024) {
  const items = new Map<string, Item>();
  const owners = new Map<string, { size: number; keys: Set<string> }>();
  let size = 0;
  function remove(key: string) {
    const item = items.get(key);
    if (!item) return;
    const group = owners.get(item.owner)!;
    group.size -= item.size;
    size -= item.size;
    group.keys.delete(key);
    if (!group.keys.size) owners.delete(item.owner);
    items.delete(key);
  }
  function clear(target: MailSyncTarget) {
    for (const key of owners.get(mailboxKey(target))?.keys ?? []) remove(key);
  }
  function open(binding: MailBindingRecord, days: number) {
    if (!days || binding.state !== "active" || (binding.kind && binding.kind !== "personal") || !binding.secret) {
      clear(binding);
      return;
    }
    const owner = mailboxKey(binding);
    const prefix = JSON.stringify([owner, binding.provider, binding.secret, days]);
    function get<T>(key: string): T | undefined {
      const item = items.get(key);
      if (!item) return;
      if (item.expires <= now()) {
        remove(key);
        return;
      }
      items.delete(key);
      items.set(key, item);
      const group = owners.get(owner)!;
      group.keys.delete(key);
      group.keys.add(key);
      return JSON.parse(item.content.toString()) as T;
    }
    function put(key: string, at: number, value: Summary | MailMessage) {
      const expires = Math.min(at + days * 86_400_000, now() + 30 * 60_000);
      if (!Number.isFinite(expires) || expires <= now()) return;
      const data = JSON.stringify(value);
      const bytes = Buffer.byteLength(data) + 2 * key.length + 256;
      if (bytes > Math.min(budget, perMailbox, 512 * 1024)) return;
      remove(key);
      while ((owners.get(owner)?.size ?? 0) + bytes > perMailbox)
        remove(owners.get(owner)!.keys.values().next().value!);
      while (size + bytes > budget) remove(items.keys().next().value!);
      const group = owners.get(owner) ?? { size: 0, keys: new Set<string>() };
      group.keys.add(key);
      group.size += bytes;
      owners.set(owner, group);
      size += bytes;
      items.set(key, { owner, size: bytes, expires, content: Buffer.from(data) });
    }
    return {
      populated: () => owners.has(owner),
      summary: (id: string, version?: string) => get<Summary>(prefix + "s" + JSON.stringify([id, version])),
      remember(message: MailSummary, links?: string, version?: string) {
        put(prefix + "s" + JSON.stringify([message.id, version]), message.receivedAt, { message, links });
      },
      body: (id: string, version?: string) => get<MailMessage>(prefix + "b" + JSON.stringify([id, version])),
      opened(message: MailMessage, version?: string) {
        if (!message.draft) put(prefix + "b" + JSON.stringify([message.id, version]), message.receivedAt, message);
      },
    };
  }
  return {
    open,
    clear,
    prune() {
      for (const [key, item] of items) if (item.expires <= now()) remove(key);
    },
    bytes: () => size,
  };
}

export type RecentMailbox = ReturnType<ReturnType<typeof recentMail>["open"]>;

/** Keep provider requests bounded even for long conversations or accounts with many labels. */
export async function mapMail<T, U>(items: T[], read: (item: T) => Promise<U>) {
  const result: U[] = [];
  for (let start = 0; start < items.length; start += 5)
    result.push(...(await Promise.all(items.slice(start, start + 5).map(read))));
  return result;
}

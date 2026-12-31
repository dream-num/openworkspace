import type { MailFolder } from "@open-workspace/mail-contracts";
import type { MailPageAnswer } from "./api";

/*
 * Each mailbox apart (MAIL-023): an answer is kept only by the mailbox that asked for it, and only when no later
 * question of the same kind was asked meanwhile. Switching from support@ to one's own mailbox while support@'s list is
 * on its way drops that list when it comes, so it never shows under the other mailbox.
 */
export function mailboxAnswers() {
  let current: string | undefined;
  let counter = 0;
  const latest = new Map<string, number>();
  return {
    get mailbox() {
      return current;
    },
    switchTo(mailbox: string) {
      current = mailbox;
    },
    /**
     * Asks for the mailbox; answers `{ value }`, or nothing when the answer came too late to be shown. A refusal that
     * came too late is dropped the same way.
     */
    async ask<T>(
      kind: string,
      mailbox: string,
      work: (current: () => boolean) => Promise<T>,
    ): Promise<{ value: T } | undefined> {
      const mine = ++counter;
      latest.set(kind, mine);
      const fresh = () => current === mailbox && latest.get(kind) === mine;
      try {
        const value = await work(fresh);
        return fresh() ? { value } : undefined;
      } catch (error) {
        if (fresh()) throw error;
        return undefined;
      }
    },
  };
}
export type MailboxAnswers = ReturnType<typeof mailboxAnswers>;

interface WindowOf<T> {
  messages: T[];
  versions?: string[];
}

/** Only the server decides membership and order. A mismatched base needs a complete read. */
export function mergeChanges<T>(previous: WindowOf<T> | undefined, answer: WindowOf<T>): T[] | undefined {
  if (!answer.versions) return answer.messages;
  const held = new Map(previous?.versions?.map((version, i) => [version, previous.messages[i]]));
  const messages: T[] = [];
  let next = 0;
  for (const version of answer.versions) {
    const row = held.get(version) ?? answer.messages[next++];
    if (!row) return;
    messages.push(row);
  }
  if (next === answer.messages.length) return messages;
}

// Match the mailbox watch's fallback interval. Switching folders never extends the age of an answer.
const FRESH_MS = 15_000;

/** Only the six standard first pages of the open personal mailbox, including reads still in flight. */
export function folderPages(
  mailbox: string,
  search: (
    mailbox: string,
    query: { folder: MailFolder },
    preview: (page: MailPageAnswer) => void,
  ) => Promise<MailPageAnswer>,
  now = Date.now,
) {
  const pages = new Map<MailFolder, { page: MailPageAnswer; at: number }>();
  const pending = new Map<MailFolder, { result: Promise<MailPageAnswer>; preview?: (page: MailPageAnswer) => void }>();
  return {
    reading(folder: MailFolder) {
      return pending.has(folder);
    },
    shown(folder: MailFolder) {
      return pages.get(folder)?.page;
    },
    read(folder: MailFolder, preview?: (page: MailPageAnswer) => void) {
      const request = pending.get(folder);
      if (request) {
        // The reader may have left and returned before even the local lookup finished.
        request.preview = preview;
        return request.result;
      }
      const kept = pages.get(folder);
      if (kept && now() - kept.at < FRESH_MS) return Promise.resolve(kept.page);
      const result = search(mailbox, { folder }, (page) => {
        const current = pending.get(folder);
        if (current?.result !== result || kept) return;
        pages.set(folder, { page, at: -Infinity });
        current.preview?.(page);
      }).then(
        (page) => {
          if (pending.get(folder)?.result === result) {
            pending.delete(folder);
            // Drive resolves file names and access for the reader on each visit.
            if (page.messages.some((message) => message.cards?.length)) pages.delete(folder);
            else pages.set(folder, { page, at: now() });
          }
          return page;
        },
        (failure) => {
          if (pending.get(folder)?.result === result) {
            pending.delete(folder);
            pages.delete(folder);
          }
          throw failure;
        },
      );
      pending.set(folder, { result, preview });
      return result;
    },
    clear() {
      pending.clear();
      pages.clear();
    },
  };
}

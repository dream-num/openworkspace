import { createHash, randomUUID } from "node:crypto";
import type { ExecutionContext } from "@open-workspace/core/context";
import { isSelfHostedProvider } from "@open-workspace/mail-contracts";
import type { MailConnectKind, MailProvider } from "@open-workspace/mail-contracts";
import type { Notifications } from "@open-workspace/server-core/notifications";
import type { MailAccounts } from "./accounts.ts";
import type { MailRepository, MailSyncTarget } from "./repository.ts";
import { hostAllowed } from "./settings.ts";
import type { MailSettings } from "./settings.ts";

interface Dependencies {
  repository: MailRepository;
  settings: MailSettings;
  accounts: Pick<MailAccounts, "allowed" | "pruneRecent">;
  providers: Record<MailConnectKind, MailProvider>;
  active(workspace: string, user: string): Promise<boolean>;
  notifications?: Pick<Notifications, "notify">;
  now?: () => number;
}

/** Check personal inboxes without keeping a browser, a user session or a connection per account alive. */
export function createInboxWorker({
  repository,
  settings,
  accounts,
  providers,
  active,
  notifications,
  now = Date.now,
}: Dependencies) {
  let stopped = false;
  let pending: Promise<void> | undefined;
  let timer: ReturnType<typeof setInterval> | undefined;

  async function current(store: MailRepository, { workspace, user, address }: MailSyncTarget) {
    const binding = (await store.bindings(workspace, user)).find((entry) => entry.address === address);
    if (
      !binding?.secret ||
      binding.state !== "active" ||
      (binding.kind && binding.kind !== "personal") ||
      isSelfHostedProvider(binding.provider)
    )
      return;
    return { ...binding, provider: binding.provider };
  }

  async function check(target: MailSyncTarget) {
    const { workspace, user, address } = target;
    const context: ExecutionContext = {
      workspace,
      actor: { kind: "person", id: user, name: user },
      channel: "automation",
      scopes: ["read"],
      requestId: randomUUID(),
    };
    const binding = await current(repository, target);
    if (!binding) return;
    const { provider, server } = binding;
    async function permitted() {
      if (stopped || !(await settings.syncPolicy(workspace)).background || !(await active(workspace, user)))
        return false;
      await accounts.allowed(context, provider);
      if (provider !== "imap") return true;
      const hosts = await settings.imapServers(workspace);
      return server && hostAllowed(server.imap.host, hosts) && hostAllowed(server.smtp.host, hosts);
    }
    if (!(await permitted())) return;
    const access = { owner: user, address };
    const prior = await repository.externalSync(workspace, user, address);
    const source = providers[provider];
    const started = now();
    if (prior?.lastSyncedAt !== undefined && source.inboxChanges) {
      const [latest] = await source.inboxChanges(workspace, access, 1, undefined);
      if (latest?.id === prior.cursor) return;
    }

    // A provider may rotate its token on refresh. Keep requests for the same mailbox sequential.
    const page = await source.search(
      workspace,
      access,
      { folder: "inbox", limit: prior?.lastSyncedAt === undefined ? 50 : 10 },
      "background",
    );
    const first = page.messages[0];
    const inbox = await source.inboxCounts?.(workspace, access);
    const previous = prior?.cursor ? page.messages.findIndex((message) => message.id === prior.cursor) : -1;
    // Deleting the newest message exposes an older one. A missing cursor alone is not an arrival.
    // IMAP INTERNALDATE has second precision. A first arrival can appear older than an empty check in that second.
    const wasEmpty = prior?.lastSyncedAt !== undefined && !prior.cursor && prior.inboxTotal === 0;
    const arrived =
      first &&
      (wasEmpty || previous > 0 || (previous < 0 && first.receivedAt > (prior?.lastSyncedAt ?? binding.createdAt)));
    if (!(await permitted())) return;
    await repository.atomically(async (store) => {
      const fresh = await current(store, target);
      const sync = await store.externalSync(workspace, user, address);
      if (
        stopped ||
        !fresh ||
        fresh.secret !== binding.secret ||
        fresh.provider !== provider ||
        sync?.updatedAt !== prior?.updatedAt ||
        sync?.cursor !== prior?.cursor
      )
        return;
      if (arrived) {
        const key = createHash("sha256")
          .update(JSON.stringify([workspace, user, address, first.id]))
          .digest("hex");
        await notifications?.notify(context, {
          app: "mail",
          category: "message",
          key: "mail.inbox:" + key,
          recipients: [user],
          includeActor: true,
          title: { id: "mail.sync.arrival" },
          link: "/#/mail/" + encodeURIComponent(address) + "/inbox",
        });
      }
      await store.putExternalSync({
        ...target,
        provider,
        status: "synced",
        lastSyncedAt: started,
        updatedAt: now(),
        cursor: first?.id,
        inboxTotal: inbox?.total ?? page.total,
        inboxUnread: inbox?.unread ?? page.messages.filter((message) => message.unread).length,
        folderCount: prior?.folderCount ?? 0,
      });
    });
  }

  async function sweep() {
    accounts.pruneRecent();
    let after: MailSyncTarget | undefined;
    while (!stopped) {
      const targets = await repository.syncTargets(after, 32);
      for (let start = 0; start < targets.length && !stopped; start += 3) {
        // A timeout or a revoked grant must not block other inboxes or advance the failed inbox's cursor.
        await Promise.allSettled(targets.slice(start, start + 3).map(check));
      }
      if (targets.length < 32) return;
      after = targets.at(-1);
    }
  }

  function run() {
    return (pending ??= sweep().finally(() => {
      pending = undefined;
    }));
  }
  return {
    run,
    start() {
      timer ??= setInterval(() => void run().catch(() => undefined), 15_000);
      timer.unref();
    },
    async stop() {
      stopped = true;
      clearInterval(timer);
      await pending?.catch(() => undefined);
    },
  };
}

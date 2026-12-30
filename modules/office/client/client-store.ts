import { behindClient } from "@open-workspace/client-core/server";
import { CLIENT_LINE, CLIENT_NAME } from "@open-workspace/core/client-line";
import type { FromClient, ToClient } from "@open-workspace/core/client-line";
import type { IChangeset } from "@univerjs-pro/collaboration";
import { CollaborationStatus, getLocalCacheKey } from "@univerjs-pro/collaboration-client";
import type { CollaborationController, ILocalCacheService, IUnitCacheData } from "@univerjs-pro/collaboration-client";
import { toDisposable } from "@univerjs/core";
import type { IMutationInfo, LocaleService, UniverInstanceType } from "@univerjs/core";
import type { IMessageService } from "@univerjs/ui";
import { EMPTY, switchMap } from "rxjs";

/*
 * Where the desktop client stands between the page and the workspace (decision 0150), the changes that were not sent
 * wait with it, in its one store, in place of the browser's. Only one of the two is ever in use, so nothing is sent
 * twice. What the workspace said goes there too, so that a document opens as it was last seen.
 */

const RETRY = 500;
const pause = (time: number) => new Promise((done) => setTimeout(done, time));

/** The page's own line to the client. It stands from the page's start: by it the client knows that the page is there. */
let line: Promise<WebSocket> | undefined;
let number = 0;
const waits = new Map<number, { good(answer: FromClient): void; bad(error: Error): void }>();

function connect(): Promise<WebSocket> {
  return (line ??= new Promise((good, bad) => {
    const name = new URLSearchParams(window.location.search).get(CLIENT_NAME) ?? "";
    const socket = new WebSocket(
      `${window.location.origin.replace(/^http/, "ws")}${CLIENT_LINE}?${CLIENT_NAME}=${encodeURIComponent(name)}`,
    );
    socket.onopen = () => good(socket);
    socket.onmessage = (event) => {
      const answer = JSON.parse(String(event.data)) as FromClient;
      waits.get(answer.n)?.good(answer);
      waits.delete(answer.n);
    };
    socket.onclose = () => {
      line = undefined;
      const error = new Error("The line to the desktop client ended.");
      bad(error);
      for (const one of waits.values()) one.bad(error);
      waits.clear();
      setTimeout(() => void connect().catch(() => undefined), RETRY);
    };
  }));
}
/** Says something until the client has heard it. Saying it twice does nothing twice. */
async function ask(message: ToClient): Promise<FromClient> {
  for (;;) {
    try {
      const socket = await connect();
      const n = ++number;
      const answer = await new Promise<FromClient>((good, bad) => {
        waits.set(n, { good, bad });
        socket.send(JSON.stringify({ ...message, n }));
      });
      if (answer.ok) return answer;
    } catch {
      /* The line is opened again. */
    }
    await pause(RETRY);
  }
}

/** What is to be written: the last record of each place counts, and what came in one turn goes as one. */
const unsent = new Map<string, IUnitCacheData | null>();
let changes: { unit: string; revision: number; change: object }[] = [];
let writes: Promise<void> | undefined;
function write(): Promise<void> {
  return (writes ??= Promise.resolve()
    .then(async () => {
      while (unsent.size || changes.length) {
        const now = { changes, unsent: [...unsent].map(([slot, record]) => ({ slot, record })) };
        changes = [];
        unsent.clear();
        await ask(now);
      }
    })
    .finally(() => {
      writes = undefined;
    }));
}

/** What of the SDK's services it needs: which version a document has here, and who works in it. */
interface Revisions {
  getCurrentRevOfUnit(unit: string): number;
}
interface People {
  getCurrentUser(): { userID: string } | undefined;
}

export class ClientStore implements ILocalCacheService {
  readonly saveTaskMap = new Map<string, number>();
  private readonly slots = new Map<string, string>();
  private readonly revisions: Revisions;
  private readonly people: People;
  private off = false;

  constructor(revisions: Revisions, people: People) {
    this.revisions = revisions;
    this.people = people;
  }

  /** The client keeps this under the account. What the SDK keeps for a document alone, or for somebody else, is not here. */
  private isOwn(user?: string | null) {
    const self = this.people.getCurrentUser()?.userID;
    return user === undefined || (Boolean(user) && (!self || user === self));
  }
  get isOn() {
    return !this.off;
  }
  private async put(unit: string, record: IUnitCacheData | null) {
    const key = getLocalCacheKey(unit);
    const whose = getLocalCacheKey(unit, this.people.getCurrentUser()?.userID);
    this.saveTaskMap.set(whose, (this.saveTaskMap.get(whose) ?? 0) + 1);
    unsent.set(this.slots.get(key) ?? unit, record);
    try {
      await write();
    } finally {
      const left = (this.saveTaskMap.get(whose) ?? 1) - 1;
      if (left) this.saveTaskMap.set(whose, left);
      else this.saveTaskMap.delete(whose);
    }
  }

  /** Another window may have the document open too. What waits is one page's alone, and this one gets a place of its own. */
  async loadOfflineData(unit: string, user?: string | null) {
    if (this.off || !this.isOwn(user)) return null;
    const { slot, record } = await ask({ take: unit });
    if (slot) this.slots.set(getLocalCacheKey(unit), slot);
    return record as IUnitCacheData | undefined;
  }
  async saveOfflineData(unit: string, data: IUnitCacheData, user?: string | null) {
    if (this.off || !this.isOwn(user)) return false;
    await this.put(unit, data);
    return true;
  }
  async clearOfflineData(unit: string, user?: string | null) {
    if (this.isOwn(user)) await this.put(unit, null);
  }
  updateOfflineData(
    unit: string,
    type: UniverInstanceType,
    awaitingChangeset: IChangeset | null | undefined,
    mutations: IMutationInfo[],
    user?: string | null,
  ) {
    if (this.off || !this.isOwn(user)) return;
    const userId = this.people.getCurrentUser()?.userID;
    void this.put(unit, {
      unitID: unit,
      userId,
      type,
      rev: this.revisions.getCurrentRevOfUnit(unit),
      awaitingChangeset,
      mutations,
    });
  }
  /** What a conflict leaves is a draft on the workspace, which the editor shell keeps (Editor.tsx). */
  async backupOfflineData() {
    /* Nothing more to do. */
  }
  disableLocalCache() {
    this.off = true;
  }
  enableLocalCache() {
    this.off = false;
  }
  async exhaustSavingTask() {
    while (writes) await writes;
  }
}

/** The editor's head says that there is no connection and where the changes are. The SDK would say it at each try. */
export function quietRetries(messages: IMessageService, texts: LocaleService) {
  const show = messages.show.bind(messages);
  messages.show = (message) =>
    ["will-retry", "connection-failed"].some(
      (id) => message.content === texts.t(`collaboration-client-ui.session.${id}`),
    )
      ? toDisposable(() => undefined)
      : show(message);
}

/**
 * Tells the client by a mark that the document can be edited, and hands on what the workspace says of it, unless nothing
 * of it may be kept.
 */
export function tellClient(controller: CollaborationController, unit: string, keeps: boolean) {
  const entity$ = controller.getCollabEntity$(unit);
  entity$.pipe(switchMap((entity) => entity?.status$ ?? EMPTY)).subscribe((status) => {
    // From here on something can be written, and the client never loads this page again by itself.
    if (status !== CollaborationStatus.NOT_COLLAB) document.documentElement.dataset.editor = "open";
    if (!keeps) return;
    if (status !== CollaborationStatus.SYNCED || controller.hasWritePending(unit)) return;
    // What another window left, such as one of two that were open when the computer went down, is sent after this one's.
    void ask({ more: unit }).then(({ more }) => {
      if (more && !controller.hasWritePending(unit)) window.location.reload();
    });
  });
  if (!keeps) return;
  entity$.pipe(switchMap((entity) => entity?.session.event$ ?? EMPTY)).subscribe((event) => {
    const data = ("data" in event ? event.data : undefined) as unknown as
      | (Partial<IChangeset> & { changesets?: Partial<IChangeset>[] })
      | undefined;
    for (const change of data?.changesets ?? [data]) {
      if (change?.revision && change.mutations?.length) changes.push({ unit, revision: change.revision, change });
    }
    if (changes.length) void write();
  });
}

if (behindClient) void connect().catch(() => undefined);

import { currentSession, sessionScope } from "@open-workspace/client-core/account";
import { getLocale } from "@open-workspace/client-core/i18n";
import { liveChannel } from "@open-workspace/client-core/live";
import type { Mailbox, MailFolder, MailStatus } from "@open-workspace/mail-contracts";
import { mailApi, PAGE_SIZE } from "./api";
import type { MailPageAnswer } from "./api";
import { placeOf, selectMailbox } from "./place";
import { mailSnapshots, openSnapshots } from "./snapshots";

// The initial access checks can also answer the shell's availability question. Reopening Mail
// or explicitly refreshing it always asks again.
interface Opening {
  session: ReturnType<typeof currentSession>;
  locale: string;
  hash: string;
  boxes: Promise<Mailbox[]>;
  status: Promise<MailStatus>;
  found?: Mailbox[];
  policy?: MailStatus;
  folder?: MailFolder;
  page?: MailPageAnswer;
  first?: FirstPage;
  used?: boolean;
}
let opening: Opening | undefined;
export const LIVE_TYPES = ["mail.*"];
interface FirstPage {
  folder: MailFolder;
  page: Promise<MailPageAnswer | undefined>;
  search?: Promise<MailPageAnswer>;
  stop?: () => void;
}
const pages = new WeakMap<Mailbox, FirstPage>();

export function preparedPage(box: Mailbox) {
  return pages.get(box);
}

export function takePreparedPage(box: Mailbox, folder: MailFolder) {
  const first = pages.get(box);
  if (!first) return;
  first.stop?.();
  pages.delete(box);
  if (first.folder === folder) return first;
}

// Start listening while the shell loads. On a cold profile the first search can run
// as soon as the server is watching. Keep it only until the mounted page takes over.
async function listenForFirstPage(start: Opening, box: Mailbox, first: FirstPage) {
  const channel = await liveChannel();
  if (forEntry() !== start || start.used || pages.get(box) !== first) return;
  const invalidate = () => {
    first.search = undefined;
  };
  const listen = () => {
    invalidate();
    void first.page.then((local) => {
      if (local || forEntry() !== start || start.used || pages.get(box) !== first) return;
      first.search = mailApi.search(box.address, { folder: first.folder }, 0, PAGE_SIZE, []);
      // The page handles an error if it takes this read. Navigation can also leave it unclaimed.
      void first.search.catch(() => {});
    });
  };
  const stop = channel.listen(
    LIVE_TYPES,
    (event) => {
      if (event.subject === box.address) invalidate();
    },
    listen,
  );
  first.stop = () => {
    stop();
    first.stop = undefined;
  };
}

export function forEntry() {
  if (
    opening &&
    opening.session === currentSession() &&
    opening.hash === location.hash &&
    opening.locale === getLocale()
  )
    return opening;
}

export function takeEntry() {
  const start = forEntry();
  if (!start || start.used) {
    opening = undefined;
    return;
  }
  start.used = true;
  return start;
}

export function prepareMail() {
  const session = currentSession();
  const owner = sessionScope(session);
  if (!owner || !session?.principal || session.servicesOff?.includes("mail")) return;
  const me = session.principal.user.id;
  const start: Opening = {
    session,
    locale: getLocale(),
    hash: location.hash,
    boxes: mailApi.mailboxes(),
    status: mailApi.status(),
  };
  opening = start;
  void openSnapshots();
  const forget = () => {
    start.first?.stop?.();
    if (opening === start) opening = undefined;
    window.removeEventListener("hashchange", forget);
    window.clearTimeout(timer);
  };
  const timer = window.setTimeout(forget, 15_000);
  window.addEventListener("hashchange", forget);
  void start.status.then((status) => {
    start.policy = status;
  }, forget);
  void start.boxes
    .then(async (boxes) => {
      if (forEntry() !== start || start.used) return;
      start.found = boxes;
      const place = placeOf(start.hash.slice(1));
      if (place.message || place.view === "label" || place.view === "search") return;
      const { address } = selectMailbox(place, boxes, me);
      const box = boxes.find((one) => one.address === address);
      if (!box || box.kind !== "personal" || !box.rights.read || box.state === "reconnect" || !box.cacheScope) return;
      const page = mailSnapshots(owner, box.cacheScope, box.address).prepare(place.view);
      const first = { folder: place.view, page };
      start.first = first;
      pages.set(box, first);
      void listenForFirstPage(start, box, first).catch(() => {});
      start.folder = place.view;
      start.page = await page;
    })
    .catch(forget);
  return start.boxes;
}

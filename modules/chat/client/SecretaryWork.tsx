import type { ConversationView } from "@open-workspace/chat-contracts";
import { appById } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { PROGRAM_WORK_LIST, PROGRAM_WORK_LOOK_MS } from "@open-workspace/core/program-work";
import type { ProgramWork } from "@open-workspace/core/program-work";
import {
  createContext,
  Suspense,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { ReactNode, RefObject } from "react";
import { GivenMessages } from "./GivenMessages";
import { holdPlace } from "./timeline-place";

/*
 * What the person's own assistant does because they mentioned it here: itself (decision 0153), or an agent program on
 * their own computer (decision 0152). Only they are given it, so it is kept apart from the timeline. Copilot draws it.
 */

const isGoing = ({ state }: ProgramWork) => state === "running" || state === "waiting";
/** A question and the end are matters of their own, whatever was opened or folded away before them. */
const matter = (work: ProgramWork) => `${work.item} ${work.ask?.id ?? (isGoing(work) ? "" : work.state)}`;

/** Reads the work of one conversation. The place of whoever reads in one of `scrollers` stays while it changes. */
export function useSecretaryWork(view: ConversationView | undefined, scrollers: RefObject<HTMLElement | null>[]) {
  const place = view?.secretary && appById("copilot")?.ProgramWork ? view.id : undefined;
  const [work, setWork] = useState<ProgramWork[]>([]);
  const kept = useRef("[]");
  const asked = useRef(0),
    shown = useRef(0);
  const places = useRef(scrollers);
  const [chosen, setChosen] = useState<Record<string, boolean>>({});
  const restore = useRef<(() => void)[]>([]);
  const hold = useCallback(() => {
    restore.current = places.current.flatMap(({ current }) => {
      if (!current) return [];
      // At the end, also of a thread that fits so far, a question that comes next is in sight with its buttons.
      const atEnd = current.scrollHeight - current.scrollTop - current.clientHeight <= 1;
      return atEnd
        ? () => {
            current.scrollTop = current.scrollHeight;
          }
        : (holdPlace(current) ?? []);
    });
  }, []);
  const show = useCallback(
    (next: ProgramWork[]) => {
      const text = JSON.stringify(next);
      if (text === kept.current) return;
      kept.current = text;
      hold();
      setWork(next);
    },
    [hold],
  );
  useLayoutEffect(() => {
    for (const back of restore.current.splice(0)) back();
  }, [work, chosen]);
  const fold = useCallback(
    (entry: ProgramWork, open: boolean) => {
      hold();
      setChosen((before) => ({ ...before, [matter(entry)]: open }));
    },
    [hold],
  );
  /*
   * A program's window is there from the start, and stays as one line once it is over. The assistant's own is opened
   * from the dots beside its picture and gives its place to the draft. A question or a failure is in sight by itself.
   */
  const opened = useCallback(
    (entry: ProgramWork) => {
      if (entry.deviceName && !isGoing(entry)) return true;
      return chosen[matter(entry)] ?? (!!entry.deviceName || entry.state === "waiting" || entry.state === "failed");
    },
    [chosen],
  );

  const look = useCallback(async () => {
    if (!place) return;
    const turn = ++asked.current;
    // Without a connection the last known stays. Of two answers under way the later question's counts.
    const answer = await callCapability<{ work: ProgramWork[] }>(PROGRAM_WORK_LIST, { app: "chat", place }).catch(
      () => undefined,
    );
    if (!answer || turn < shown.current) return;
    shown.current = turn;
    show(answer.work);
  }, [place, show]);
  useEffect(() => {
    void look();
    return () => {
      shown.current = asked.current + 1;
      show([]);
    };
  }, [look, show]);
  useLiveEvents(
    place ? ["copilot.device.*", "copilot.run.*", "workspace.request.*"] : [],
    () => void look(),
    (reason) => {
      if (reason !== "subscribed") void look();
    },
  );

  const going = work.some(isGoing);
  useEffect(() => {
    if (!going) return;
    let asking = false;
    const again = async () => {
      if (asking || document.visibilityState !== "visible") return;
      asking = true;
      await look();
      asking = false;
    };
    const timer = setInterval(() => void again(), PROGRAM_WORK_LOOK_MS);
    const seen = () => void again();
    document.addEventListener("visibilitychange", seen);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", seen);
    };
  }, [going, look]);
  return useMemo(() => ({ work, look, opened, fold }), [work, look, opened, fold]);
}

const Works = createContext<ReturnType<typeof useSecretaryWork> | undefined>(undefined);
export const SecretaryWorks = ({
  value,
  children,
}: {
  value: ReturnType<typeof useSecretaryWork>;
  children: ReactNode;
}) => <Works.Provider value={value}>{children}</Works.Provider>;

/** What the person's assistant does for one of their messages, whether its window is open, and how to fold it. */
export function useWorkFor(message: string) {
  const works = useContext(Works);
  const work = works?.work.find((entry) => entry.item === message);
  if (!works || !work) return;
  const open = works.opened(work);
  return { work, going: isGoing(work), open, fold: () => works.fold(work, !open) };
}

/** The window under the message that asked, for the person who wrote it. */
export function SecretaryWork({ conversation, message }: { conversation: string; message: string }) {
  const works = useContext(Works);
  const Window = appById("copilot")?.ProgramWork;
  const found = useWorkFor(message);
  const work = found?.open ? found.work : undefined;
  const root = useRef<HTMLDivElement>(null);
  const there = !!work && !!Window;
  // The first window of a visit is drawn once its code is here, after the place was given back. The end stays the end.
  useLayoutEffect(() => {
    const node = root.current,
      scroller = node?.closest(".ch-timeline");
    if (!there || !node || !scroller || node.offsetHeight) return;
    let atEnd = false;
    const measure = () => {
      atEnd = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight <= 1;
    };
    const observer = new ResizeObserver(() => {
      if (!node.offsetHeight) return measure();
      observer.disconnect();
      scroller.removeEventListener("scroll", measure);
      if (atEnd) scroller.scrollTop = scroller.scrollHeight;
    });
    measure();
    observer.observe(node);
    scroller.addEventListener("scroll", measure, { passive: true });
    return () => {
      observer.disconnect();
      scroller.removeEventListener("scroll", measure);
    };
  }, [there]);
  if (!work || !Window) return null;
  return (
    <div ref={root} className="ch-secretary-work">
      <Suspense>
        <Window
          work={work}
          changed={() => void works?.look()}
          given={work.given && <GivenMessages conversation={conversation} ids={work.given} />}
        />
      </Suspense>
    </div>
  );
}

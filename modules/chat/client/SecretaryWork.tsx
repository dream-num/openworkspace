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
import { holdPlace } from "./timeline-place";

/*
 * What an agent program on the person's own computer does because they mentioned their own assistant here (decision
 * 0152). Only they are given it, so it is kept apart from the timeline. Copilot draws it.
 */

/** Reads the work of one conversation. The place of whoever reads in one of `scrollers` stays while it changes. */
export function useSecretaryWork(view: ConversationView | undefined, scrollers: RefObject<HTMLElement | null>[]) {
  const place = view?.secretary && appById("copilot")?.ProgramWork ? view.id : undefined;
  const [work, setWork] = useState<ProgramWork[]>([]);
  const kept = useRef("[]");
  const asked = useRef(0),
    shown = useRef(0);
  const places = useRef(scrollers);
  const restore = useRef<(() => void)[]>([]);
  const show = useCallback((next: ProgramWork[]) => {
    const text = JSON.stringify(next);
    if (text === kept.current) return;
    kept.current = text;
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
    setWork(next);
  }, []);
  useLayoutEffect(() => {
    for (const back of restore.current.splice(0)) back();
  }, [work]);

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
    place ? ["copilot.device.*", "workspace.request.*"] : [],
    () => void look(),
    (reason) => {
      if (reason !== "subscribed") void look();
    },
  );

  const going = work.some(({ state }) => state === "running" || state === "waiting");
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
  return useMemo(() => ({ work, look }), [work, look]);
}

const Works = createContext<ReturnType<typeof useSecretaryWork> | undefined>(undefined);
export const SecretaryWorks = ({
  value,
  children,
}: {
  value: ReturnType<typeof useSecretaryWork>;
  children: ReactNode;
}) => <Works.Provider value={value}>{children}</Works.Provider>;

/** The window under the message that asked, for the person who wrote it. */
export function SecretaryWork({ message }: { message: string }) {
  const works = useContext(Works);
  const Window = appById("copilot")?.ProgramWork;
  const work = works?.work.find((entry) => entry.item === message);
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
        <Window work={work} changed={() => void works?.look()} />
      </Suspense>
    </div>
  );
}

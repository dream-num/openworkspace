import { showAttentionInline } from "@open-workspace/client-core/attention";
import { callCapability, capabilityLabel } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { ensurePanelOpen } from "@open-workspace/client-core/panels";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import {
  Assistant,
  ChevronDown,
  ChevronUp,
  ExternalLink,
  Monitor,
  StopCircle,
} from "@open-workspace/client-core/ui/icons";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { DEVICE_ACT } from "@open-workspace/copilot-contracts";
import type { RunStep } from "@open-workspace/copilot-contracts";
import type { ProgramWork } from "@open-workspace/core/program-work";
import { requestOperations, requestPage } from "@open-workspace/core/request";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useAgent } from "./agent-store";
import { ComputerAsk, computerAct } from "./ComputerAsk";
import { AgentFaceView } from "./face";
import { askEffect, outcomeIcon, stepWords } from "./step-words";
import "./program-work.css";

/*
 * Work that a program on the person's own computer does for them, where they asked for it, as under their message in
 * Chat (decision 0152), and what their assistant prepares there itself (decision 0153). It is their assistant's run seen
 * from outside: what it does now, what it writes, its question and its stop. The rest is in the assistant. The other
 * app says where it stands and reads it again.
 */

/** While it goes on, so many of the last steps are in sight without opening the rest. */
const NEWEST = 2;

const clock = (ms: number) => {
  const seconds = Math.max(0, Math.floor(ms / 1000)),
    hours = Math.floor(seconds / 3600);
  const two = (value: number) => String(value).padStart(2, "0");
  return `${hours ? `${hours}:${two(Math.floor(seconds / 60) % 60)}` : Math.floor(seconds / 60)}:${two(seconds % 60)}`;
};

/** Left out for assistive technology, which would read each second. */
function Worked({ from, until }: { from: number; until?: number }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (until !== undefined) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [until]);
  return (
    <span className="cp-work-time" aria-hidden>
      {" "}
      · {clock((until ?? now) - from)}
    </span>
  );
}

/** The assistant's own face where no program works for it. */
function OwnFace({ name, size }: { name: string; size: number }) {
  const { agent } = useAgent();
  return agent ? (
    <AgentFaceView face={agent.face} seed={agent.id} size={size} label={name} />
  ) : (
    <Assistant size={size} aria-hidden />
  );
}

/** What it writes, as it comes. It follows the end until its reader scrolls back. */
function Written({ text }: { text: string }) {
  const node = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  useLayoutEffect(() => {
    if (node.current && atEnd.current) node.current.scrollTop = node.current.scrollHeight;
  }, [text]);
  return (
    <div
      ref={node}
      className="cp-ask-written"
      // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- A long text scrolls, and the keyboard has to reach it.
      tabIndex={0}
      dir="auto"
      onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
        atEnd.current = scrollHeight - scrollTop - clientHeight <= 1;
      }}
    >
      {text}
    </div>
  );
}

export default function ProgramWorkWindow({
  work,
  changed,
  given,
}: {
  work: ProgramWork;
  changed(): void;
  given?: ReactNode;
}) {
  const t = useT();
  const { name, deviceName, run, session, state, stepCount, written, error, startedAt, endedAt } = work;
  const id = useId();
  const action = usePendingAction();
  // The assistant's own is folded away once it is over. Whoever opens it again looks for what was done.
  const [all, setAll] = useState(!deviceName && (state === "done" || state === "cancelled"));
  const [refused, setRefused] = useState("");
  // What was decided or stopped here is over at once. The next reading says what became of it.
  const [settled, setSettled] = useState<string>();
  const going = state === "running" || state === "waiting";
  const ask = state === "waiting" && work.ask?.id !== settled ? work.ask : undefined;
  // A program also asks before it changes something in the workspace, as a message it would send.
  const inWorkspace = ask?.capability;
  const act = ask && !inWorkspace && deviceName ? computerAct({ ...ask, name, deviceName }) : undefined;
  const asks = t(`copilot.device.act.${act?.kind ?? "other"}`, { name });
  // While the question is in sight here, no card of the notices comes up with the same one.
  const question = useRef<HTMLFieldSetElement>(null);
  const page = ask && requestPage(ask.id);
  useEffect(() => {
    if (!page || !question.current) return;
    let release: (() => void) | undefined;
    const watch = new IntersectionObserver(([entry]) => {
      release?.();
      release = entry.isIntersecting ? showAttentionInline(new Set([page])) : undefined;
    });
    watch.observe(question.current);
    return () => {
      watch.disconnect();
      release?.();
    };
  }, [page]);
  // The step that waits for the answer is the question itself.
  const steps = ask ? work.steps.filter((step) => step.outcome !== "waiting") : work.steps;
  const count = stepCount - (work.steps.length - steps.length);
  const shown = all ? steps : going ? steps.slice(-NEWEST) : [];
  const more = count > (going ? NEWEST : 0);

  const working = (key: string, call: () => Promise<unknown>) =>
    action.click(key, async () => {
      setRefused("");
      try {
        await call();
        // The button that was used goes away with what it answered.
        document.getElementById(id)?.focus({ preventScroll: true });
      } catch (failure) {
        setRefused(errorText(failure));
      }
      changed();
    });
  const decide = (decision: "approve" | "decline" | "hold") =>
    working(decision, async () => {
      if (decision === "hold") await callCapability("copilot.device.hold", { run, ask: ask!.id });
      else await callCapability(requestOperations.decide.id, { id: ask!.id, decision });
      setSettled(ask!.id);
    });
  async function openAssistant() {
    ensurePanelOpen("copilot");
    const { open } = await import("./store");
    await open(session!);
  }

  const words =
    state === "failed" && !run
      ? t("copilot.device.work.unstarted")
      : state === "cancelled"
        ? t("copilot.device.work.cancelled")
        : t(`copilot.step.${state === "waiting" && !ask ? "running" : state}`);
  const toggle = more && (
    <button type="button" className="cp-work-more" aria-expanded={all} onClick={() => setAll(!all)}>
      {t("copilot.device.work.steps", { count })}
      {all ? <ChevronUp size={18} aria-hidden /> : <ChevronDown size={18} aria-hidden />}
    </button>
  );
  const quiet = state === "done" || state === "cancelled";
  // It stands in a list of messages that is read out as they come. Only its state is read out here.
  return (
    <section
      id={id}
      tabIndex={-1}
      className="cp-work"
      data-state={ask ? "waiting" : going ? "running" : state}
      aria-live="off"
      aria-label={deviceName ? t("copilot.device.on", { name, computer: deviceName }) : name}
    >
      <div className="cp-work-head">
        <span className="cp-work-sign" aria-hidden>
          {deviceName ? <Monitor size={18} /> : <OwnFace name={name} size={quiet ? 18 : 28} />}
        </span>
        {/* oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The state can be followed by a paragraph about a failure. Output only permits phrasing content. */}
        <div className="cp-work-who" role="status">
          <strong dir="auto">{deviceName ? `${name} · ${deviceName}` : name}</strong>
          <span className="cp-work-state">
            {words}
            {(run || going) && <Worked from={startedAt} until={going ? undefined : (endedAt ?? startedAt)} />}
          </span>
          {state === "failed" && error && <p>{error}</p>}
        </div>
        {quiet && toggle}
        {going && run && (
          <IconButton
            icon={StopCircle}
            size="sm"
            label={t("copilot.stop")}
            {...working("stop", () => callCapability("copilot.run.cancel", { id: run }))}
          />
        )}
        {session && (
          <IconButton
            icon={ExternalLink}
            size="sm"
            label={t("copilot.device.work.open")}
            onClick={() => void openAssistant()}
          />
        )}
      </div>
      {(!quiet || all || !more) && given}
      {shown.length > 0 && (
        <ol className="cp-work-steps" data-all={all || undefined}>
          {all && count > steps.length && (
            <li className="cp-work-earlier">{t("copilot.device.work.earlier", { count: count - steps.length })}</li>
          )}
          {shown.map((step) => (
            <Step key={step.id} step={step} whole={all} />
          ))}
        </ol>
      )}
      {going && written && <Written text={written} />}
      {ask && (
        <fieldset ref={question} className="ow-group cp-work-ask" aria-label={asks}>
          <strong>{asks}</strong>
          {act ? (
            <ComputerAsk act={act} />
          ) : (
            inWorkspace && (
              <>
                <p>{capabilityLabel(t, inWorkspace)}</p>
                {ask.detail && (
                  // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- A long text scrolls, and the keyboard has to reach it before it is allowed.
                  <div className="cp-ask-written" tabIndex={0} dir="auto">
                    {ask.detail}
                  </div>
                )}
                <p className="cp-ask-effect">
                  {t(askEffect(inWorkspace, ask.effect))}{" "}
                  <a href={ask.link ?? `#/requests/${encodeURIComponent(ask.id)}`}>{t("copilot.ask.open")}</a>
                </p>
              </>
            )
          )}
          <div className="cp-work-actions">
            <Button variant="outlined" {...decide("decline")}>
              {t("copilot.ask.deny")}
            </Button>
            {act?.holds && (
              <Button variant="outlined" {...decide("hold")}>
                {t("copilot.device.act.hold")}
              </Button>
            )}
            <Button variant="filled" {...decide("approve")}>
              {t("copilot.ask.allow")}
            </Button>
          </div>
        </fieldset>
      )}
      {refused && (
        <p className="cp-work-error" role="alert">
          {refused}
        </p>
      )}
      {(!quiet || all) && (
        <div className="cp-work-foot">
          <span>{t("copilot.device.work.onlyYou")}</span>
          {!quiet && toggle}
        </div>
      )}
    </section>
  );
}

function Step({ step, whole }: { step: ProgramWork["steps"][number]; whole: boolean }) {
  const t = useT();
  const outcome = step.outcome as RunStep["outcome"];
  const words = stepWords(t, step);
  return (
    <li data-outcome={outcome}>
      {/* oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The sign is an inline icon, which an img element cannot hold. */}
      <span className="cp-work-outcome" role="img" aria-label={t(`copilot.step.${outcome}`)}>
        {outcomeIcon(outcome)}
      </span>
      {step.capability === DEVICE_ACT ? (
        <code dir="ltr" title={whole ? undefined : words}>
          {words}
        </code>
      ) : (
        <span dir="auto">{words}</span>
      )}
    </li>
  );
}

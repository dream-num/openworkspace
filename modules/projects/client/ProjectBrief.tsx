import { useModelsConfigured } from "@open-workspace/client-core/account";
import { AgentEntryMark } from "@open-workspace/client-core/AgentEntryMark";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { formatWhen } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { ChevronDown, CircleCheck, MessagesSquare, TriangleAlert } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { PROJECT_CAPABILITIES } from "@open-workspace/core/projects";
import type { ProjectDigest, ProjectRecord, ProjectSignal } from "@open-workspace/core/projects";
import { useEffect, useMemo, useRef, useState } from "react";
import { ProjectQuestions } from "./ProjectGraph";
import "./project-brief.css";

const sections = [
  { kind: "risk", Icon: TriangleAlert },
  { kind: "difference", Icon: MessagesSquare },
  { kind: "progress", Icon: CircleCheck },
] as const;

export function useProjectDigest(goal: ProjectRecord) {
  const locale = useLocale();
  const configured = useModelsConfigured();
  const rooms = useMemo(
    () => new Set(goal.bindings.filter((b) => b.resource.type === "chat.conversation").map((b) => b.resource.id)),
    [goal],
  );
  const excerpts = useMemo(
    () =>
      new Set(
        goal.bindings.flatMap((b) => {
          const anchor = b.communication?.anchor;
          return anchor?.kind === "message" ? [anchor.conversation] : [];
        }),
      ),
    [goal],
  );
  const linked = rooms.size > 0 || goal.bindings.some((b) => b.communication);
  const [data, setData] = useState<{ goal: ProjectRecord; digest: ProjectDigest }>();
  const [revision, refresh] = useState(0);
  const [active, setActive] = useState(!document.hidden);
  const lastModel = useRef(0);
  const pendingMessages = useRef<number | undefined>(undefined);
  useEffect(
    () => () => {
      window.clearTimeout(pendingMessages.current);
      pendingMessages.current = undefined;
    },
    [goal.id],
  );
  const digest = data?.goal === goal ? data.digest : undefined;
  const invalidate = () => {
    setData(undefined);
    refresh((value) => value + 1);
  };
  useLiveEvents(
    linked ? ["chat.*", "authorization.access.changed", "office.comment.*", "mail.message.*"] : [],
    (event) => {
      const id = (event.data as { conversation?: string })?.conversation;
      if (event.type.startsWith("chat.") && id && !rooms.has(id) && !excerpts.has(id)) return;
      if (event.type.startsWith("chat.") && event.type.endsWith(".message.created")) {
        if (!id || !rooms.has(id) || pendingMessages.current !== undefined) return;
        // Keep the current digest in view while new posts arrive. Access changes
        // and deletions still clear it immediately, including during a burst.
        pendingMessages.current = window.setTimeout(() => {
          pendingMessages.current = undefined;
          refresh((value) => value + 1);
        }, 900);
        return;
      }
      if (
        (event.type.startsWith("office.") || event.type.startsWith("mail.")) &&
        !goal.bindings.some((b) => b.communication)
      )
        return;
      invalidate();
    },
    (reason) => {
      if (reason !== "subscribed") invalidate();
    },
  );
  useEffect(() => {
    function visibility() {
      setActive(!document.hidden);
      if (document.hidden) {
        setData(undefined);
        lastModel.current = 0;
      }
    }
    document.addEventListener("visibilitychange", visibility);
    return () => document.removeEventListener("visibilitychange", visibility);
  }, []);
  useEffect(() => {
    if (!linked || !active) return;
    const controller = new AbortController();
    const { signal } = controller;
    const read = async (summarize: boolean) => {
      const result = await callCapability<ProjectDigest>(
        PROJECT_CAPABILITIES.digest,
        {
          projectId: goal.id,
          summarize,
        },
        { signal },
      ).catch(() => undefined);
      if (!signal.aborted && (result || !summarize))
        setData({ goal, digest: result ?? { signals: [], partial: true } });
    };
    // Batch bursts of live edits. Plain excerpts are ready first. Never start a
    // background conversation or send a notification just because a message arrived.
    let retry: number | undefined;
    const timer = window.setTimeout(async () => {
      await read(false);
      if (signal.aborted || !configured || !rooms.size) return;
      const summarize = () => {
        lastModel.current = Date.now();
        void read(true);
      };
      const remaining = lastModel.current + 300_000 - Date.now();
      if (remaining > 0) retry = window.setTimeout(summarize, remaining);
      else summarize();
    }, 0);
    return () => {
      controller.abort();
      window.clearTimeout(timer);
      window.clearTimeout(retry);
    };
  }, [goal, revision, linked, active, configured, rooms, locale]);

  return { digest, linked, configured };
}

export function ProjectBrief({ goal }: { goal: ProjectRecord }) {
  const status = useProjectDigest(goal);
  return status.linked ? <BriefSignals goal={goal} status={status} /> : null;
}

export function BriefSignals({
  goal,
  status,
  facts,
  pending,
}: {
  goal: ProjectRecord;
  status: ReturnType<typeof useProjectDigest>;
  facts?: (ProjectSignal & { since?: boolean })[];
  pending?: boolean;
}) {
  const t = useT(),
    locale = useLocale();
  const [expanded, setExpanded] = useState(false);
  const [showDiscussion, setShowDiscussion] = useState(false);
  const { digest, linked, configured } = status;
  const signals: (ProjectSignal & { since?: boolean })[] = [...(facts ?? []), ...(digest?.signals ?? [])];
  const partial = digest?.partial;
  if (!signals.length && !partial) {
    if (pending) return null;
    if (linked && !digest)
      return <LoadingBar placement={facts ? "overlay" : undefined} label={t("projects.summary.loading")} />;
    return facts ? <ProjectQuestions goal={goal} /> : null;
  }
  const groups = sections
    .map((section) => ({ ...section, list: signals.filter((s) => s.kind === section.kind) }))
    .filter((section) => section.list.length);
  const remaining = signals.length - groups.length;
  return (
    <section
      className="pb"
      data-open={!!facts || showDiscussion}
      aria-label={t(facts ? "projects.brief.title" : "projects.brief.discussion")}
    >
      <header>
        <h2>
          {configured && <AgentEntryMark size={22} />}
          {t(facts ? "projects.brief.title" : "projects.brief.discussion")}
        </h2>
        {!facts && (
          <button
            type="button"
            className="pb-toggle"
            aria-label={t("projects.brief.discussion")}
            aria-expanded={showDiscussion}
            onClick={() => setShowDiscussion(!showDiscussion)}
          >
            <ChevronDown size={18} />
          </button>
        )}
        <span>
          {t("projects.brief.private")} · {partial ? t("projects.brief.partial") : t("projects.brief.access")}
        </span>
        <ProjectQuestions goal={goal} />
      </header>
      {!!groups.length && (
        <div className="pb-grid" data-expanded={expanded}>
          {groups.map(({ kind, Icon, list }) => {
            return (
              <div key={kind} className="pb-section" data-kind={kind}>
                <h3>
                  <Icon size={18} />
                  {t(`projects.brief.${kind}`)} {!!list.length && <span>{list.length}</span>}
                </h3>
                {list.slice(0, expanded ? list.length : 1).map((item, index) => (
                  <div key={item.href + index}>
                    <a href={item.href} title={item.text}>
                      <div dir="auto">{item.summary || item.text}</div>
                    </a>
                    <small>
                      {item.summary && <>{t("projects.brief.ai")} · </>}
                      {item.since && <>{t("projects.context.since")} · </>}
                      {item.authorId ? (
                        <>
                          <PersonChip id={item.authorId} name={item.author} picture={item.authorPicture} size={20} />{" "}
                          ·{" "}
                        </>
                      ) : (
                        item.author && <>{item.author} · </>
                      )}
                      {formatWhen(item.at, locale)}
                    </small>
                    {item.evidence && (
                      <details className="pb-evidence">
                        <summary>
                          {t(`projects.brief.${item.evidence.relation}`)} · {t("projects.brief.previous")}
                        </summary>
                        <a dir="auto" href={item.evidence.href}>
                          {item.evidence.text}
                        </a>
                        <small>{formatWhen(item.evidence.at, locale)}</small>
                      </details>
                    )}
                  </div>
                ))}
              </div>
            );
          })}
        </div>
      )}
      {signals.length > 1 && (
        <button
          type="button"
          className="pb-more"
          data-narrow={!remaining}
          aria-expanded={expanded}
          onClick={() => setExpanded(!expanded)}
        >
          {expanded ? (
            t("projects.brief.less")
          ) : (
            <>
              <span>{t("projects.brief.more", { count: remaining })}</span>
              <span>{t("projects.brief.more", { count: signals.length - 1 })}</span>
            </>
          )}
        </button>
      )}
    </section>
  );
}

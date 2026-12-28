import { appById, StaticIdentity } from "@open-workspace/client-core/apps";
import type { AppIdentity } from "@open-workspace/client-core/apps";
import { useT } from "@open-workspace/client-core/i18n";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { TimeZoneId } from "@open-workspace/core/localization";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { TaskRuleActions, taskRuleFor } from "./PersonalTaskRules";
import { TodoDraftReview } from "./TodoDraftReview";
import { todosApi } from "./todos";
import type { RuleProposal, TaskRule, Todo } from "./todos";

const faces = {
  queued: "thinking",
  working: "working",
  in_review: "waiting",
  accepted: "done",
  failed: "blocked",
} as const;

interface AssistantProps {
  todo: Todo;
  zone: TimeZoneId;
  datesEdited: boolean;
  onChange(todo: Todo): void;
  onRuleChanged(): Promise<void>;
  onError(error: unknown): void;
}

export function TaskAssistant(props: AssistantProps) {
  const { todo } = props;
  const rule = taskRuleFor(todo);
  if (!rule && !todo.canDelegate && !todo.agentWork && !todo.ruleChanges?.length) return null;
  const Identity = appById("agent")?.Identity ?? StaticIdentity;
  return <Identity>{(agent) => <AssistantCard {...props} agent={agent} rule={rule} />}</Identity>;
}

function AssistantCard({
  todo,
  zone,
  datesEdited,
  onChange,
  onRuleChanged,
  onError,
  agent,
  rule,
}: AssistantProps & {
  agent?: AppIdentity;
  rule?: TaskRule;
}) {
  const t = useT(),
    heading = useId();
  const [action, setAction] = useState<"suggest" | "draft">();
  const actions = usePendingAction();
  const [proposal, setProposal] = useState<RuleProposal | "failed" | null>();
  const request = useRef<AbortController | null>(null);
  const section = useRef<HTMLElement>(null);
  const work = todo.agentWork;
  useLayoutEffect(() => {
    if (action) section.current?.scrollIntoView({ block: "nearest" });
  }, [action]);

  const active = agent?.active === true;
  const canAsk = active && !!todo.canDelegate && todo.state === "open";
  const canSuggest = active && !!rule && !datesEdited;
  const [suggestionTarget, setSuggestionTarget] = useState([todo.id, todo.version, canSuggest] as const);
  if (suggestionTarget[0] !== todo.id || suggestionTarget[1] !== todo.version || suggestionTarget[2] !== canSuggest) {
    setSuggestionTarget([todo.id, todo.version, canSuggest] as const);
    if (action === "suggest") setAction(undefined);
  }
  useEffect(() => {
    return () => request.current?.abort();
  }, [todo.id, todo.version, canSuggest]);

  function preview(key: "suggest" | "retry") {
    void actions.run(key, async () => {
      setAction("suggest");
      setProposal(undefined);
      const controller = new AbortController();
      request.current = controller;
      try {
        const result = await todosApi.suggest(todo.id, controller.signal);
        if (!controller.signal.aborted) setProposal(result.proposal ?? null);
      } catch {
        if (!controller.signal.aborted) setProposal("failed");
      } finally {
        request.current = null;
      }
    });
  }

  if (!canAsk && !canSuggest && !work && !todo.ruleChanges?.length) return null;
  const Mark = appById("agent")?.Mark;
  return (
    <section className="cal-task-assistant" ref={section} aria-labelledby={heading}>
      <div className="cal-assistant-head">
        <h3 id={heading}>
          {agent && Mark && (
            <span aria-hidden>
              <Mark size={28} state={work ? faces[work.state] : "idle"} />
            </span>
          )}
          <bdi>{agent?.name ?? t("calendar.tasks.assistant")}</bdi>
        </h3>
        {canSuggest && (
          <button
            type="button"
            aria-expanded={action === "suggest"}
            {...actions.button("suggest")}
            onClick={() => (action === "suggest" ? setAction(undefined) : preview("suggest"))}
          >
            {t(rule === "weeklyPlan" ? "calendar.tasks.rulePreview" : "calendar.tasks.meetingPreview")}
          </button>
        )}
        {canAsk && (
          <button
            type="button"
            aria-expanded={action === "draft"}
            disabled={!!actions.pending}
            onClick={() => setAction(action === "draft" ? undefined : "draft")}
          >
            {t("calendar.tasks.draft.prepare")}
          </button>
        )}
      </div>
      <TaskRuleActions
        todo={todo}
        preview={canSuggest && action === "suggest"}
        zone={zone}
        datesEdited={datesEdited}
        proposal={proposal}
        actions={actions}
        onRetry={() => preview("retry")}
        onError={onError}
        onChanged={async () => {
          await onRuleChanged();
          setAction(undefined);
        }}
      />
      {(canAsk || work) && (
        <TodoDraftReview
          todo={todo}
          agent={active ? agent.name : undefined}
          expanded={action === "draft"}
          actions={actions}
          onChange={onChange}
          onError={onError}
          onSubmitted={() => setAction(undefined)}
        />
      )}
    </section>
  );
}

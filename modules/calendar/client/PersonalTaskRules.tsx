import { useT } from "@open-workspace/client-core/i18n";
import { useFormatLocale } from "@open-workspace/client-core/localization";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import type { PendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { TimeZoneId } from "@open-workspace/core/localization";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { appointmentTime } from "./format";
import { todosApi } from "./todos";
import type { RuleProposal, RuleSettings, TaskRule, Todo } from "./todos";

const rules: TaskRule[] = ["weeklyPlan", "organizedMeeting"];
export function PersonalTaskRules() {
  const t = useT(),
    [settings, setSettings] = useState<RuleSettings>(),
    [saving, setSaving] = useState(false),
    [error, setError] = useState<string>();
  useEffect(() => {
    let live = true;
    void todosApi.rules().then(
      (s) => {
        if (live) setSettings(s);
      },
      () => {},
    );
    return () => {
      live = false;
    };
  }, []);
  if (!settings) return null;
  async function toggle(rule: TaskRule, checked: boolean) {
    if (!settings) return;
    setSaving(true);
    setError(undefined);
    try {
      setSettings(
        await todosApi.configureRules(
          checked ? [...settings.enabled, rule] : settings.enabled.filter((x) => x !== rule),
          settings.version,
        ),
      );
    } catch (error) {
      setError(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(false);
    }
  }
  return (
    <details className="cal-list cal-task-rules">
      <summary>{t("calendar.tasks.ruleSettings")}</summary>
      {rules.map((rule) => (
        <label key={rule}>
          <Checkbox
            checked={settings.enabled.includes(rule)}
            disabled={saving || (!settings.allowed.includes(rule) && !settings.enabled.includes(rule))}
            onChange={(e) => void toggle(rule, e.currentTarget.checked)}
          />
          <span>
            {t(`calendar.tasks.rule.${rule}`)}
            {!settings.allowed.includes(rule) && <small> · {t("calendar.tasks.ruleLimited")}</small>}
          </span>
        </label>
      ))}
      {error && <p role="alert">{error}</p>}
    </details>
  );
}

// Leave permission, availability and meeting provenance checks to the suggestion service.
export function taskRuleFor(todo: Todo): TaskRule | undefined {
  if (!todo.due || todo.assignedTo || todo.parent) return;
  if (todo.state === "pending" && todo.source?.type === "minutes.summary" && !todo.sourceChanged)
    return "organizedMeeting";
  if (todo.state === "open" && (!todo.planned || todo.ruleChanges?.some((change) => change.rule === "weeklyPlan")))
    return "weeklyPlan";
}

export function TaskRuleActions({
  todo,
  preview,
  proposal,
  actions,
  zone,
  datesEdited,
  onRetry,
  onError,
  onChanged,
}: {
  todo: Todo;
  preview: boolean;
  proposal: RuleProposal | "failed" | null | undefined;
  actions: PendingAction;
  zone: TimeZoneId;
  datesEdited: boolean;
  onRetry(): void;
  onError(error: unknown): void;
  onChanged(): Promise<void>;
}) {
  const t = useT(),
    locale = useFormatLocale();
  const result = useRef<HTMLOutputElement>(null);
  useLayoutEffect(() => {
    result.current?.scrollIntoView({ block: "nearest" });
  }, [preview, proposal]);

  function perform(key: string, action: () => Promise<unknown>) {
    void actions.run(key, async () => {
      try {
        await action();
        await onChanged();
      } catch (error) {
        onError(error);
      }
    });
  }
  return (
    <>
      {todo.ruleChanges?.map((change) => (
        <div className="cal-rule-action" key={change.rule}>
          <span>{t(`calendar.tasks.ruleBy.${change.rule}`, { agent: change.agent.name })}</span>
          {change.canUndo && !datesEdited && (
            <button
              type="button"
              className="cal-text-button"
              {...actions.button(change.rule)}
              onClick={() => perform(change.rule, () => todosApi.undoRule(todo.id, todo.version, change.rule))}
            >
              {t("calendar.tasks.ruleUndo")}
            </button>
          )}
        </div>
      ))}
      {preview && (
        <output ref={result} className="cal-rule-action">
          {proposal === undefined && (
            <span>{t(todo.state === "pending" ? "calendar.tasks.ruleLoading" : "calendar.tasks.findOpening")}</span>
          )}
          {proposal === null && <span>{t("calendar.tasks.ruleNone")}</span>}
          {proposal === "failed" && <span>{t("calendar.tasks.ruleFailed")}</span>}
          {(proposal === "failed" || actions.pending === "retry") && (
            <button type="button" className="cal-text-button" {...actions.button("retry")} onClick={onRetry}>
              {t("calendar.tasks.ruleRetry")}
            </button>
          )}
          {proposal && proposal !== "failed" && (
            <>
              <span>
                {proposal.start && proposal.end ? (
                  <>
                    {appointmentTime({ start: proposal.start, end: proposal.end }, zone, locale, true)}
                    <small>{t("calendar.tasks.firstOpening")}</small>
                  </>
                ) : (
                  t("calendar.tasks.ruleConfirm")
                )}
              </span>
              <button
                type="button"
                className="cal-tonal"
                {...actions.button("apply")}
                onClick={() => perform("apply", () => todosApi.acceptRule(proposal))}
              >
                {t("calendar.tasks.ruleAccept")}
              </button>
            </>
          )}
        </output>
      )}
    </>
  );
}

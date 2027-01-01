import type { FlowDocument, FlowFunction, FlowStarter } from "@open-workspace/automation-contracts";
import { readFlow, walk } from "@open-workspace/automation-contracts/tree";
import type { Slot } from "@open-workspace/automation-contracts/tree";
import { useT } from "@open-workspace/client-core/i18n";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import { useEffect, useRef, useState } from "react";
import { api } from "./api";
import { CapabilityPicker } from "./CapabilityPicker";
import { controls, starterKind } from "./discovery";
import type { Choice } from "./discovery";
import type { Suggestion } from "./suggestions";
import { variablesForSlot } from "./Variables";

export function AiStepPicker({
  definition,
  slot,
  functions,
  starters,
  choices,
  fallback,
  onChoose,
}: {
  definition: FlowDocument;
  slot: Slot;
  functions: Map<string, FlowFunction>;
  starters: FlowStarter[];
  choices: FlowFunction[];
  fallback: Map<string, Suggestion>;
  onChoose(choice: Choice): void;
}) {
  const t = useT();
  const [goal, setGoal] = useState("");
  const [busy, setBusy] = useState(false);
  const [answer, setAnswer] = useState<Map<string, Suggestion>>();
  const pending = useRef<AbortController | undefined>(undefined);
  useEffect(() => () => pending.current?.abort(), []);

  async function ask() {
    if (busy || !goal.trim()) return;
    const request = new AbortController();
    pending.current = request;
    setBusy(true);
    setAnswer(undefined);
    try {
      // Use the same scope as the field picker. No task names, parameters, filters or stored output leave this page.
      const visible = new Set(
        variablesForSlot(definition, slot, functions, starters, t)
          .filter((item) => item.reference.variable === "context")
          .map((item) => item.reference.path[0]),
      );
      const previous: string[] = [];
      for (const node of walk(readFlow(definition))) {
        if (node.kind === "call" && visible.has(node.name)) previous.push(node.function.split(":")[0]);
      }
      const starter = definition.schedule?.on?.one?.with?.type ?? starterKind(definition);
      const result = await api.suggest({ goal: goal.trim(), starter, previous: previous.slice(-3) }, request.signal);
      if (request.signal.aborted) return;
      const ready = result.suggestions.filter(
        ({ id }) =>
          Object.hasOwn(controls, id) || choices.some((fn) => fn.id === id && fn.availability.state === "ready"),
      );
      setAnswer(new Map(ready.map((item) => [item.id, { reason: item.reason }])));
    } catch {
      if (!request.signal.aborted) setAnswer(new Map());
    } finally {
      if (!request.signal.aborted) setBusy(false);
    }
  }

  return (
    <>
      <form
        className="fl-suggest-form"
        onSubmit={(event) => {
          event.preventDefault();
          void ask();
        }}
      >
        <div className="fl-add-search">
          <input
            ref={focusOnMount}
            aria-label={t("flows.suggest.goal")}
            placeholder={t("flows.suggest.goal")}
            maxLength={500}
            value={goal}
            disabled={busy}
            onChange={(event) => {
              setGoal(event.target.value);
              setAnswer(undefined);
            }}
          />
          <button
            type="submit"
            className="fl-text-button"
            {...pendingButton(busy, !goal.trim(), t("flows.suggest.pending"))}
          >
            {t("flows.suggest.send")}
          </button>
        </div>
        <span className="fl-field-hint">{t("flows.suggest.notice")}</span>
        {answer && !answer.size && <output className="fl-field-hint">{t("flows.suggest.fallback")}</output>}
      </form>
      <CapabilityPicker
        mode={answer?.size ? "results" : "goal"}
        functions={choices}
        suggestions={answer?.size ? answer : fallback}
        onChoose={({ choice }) => {
          if (choice.kind !== "event" && choice.kind !== "webhook") onChoose(choice);
        }}
      />
    </>
  );
}

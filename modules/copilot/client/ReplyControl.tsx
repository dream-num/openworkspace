import { useT } from "@open-workspace/client-core/i18n";
import { Button } from "@open-workspace/client-core/ui/Button";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { answerBlock } from "@open-workspace/copilot-contracts";
import type { AnswerForm } from "@open-workspace/copilot-contracts";
import { createContext, useContext, useState } from "react";
import "./answer-visual.css";

export const InsertReply = createContext<((reply: string) => void) | undefined>(undefined);

export function ReplyChoices({ options }: { options: string[] }) {
  const t = useT();
  const insert = useContext(InsertReply);
  return (
    <div className="cp-choices">
      <span>{t("copilot.answer.choices")}</span>
      <div className="cp-reply-options">
        {options.map((option) => (
          <Button key={option} variant="outlined" disabled={!insert} onClick={() => insert?.(option)}>
            <bdi>{option}</bdi>
          </Button>
        ))}
      </div>
    </div>
  );
}

export function FormView({ view, embedded }: { view: AnswerForm; embedded?: boolean }) {
  const t = useT();
  const insert = useContext(InsertReply);
  const [values, update] = useState(view.fields.map(() => ""));
  const set = (index: number, value: string) => update((previous) => previous.map((v, i) => (i === index ? value : v)));
  return (
    <>
      <strong>{view.title}</strong>
      <div className="cp-fields">
        {view.fields.map((field, i) =>
          field.type === "select" ? (
            <label key={field.label}>
              {field.label}
              <SelectControl value={values[i]} onChange={(e) => set(i, e.target.value)}>
                <option value="">{t("copilot.visual.choose")}</option>
                {field.options?.map((v) => (
                  <option key={v}>{v}</option>
                ))}
              </SelectControl>
            </label>
          ) : (
            <TextField
              key={field.label}
              type={field.type}
              label={field.label}
              value={values[i]}
              autoComplete="off"
              maxLength={300}
              onChange={(e) => set(i, e.target.value)}
            />
          ),
        )}
      </div>
      <small>{t("copilot.visual.local")}</small>
      <Button
        variant={embedded ? "outlined" : "filled"}
        disabled={!insert || values.some((v) => !v.trim())}
        onClick={() => insert?.(view.fields.map((f, i) => f.label + ": " + values[i]).join("\n"))}
      >
        {t("copilot.visual.insert")}
      </Button>
    </>
  );
}

/** Embed the same controls beside a private reply in another app. Only the host can submit it. */
export default function ReplyControl({ source, insert }: { source: string; insert?: (text: string) => void }) {
  const block = answerBlock(source);
  return (
    <InsertReply.Provider value={insert}>
      {block?.kind === "choices" ? (
        <ReplyChoices options={block.options} />
      ) : block?.kind === "visual" && block.view.kind === "form" ? (
        <div className="cp-visual cp-reply-form">
          <FormView view={block.view} embedded />
        </div>
      ) : null}
    </InsertReply.Provider>
  );
}

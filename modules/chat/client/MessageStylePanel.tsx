import { messageStylePresetIds, messageStylePresets } from "@open-workspace/chat-contracts/message-style";
import type {
  MessageStyle,
  MessageStyleChange,
  MessageStyleField,
  MessageStyleView,
} from "@open-workspace/chat-contracts/message-style";
import { useSession } from "@open-workspace/client-core/account";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Check } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { useId, useState } from "react";
import type { ReactNode } from "react";
import { useMessageStyle } from "./message-style";
import { MessageStylePreview } from "./MessageStylePreview";
import "./message-style.css";

/*
 * The panel that sets how messages look (CHAT-175; docs/ui/chat.md, "Message style"). It is one component in Chat's
 * settings, in personal settings and in Admin: a picture of the style, the presets, and the five choices they are made
 * of. A choice holds at once.
 */

/** What a preset looks like, in plain shapes: two messages of someone, one of one's own, and the menu's place. */
function Drawing({ style }: { style: MessageStyle }) {
  const { others, own, side, menu } = style;
  const flat = others === "none" && own === "none";
  const picture = (y: number) => <rect className="picture" x="0" y={y} width="10" height="10" rx={flat ? 2.5 : 5} />;
  const message = (fill: string, x: number, y: number, width: number) =>
    fill === "none" ? (
      <>
        <rect className="text" x={x} y={y + 1.5} width={width} height="3" rx="1.5" />
        <rect className="text" x={x} y={y + 7.5} width={width * 0.6} height="3" rx="1.5" />
      </>
    ) : (
      <rect className={fill} x={x} y={y} width={width} height="12" rx="5" />
    );
  const [menuX, menuY] = menu === "row" ? [76, 13] : menu === "beside" ? [54, 21.5] : [30, 12.5];
  return (
    <svg className="ch-style-drawing" viewBox="0 0 96 48" aria-hidden>
      {picture(1)}
      {message(others, 15, 0, 48)}
      {message(others, 15, 17, 34)}
      {side === "start" ? (
        <>
          {picture(35)}
          {message(own, 15, 34, 40)}
        </>
      ) : (
        message(own, 56, 34, 40)
      )}
      <rect className="menu" x={menuX} y={menuY} width="20" height="7" rx={3.5} />
    </svg>
  );
}

/** A mix that is no preset, for the card of one's own mix while a preset is chosen. */
const someMix: MessageStyle = { others: "neutral", own: "none", side: "end", menu: "above", names: "full" };

function Cards({
  style,
  current,
  disabled,
  onChange,
}: {
  style: MessageStyle;
  current: MessageStyleView["preset"];
  disabled: boolean;
  onChange(preset: MessageStyleView["preset"]): void;
}) {
  const t = useT();
  const group = useId();
  return (
    <div className="ch-style-cards" role="radiogroup" aria-label={t("chat.style.preset")}>
      {[...messageStylePresetIds, "custom" as const].map((preset) => {
        const own = preset === "custom";
        const chosen = current === preset;
        return (
          <label key={preset} className="ch-style-card" data-chosen={chosen || undefined}>
            <input
              type="radio"
              name={group}
              value={preset}
              checked={chosen}
              disabled={disabled}
              aria-describedby={`${group}-${preset}`}
              onChange={() => onChange(preset)}
            />
            <Drawing style={own ? (chosen ? style : someMix) : messageStylePresets[preset]} />
            <span className="ch-style-name">
              {t(`chat.style.${preset}`)}
              {chosen && <Check size={18} aria-hidden />}
            </span>
            <small id={`${group}-${preset}`}>{t(`chat.style.${preset}Hint`)}</small>
          </label>
        );
      })}
    </div>
  );
}

const rows: { [Field in MessageStyleField]: readonly MessageStyle[Field][] } = {
  others: ["neutral", "none"],
  own: ["accent", "neutral", "none"],
  // The side at the start of the line stands first, as on the screen.
  side: ["start", "end"],
  menu: ["above", "row", "beside"],
  names: ["full", "compact"],
};

function Choice<Field extends MessageStyleField>({
  field,
  style,
  disabled,
  hint,
  blocked,
  onChange,
}: {
  field: Field;
  style: MessageStyle;
  disabled: boolean;
  hint?: string;
  blocked?: MessageStyle[Field];
  onChange(change: MessageStyleChange): void;
}) {
  const t = useT();
  const id = useId();
  return (
    <div className="ch-settings-row ch-style-choice">
      <div>
        <span id={id}>{t(`chat.style.${field}`)}</span>
        {hint && <small id={`${id}-hint`}>{hint}</small>}
      </div>
      <div className="ch-segments" role="radiogroup" aria-labelledby={id} aria-describedby={hint && `${id}-hint`}>
        {rows[field].map((value) => (
          <label key={value}>
            <input
              type="radio"
              name={id}
              value={value}
              checked={style[field] === value}
              disabled={disabled || value === blocked}
              onChange={() => onChange({ [field]: value })}
            />
            <span>
              {(field === "own" || field === "others") && (
                <i className="ch-style-swatch" data-fill={value} aria-hidden />
              )}
              {t(`chat.style.${value}`)}
            </span>
          </label>
        ))}
      </div>
    </div>
  );
}

/** The picture, the presets and the five choices. What stands above and below them is the place's own. */
export function MessageStyleChoices({
  view,
  disabled = false,
  onChange,
}: {
  view: Pick<MessageStyleView, "style" | "preset" | "chosen">;
  disabled?: boolean;
  onChange(change: MessageStyleChange): void;
}) {
  const t = useT();
  const { style, preset, chosen } = view;
  // Opening Custom only reveals the current values. A reset or a change from another window takes precedence.
  const [customizing, setCustomizing] = useState<Pick<MessageStyleView, "preset" | "chosen">>();
  if (customizing && (disabled || customizing.preset !== preset || customizing.chosen !== chosen)) {
    setCustomizing(undefined);
  }
  const current = customizing ? "custom" : preset;
  function select(next: MessageStyleView["preset"]) {
    if (next === "custom") {
      setCustomizing({ preset, chosen });
      return;
    }
    setCustomizing(undefined);
    if (next !== preset) onChange({ preset: next });
  }
  const row = { style, disabled, onChange };
  const blocked = style.side === "end";
  return (
    <>
      <MessageStylePreview style={style} />
      <Cards style={style} current={current} disabled={disabled} onChange={select} />
      {current === "custom" && (
        <div className="ch-style-choices">
          <Choice field="others" {...row} />
          <Choice field="own" {...row} />
          <Choice field="side" {...row} />
          <Choice
            field="menu"
            {...row}
            blocked={blocked ? "beside" : undefined}
            hint={t(blocked ? "chat.style.besideNeeds" : "chat.style.menuHint")}
          />
          <Choice field="names" {...row} hint={t(`chat.style.${style.names}Hint`)} />
        </div>
      )}
    </>
  );
}

/** Whose choice something is, with the way to drop it. */
export function StyleSource({
  text,
  action,
  onAction,
}: {
  text: ReactNode;
  action?: { label: string; name?: string };
  onAction?(): void;
}) {
  return (
    <p className="ch-style-source">
      <span>{text}</span>
      {action && (
        <Button size="sm" aria-label={action.name} onClick={onAction}>
          {action.label}
        </Button>
      )}
    </p>
  );
}

/** The caller's own style, in Chat's settings and in personal settings. */
export function OwnMessageStyle() {
  const t = useT();
  const principal = useSession()?.principal;
  const { view, failure, change } = useMessageStyle(principal?.workspace?.id, principal?.user.id);
  const [error, setError] = useState("");
  function choose(next: MessageStyleChange) {
    setError("");
    change?.(next).catch((reason) => setError(errorText(reason)));
  }
  if (!view)
    return failure ? (
      <p className="ch-error" role="alert">
        {errorText(failure)}
      </p>
    ) : (
      <LoadingBar label={t("chat.loading")} />
    );
  return (
    <div className="ch-style" data-testid="chat-style">
      {!view.personal && (
        <p className="ch-style-locked" role="note">
          {t("chat.style.locked")}
          {view.chosen && <> {t("chat.style.kept")}</>}
        </p>
      )}
      {error && (
        <p className="ch-error" role="alert">
          {error}
        </p>
      )}
      <MessageStyleChoices view={view} disabled={!view.personal} onChange={choose} />
      <StyleSource
        text={t("chat.style.from", { level: view.level })}
        action={view.personal && view.chosen ? { label: t("chat.style.reset") } : undefined}
        onAction={() => choose({ reset: true })}
      />
    </div>
  );
}

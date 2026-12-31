import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Monitor } from "@open-workspace/client-core/ui/icons";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { Radio } from "@open-workspace/client-core/ui/Radio";
import type { DeviceList, DeviceView } from "@open-workspace/copilot-contracts";
import { useId, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { choose, chosen, obstacle, trouble } from "./device-choice";
import { useNames } from "./device-names";
import { changeDevice } from "./device-store";

/*
 * The model, effort and speed of the program that answers as the person's assistant, in the composer (decision 0152).
 * Without a default the person can choose a program for this conversation. The composer never changes to the
 * organization's model by itself.
 */

export function ProgramChoices({ list, pick }: { list: DeviceList; pick(id: string): void }) {
  const t = useT();
  return (
    <div className="cp-project-scope cp-answerer-line">
      {list.devices.map((device) => {
        if (obstacle(device, list.allowed)) return null;
        const name = t("copilot.device.on", { name: device.name, computer: device.deviceName });
        return (
          <button key={device.id} type="button" className="cp-link cp-program-pick" onClick={() => pick(device.id)}>
            <Monitor size={16} />
            {t("copilot.device.onceOff", { name })}
          </button>
        );
      })}
    </div>
  );
}

function Choices({ title, pills, children }: { title: string; pills?: boolean; children: ReactNode }) {
  const id = useId();
  return (
    <div
      className={pills ? "cp-answerer-choices cp-answerer-choices-pills" : "cp-answerer-choices"}
      role="radiogroup"
      aria-labelledby={id}
    >
      <span id={id} className="cp-answerer-choices-title">
        {title}
      </span>
      <div>{children}</div>
    </div>
  );
}

/** The icon, the gap after it and the room on both sides of the button, as copilot.css has them. */
const AROUND = 44;

/** The longest of the wordings that fits beside the rest of the composer. No word is cut: where none fits, there are none. */
function useRoom(wordings: string[]) {
  const place = useRef<HTMLDivElement>(null);
  const rule = useRef<HTMLSpanElement>(null);
  const [fits, setFits] = useState(0);
  const said = wordings.join("\n");
  useLayoutEffect(() => {
    if (!place.current || !rule.current) return;
    const measure = () => {
      const room = (place.current?.clientWidth ?? 0) - AROUND;
      const widths = [...(rule.current?.children ?? [])].map((wording) => wording.getBoundingClientRect().width);
      const first = widths.findIndex((width) => width <= room);
      setFits(first < 0 ? widths.length : first);
    };
    measure();
    // Its words change their width too, when the font arrives.
    const watch = new ResizeObserver(measure);
    for (const element of [place.current, ...rule.current.children]) watch.observe(element);
    return () => watch.disconnect();
  }, [said]);
  return {
    place,
    words: wordings.at(fits),
    rule: (
      <span ref={rule} className="cp-answerer-rule" aria-hidden>
        {wordings.map((wording) => (
          <span key={wording}>{wording}</span>
        ))}
      </span>
    ),
  };
}

export function Answerer({ list, main, disabled }: { list: DeviceList; main: DeviceView; disabled: boolean }) {
  const t = useT();
  const names = useNames();
  const group = useId();
  const [error, setError] = useState("");
  const { name, deviceName: computer, models } = main;
  const { model, effort, speed } = chosen(main);
  const fast = model?.speeds?.find((entry) => entry.id === speed);
  const first = model?.name ?? name;
  const words = [first, effort && names.effort(effort), fast && names.speed(fast)].filter(Boolean).join(" · ");
  const room = useRoom([...new Set([words, first])]);
  // The arrow keys go through the choices, so each is shown at once and none waits for the one before it.
  const pick = (next: Parameters<typeof choose>[1]) => {
    setError("");
    changeDevice({ id: main.id, choice: choose(main, next) }).catch((failure: unknown) => setError(errorText(failure)));
  };
  const why = obstacle(main, list.allowed);
  const usable = !trouble(main, list.allowed);
  return (
    <div ref={room.place} className="cp-answerer">
      {room.rule}
      <Popover
        side="top"
        align="end"
        sideOffset={8}
        className="cp-answerer-menu"
        triggerClassName="cp-answerer-button"
        triggerProps={{ disabled }}
        triggerLabel={t("copilot.device.answersWith", { name, words })}
        onOpenChange={() => setError("")}
        trigger={
          <>
            <Monitor size={18} aria-hidden />
            {room.words && <span className="cp-answerer-words">{room.words}</span>}
          </>
        }
      >
        {usable && !model && !models.length && (
          <p className="cp-answerer-note">{t("copilot.device.ownModel", { name })}</p>
        )}
        {usable && models.length > 0 && (
          <Choices title={t("copilot.device.model")}>
            {models.map((entry) => (
              <Radio
                key={entry.id}
                name={group + "model"}
                checked={entry.id === model?.id}
                onChange={() => pick({ model: entry.id })}
                label={entry.name}
              />
            ))}
          </Choices>
        )}
        {usable && !!model?.efforts?.length && (
          <Choices pills title={t("copilot.device.effort")}>
            {model.efforts.map((entry) => (
              <Radio
                key={entry}
                name={group + "effort"}
                checked={entry === effort}
                onChange={() => pick({ effort: entry })}
                label={names.effort(entry)}
              />
            ))}
          </Choices>
        )}
        {usable && !!model?.speeds?.length && (
          <Choices pills title={t("copilot.device.speed")}>
            <Radio
              name={group + "speed"}
              checked={!fast}
              onChange={() => pick({ speed: null })}
              label={t("copilot.device.speed.standard")}
            />
            {model.speeds.map((entry) => (
              <Radio
                key={entry.id}
                name={group + "speed"}
                checked={entry === fast}
                onChange={() => pick({ speed: entry.id })}
                label={names.speed(entry)}
              />
            ))}
          </Choices>
        )}
        {error && (
          <p className="cp-answerer-note" role="alert">
            {error}
          </p>
        )}
        <p className="cp-answerer-foot">
          <span>
            {t("copilot.device.on", { name, computer })}
            {why && ` · ${t(why === "offline" ? "copilot.device.offline" : "copilot.device.notHere")}`}
          </span>
          <a href="#/agent/models">{t("workspace.settings")}</a>
        </p>
      </Popover>
    </div>
  );
}

/** Over the composer, where the program that answers cannot take this message, or another answers it this once. */
export function AnswererLine({
  list,
  main,
  once,
  scoped,
  organizationOff,
  setOnce,
}: {
  list: DeviceList;
  main: DeviceView;
  once: boolean;
  /** The message is about chosen files or sources, which only the organization's model is given. */
  scoped: boolean;
  organizationOff: boolean;
  setOnce(once: boolean): void;
}) {
  const t = useT();
  const { name, deviceName: computer } = main;
  const why = scoped || once ? undefined : obstacle(main, list.allowed);
  if (!scoped && !once && !why) return null;
  return (
    // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The line holds a button beside its words. Output only permits phrasing content.
    <div className="cp-project-scope cp-answerer-line" role="status">
      <span>
        {t(scoped ? "copilot.device.scoped" : once ? "copilot.device.onceOn" : `copilot.device.blocked.${why}`, {
          name,
          computer,
        })}
      </span>
      {organizationOff && <span>{t("copilot.device.noOrganization")}</span>}
      {once && !scoped ? (
        <button type="button" className="cp-link" onClick={() => setOnce(false)}>
          {t("copilot.device.onceOff", { name })}
        </button>
      ) : (
        why &&
        !organizationOff && (
          <button type="button" className="cp-link" onClick={() => setOnce(true)}>
            {t("copilot.device.once")}
          </button>
        )
      )}
    </div>
  );
}

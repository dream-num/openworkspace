import { useT } from "@open-workspace/client-core/i18n";
import { TriangleAlert } from "@open-workspace/client-core/ui/icons";
import { DEVICE_HAND, deviceActs } from "@open-workspace/copilot-contracts";
import type { DeviceActKind } from "@open-workspace/copilot-contracts";
import "./computer-ask.css";

/** What a program on the person's computer asks to do there, or what is to be handed to it, as the input of the question carries it. */
export interface ComputerAct {
  kind: DeviceActKind | typeof DEVICE_HAND;
  title: string;
  detail?: string;
  name: string;
  deviceName: string;
  /** A command outside the program's sandbox: with the network and the person's sign-ins on that computer. */
  outside?: boolean;
  /** A yes may count for the very same command again, as long as the conversation goes on. */
  holds?: boolean;
}

const kinds = [DEVICE_HAND, ...deviceActs] as const;
export function computerAct(input: unknown): ComputerAct | undefined {
  if (!input || typeof input !== "object") return;
  const { kind, title, detail, name, deviceName, outside, holds } = input as Record<string, unknown>;
  if (typeof title !== "string" || typeof name !== "string" || typeof deviceName !== "string") return;
  return {
    kind: kinds.find((entry) => entry === kind) ?? "other",
    title,
    name,
    deviceName,
    ...(typeof detail === "string" && detail && { detail }),
    ...(outside === true && { outside }),
    ...(holds === true && { holds }),
  };
}

const inLine = (words: string) => words.trim().replace(/\s+/g, " ");
/** A command that is too long for a title is the title's own words and the rest of them. It is shown once. */
const beginsWith = (detail: string, title: string) =>
  inLine(detail).startsWith(inLine(title).replace(/\s*\u2026$/, ""));

/**
 * What the card that approves or declines it shows under its title, which says who asks. It names the computer, since the person may be
 * looking at another one, and shows the command or the file as the program wrote it.
 */
export function ComputerAsk({ act }: { act: ComputerAct }) {
  const t = useT();
  const { kind, title, detail, deviceName: computer, outside, holds } = act;
  return (
    <>
      {detail && !beginsWith(detail, title) && (
        <p>{kind === "other" || kind === DEVICE_HAND ? title : <code>{title}</code>}</p>
      )}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- A long command scrolls, and the keyboard has to reach it before it is allowed. */}
      <pre className="cp-ask-command" tabIndex={0}>
        <code>{detail ?? title}</code>
      </pre>
      {outside ? (
        <p className="cp-ask-outside">
          <TriangleAlert size={18} aria-hidden />
          {t("copilot.device.act.outside", { computer })}
        </p>
      ) : (
        <p className="cp-ask-effect">{t("copilot.device.act.where", { computer })}</p>
      )}
      {holds && <p className="cp-ask-effect">{t("copilot.device.act.holds")}</p>}
    </>
  );
}

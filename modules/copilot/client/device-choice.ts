import type { DeviceAllowance, DeviceChoice, DeviceModel, DeviceProblem, DeviceView } from "@open-workspace/copilot-contracts";

/*
 * What the page reads out of a connected program (decision 0149): whether it can answer a message from here, and
 * which model, effort and speed it answers with.
 */

/** Why a connected program does not work now, wherever it is asked from. */
export function trouble(device: DeviceView, allowed: DeviceAllowance | undefined): "refused" | DeviceProblem | undefined {
  return !allowed || device.refused ? "refused" : device.problem;
}

/**
 * Why it cannot answer a message from the page. The page is never the computer the program runs on, even in a browser
 * on that computer, so its person has to have let it be started from elsewhere.
 */
export function obstacle(device: DeviceView, allowed: DeviceAllowance | undefined) {
  const problem = trouble(device, allowed);
  if (problem) return problem;
  if (!allowed?.remote) return "organization";
  if (!device.remote) return "person";
  return device.online ? undefined : "offline";
}
export type Obstacle = NonNullable<ReturnType<typeof obstacle>>;
/** Each of them has a sentence in the catalog. */
export const obstacles = ["refused", "signed_out", "missing", "failed", "organization", "person", "offline"] as const satisfies readonly Obstacle[];

/** The efforts that programs name alike have a word of their own. Any other is shown as the program calls it, with a capital. */
export const knownEfforts = ["none", "minimal", "low", "medium", "high", "xhigh", "max"] as const;

export interface Chosen { model?: DeviceModel; effort?: string; speed?: string }

/** What it answers with: the person's choice where the program still offers it, and otherwise the default it named, if it named one. */
export function chosen({ models, choice }: Pick<DeviceView, "models" | "choice">): Chosen {
  const model = models.find(entry => entry.id === choice.model) ?? models.find(entry => entry.preset);
  if (!model) return {};
  return {
    model,
    effort: model.efforts?.find(entry => entry === choice.effort) ?? model.effort,
    speed: model.speeds?.find(entry => entry.id === choice.speed)?.id,
  };
}

/**
 * The choice after one of its parts was changed, to be saved whole. What the new model does not offer falls away, and
 * what is the program's own default is left out, so that it follows the program when that changes.
 */
export function choose(device: Pick<DeviceView, "models" | "choice">, change: { model?: string; effort?: string; speed?: string | null }): DeviceChoice {
  const { model, effort, speed } = chosen({ models: device.models, choice: { ...device.choice, ...change, speed: change.speed === null ? undefined : change.speed ?? device.choice.speed } });
  if (!model) return {};
  return {
    ...(!model.preset && { model: model.id }),
    ...(effort && effort !== model.effort && { effort }),
    ...(speed && { speed }),
  };
}

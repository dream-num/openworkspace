import { allowsTerminal, heldAgents, keyedAgents, ruledVersion } from "@open-workspace/copilot-contracts";
import type {
  DeviceAgent,
  DeviceAllowance,
  DeviceChoice,
  DeviceModel,
  DeviceProblem,
  DeviceVersionRule,
  DeviceView,
} from "@open-workspace/copilot-contracts";

/*
 * What the page reads out of a connected program (decision 0152): whether it can answer a message from here, and
 * which model, effort and speed it answers with.
 */

/** Why a connected program does not work now, wherever it is asked from. */
export function trouble(
  device: DeviceView,
  allowed: DeviceAllowance | undefined,
): "refused" | "stopped" | "untested" | "no_key" | DeviceProblem | undefined {
  if (!allowed || device.refused) return "refused";
  if (device.stopped) return "stopped";
  if (device.problem === "signed_out" && keyedAgents.includes(device.agent)) return "no_key";
  // A program that cannot even be held to reading in a version nobody tried does not start with it.
  return device.problem === "failed" && device.untested ? "untested" : device.problem;
}

/** What a program may do on its computer, as one choice. Each includes the one before it. */
export const deviceLevels = ["read", "changes", "outside"] as const;
export type DeviceLevel = (typeof deviceLevels)[number];
type Rights = Pick<DeviceView, "changes" | "outside">;
export const levelOf = ({ changes, outside }: Rights): DeviceLevel =>
  outside ? "outside" : changes ? "changes" : "read";
export const rightsOf = (level: DeviceLevel): Rights => ({ changes: level !== "read", outside: level === "outside" });
/** Whether a level is within another. */
export const isWithin = (level: DeviceLevel, most: DeviceLevel) =>
  deviceLevels.indexOf(level) <= deviceLevels.indexOf(most);
/** What to call a level: the last one is the person's own terminal, unless the organization has every step asked for. */
export const levelWord = (
  level: DeviceLevel,
  rule: Parameters<typeof allowsTerminal>[0] | undefined,
): DeviceLevel | "terminal" => (level === "outside" && rule && allowsTerminal(rule) ? "terminal" : level);
/** The levels to choose from. A program that cannot be held to less has one alone. What it has now is always there. */
export function levelsOf({ agent, ...rights }: Rights & Pick<DeviceView, "agent">, allowed: Rights | undefined) {
  const level = levelOf(rights);
  const most = allowed ? levelOf(allowed) : "read";
  return deviceLevels.filter(
    (entry) => entry === level || (isWithin(entry, most) && (entry === "outside" || heldAgents.includes(agent))),
  );
}

/**
 * The administrator's word on one version. What is allowed is its series, as 2.2 for 2.2.5, so that a repair of the
 * program is not one more decision. What is stopped is this version alone: the next may be sound again.
 */
export function ruleVersion(
  rules: readonly DeviceVersionRule[],
  agent: DeviceAgent,
  version: string,
  word: "allow" | "stop",
): DeviceVersionRule[] {
  const isOf = (rule: DeviceVersionRule) => ruledVersion([rule], agent, version) !== undefined;
  if (word === "stop")
    return [...rules.filter((rule) => !(isOf(rule) && rule.version === version)), { agent, version, allow: false }];
  return [
    ...rules.filter((rule) => !isOf(rule)),
    { agent, version: /^\d+\.\d+/.exec(version)?.[0] ?? version, allow: true },
  ];
}
/** Takes back what decides over this version now. A version that was stopped goes by what was said of its series again. */
export function unruleVersion(
  rules: readonly DeviceVersionRule[],
  agent: DeviceAgent,
  version: string,
): DeviceVersionRule[] {
  const now = ruledVersion(rules, agent, version);
  const longest = Math.max(
    ...rules.filter((rule) => ruledVersion([rule], agent, version) !== undefined).map((rule) => rule.version.length),
  );
  return rules.filter(
    (rule) =>
      !(
        rule.agent === agent &&
        rule.allow === now &&
        rule.version.length === longest &&
        ruledVersion([rule], agent, version) !== undefined
      ),
  );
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
export const obstacles = [
  "refused",
  "stopped",
  "untested",
  "signed_out",
  "no_key",
  "missing",
  "failed",
  "organization",
  "person",
  "offline",
] as const satisfies readonly Obstacle[];

/** The efforts that programs name alike have a word of their own. Any other is shown as the program calls it, with a capital. */
export const knownEfforts = ["none", "minimal", "low", "medium", "high", "xhigh", "max"] as const;

export interface Chosen {
  model?: DeviceModel;
  effort?: string;
  speed?: string;
}

/** What it answers with: the person's choice where the program still offers it, and otherwise the default it named, if it named one. */
export function chosen({ models, choice }: Pick<DeviceView, "models" | "choice">): Chosen {
  const model = models.find((entry) => entry.id === choice.model) ?? models.find((entry) => entry.preset);
  if (!model) return {};
  return {
    model,
    effort: model.efforts?.find((entry) => entry === choice.effort) ?? model.effort,
    speed: model.speeds?.find((entry) => entry.id === choice.speed)?.id,
  };
}

/**
 * The choice after one of its parts was changed, to be saved whole. What the new model does not offer falls away, and
 * what is the program's own default is left out, so that it follows the program when that changes.
 */
export function choose(
  device: Pick<DeviceView, "models" | "choice">,
  change: { model?: string; effort?: string; speed?: string | null },
): DeviceChoice {
  const { model, effort, speed } = chosen({
    models: device.models,
    choice: {
      ...device.choice,
      ...change,
      speed: change.speed === null ? undefined : (change.speed ?? device.choice.speed),
    },
  });
  if (!model) return {};
  return {
    ...(!model.preset && { model: model.id }),
    ...(effort && effort !== model.effort && { effort }),
    ...(speed && { speed }),
  };
}

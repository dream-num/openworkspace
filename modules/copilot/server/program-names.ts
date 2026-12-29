import type { DeviceAgent } from "@open-workspace/copilot-contracts";

/** What people call a program besides its name. */
const called: Record<DeviceAgent, string[]> = {
  codex: ["codex"],
  claude: ["claude"],
  antigravity: ["antigravity", "anti"],
  gemini: ["gemini"],
  // "Copilot" alone may be this workspace's own.
  copilot: ["github copilot", "copilot cli"],
  cursor: ["cursor"],
  opencode: ["opencode", "open code"],
  qwen: ["qwen"],
  kimi: ["kimi"],
  codebuddy: ["codebuddy"],
  grok: ["grok"],
  goose: ["goose"],
  droid: ["droid"],
  kiro: ["kiro"],
  kilo: ["kilo", "kilocode"],
  deepseek: ["deepseek", "dsh"],
};
const ownComputer =
  /\bmy (?:own )?(?:computer|mac|macbook|pc|laptop)\b|\u6211\u7684\u7535\u8111|\u6211\u7684\u96fb\u8166|\u672c\u673a|\u672c\u6a5f/iu;
/** Where the words name it, or -1. A Latin name stands by itself, also right beside Chinese. */
function at(words: string, name: string): number {
  const plain = name.toLowerCase().replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return words.search(new RegExp(`(?<![a-z0-9_])${plain}(?![a-z0-9_])`, "u"));
}
interface Named {
  agent: DeviceAgent;
  deviceName: string;
}
/** The program that a person's words speak of: by its name, then by its computer's. Of several, the first in the words, and with the same name the first in the list. */
export function programIn<Program extends Named>(prompt: string, programs: readonly Program[]): Program | undefined {
  const words = prompt.toLowerCase();
  const by = (names: (program: Program) => string[]) =>
    programs
      .map((program) => ({
        program,
        place: Math.min(
          ...names(program)
            .map((name) => at(words, name))
            .map((place) => (place < 0 ? Infinity : place)),
        ),
      }))
      .filter((entry) => entry.place < Infinity)
      .sort((left, right) => left.place - right.place)
      .map((entry) => entry.program);
  const there = by((program) => [program.deviceName]);
  const those = by((program) => called[program.agent]);
  return (
    those.find((program) => there.includes(program)) ??
    those[0] ??
    there[0] ??
    (ownComputer.test(prompt) ? programs[0] : undefined)
  );
}

/** The program an assistant means: by its id, or by what it calls it instead, which models often do. The first one where it says nothing. */
export const programMeant = <Program extends Named & { id: string }>(
  said: string | undefined,
  programs: readonly Program[],
): Program | undefined =>
  said === undefined ? programs[0] : (programs.find(({ id }) => id === said) ?? programIn(said, programs));

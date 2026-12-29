import { useT } from "@open-workspace/client-core/i18n";
import { knownEfforts } from "./device-choice";

/** What the efforts and speeds of a program are called: the ones that programs share in the person's language. */
export function useNames() {
  const t = useT();
  return {
    effort: (id: string) =>
      knownEfforts.some((known) => known === id)
        ? t(`copilot.device.effort.${id}`)
        : id.charAt(0).toUpperCase() + id.slice(1),
    speed: ({ id, name }: { id: string; name: string }) =>
      id === "fast" || name.toLowerCase() === "fast" ? t("copilot.device.speed.fast") : name,
  };
}

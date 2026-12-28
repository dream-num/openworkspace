import { moduleMessages } from "@open-workspace/server-core/localization";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";
import type { MigrationFinding } from "./repository.ts";

export const regionMessages = moduleMessages(
  english,
  { "zh-CN": chinese },
  (locale) => import(`./locales/${locale}.ts`),
);

export type RegionTranslator = Awaited<ReturnType<typeof regionMessages>>;

/** Older plans and external transports supply only their original diagnostic. */
export function findingMessage({ message, display }: MigrationFinding, t: RegionTranslator) {
  return display && Object.hasOwn(english, display.key) ? t(display.key, display.params) : message;
}

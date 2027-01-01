import { registerMessages } from "@open-workspace/client-core/i18n";
import { lazy } from "react";

registerMessages(
  "calendar",
  { "en-US": () => import("./messages"), "zh-CN": () => import("./messages.zh-CN") },
  (locale) => import(`./locales/${locale}.ts`),
);

export const CalendarPage = lazy(() => import("./Calendar"));

import { useLocale } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { calendarDays } from "@open-workspace/intl/time";

/** Writes a plain day such as `2027-01-04` as its reader writes dates. The year is left out while it is this one. */
export function useDay() {
  const locale = useLocale();
  const days = calendarDays(displayTimeZone());
  return (day: string) =>
    displayDate(days.start(day), locale, {
      month: "short",
      day: "numeric",
      ...(!day.startsWith(`${days.year}-`) && { year: "numeric" }),
    });
}

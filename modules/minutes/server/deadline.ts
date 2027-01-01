import type { SummaryItem, TranscriptSegment } from "@open-workspace/core/call-artifacts";
import { addDays, dateOf, instant, isPlainDate } from "@open-workspace/intl/time";
import type { ITimeService } from "@open-workspace/intl/time";
import type { RecordingClock } from "@open-workspace/server-core/call-permissions";

export function meetingDay(clock: RecordingClock | undefined, time: ITimeService) {
  if (!clock) return undefined;
  return dateOf(time.toLocal(instant(clock.startedAt), clock.timeZone));
}

/** Only read a deadline phrase that belongs to an actual cited passage. Unknown expressions remain quotations. */
export function suggestedDeadline(
  quote: { phrase: string; segmentId: string },
  cited: TranscriptSegment[],
  day: ReturnType<typeof meetingDay>,
  fallbackLocale: string,
): SummaryItem["suggestedDue"] {
  const source = cited.find((segment) => segment.segmentId === quote.segmentId);
  const phrase = quote.phrase.trim();
  if (!source || !phrase || !source.text.includes(phrase)) return undefined;
  const result = { phrase, segmentId: source.segmentId };
  if (isPlainDate(result.phrase)) return { ...result, date: result.phrase };
  if (!day) return result;
  let locale = fallbackLocale;
  try {
    locale = Intl.DateTimeFormat.supportedLocalesOf(source.language)[0] ?? fallbackLocale;
  } catch {
    /* An unrecognized provider language leaves the task's localization in effect. */
  }
  const match = phrase.toLocaleLowerCase(locale);
  const relative = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  for (const offset of [0, 1, 2]) {
    if (match === relative.format(offset, "day").toLocaleLowerCase(locale))
      return { ...result, date: addDays(day, offset) };
  }
  // An explicit English "by Friday" includes today. "Next Friday" without a convention stays a quotation.
  if (locale.toLowerCase().startsWith("en") && match.startsWith("by ")) {
    const weekday = new Intl.DateTimeFormat(locale, { weekday: "long", timeZone: "UTC" });
    for (let offset = 0; offset < 7; offset++) {
      const date = addDays(day, offset);
      if (match === "by " + weekday.format(Date.parse(date + "T12:00:00Z")).toLocaleLowerCase(locale))
        return { ...result, date };
    }
  }
  if (locale.toLowerCase().startsWith("zh")) {
    const named = match.replace(/^\u5728/u, "").replace(/(?:\u4e4b\u524d|\u4ee5\u524d|\u524d)$/u, "");
    // Keep the exact quotation for the clock time. Tasks use only an unambiguous calendar day.
    const datePart = named.replace(
      /(?:\u4e0a\u5348|\u4e0b\u5348|\u665a\u4e0a|\u4e2d\u5348|\u4e0b\u73ed|\u65e9\u4e0a)(?:[\d\u4e00\u4e8c\u4e09\u56db\u4e94\u516d\u4e03\u516b\u4e5d\u5341\u4e24]+\u70b9(?:\u534a|[\u96f6\u4e00\u4e8c\u4e09\u56db\u4e94\u516d\u4e03\u516b\u4e5d\u5341\d]+\u5206)?)?$/u,
      "",
    );
    const absolute = /^(?:(\d{4})\u5e74)?(\d{1,2})\u6708(\d{1,2})[\u65e5\u53f7]$/u.exec(datePart);
    if (absolute) {
      const [, year, month, date] = absolute;
      const value = (year ?? day.slice(0, 4)) + "-" + month.padStart(2, "0") + "-" + date.padStart(2, "0");
      if (isPlainDate(value) && (year || (value >= day && value <= addDays(day, 180))))
        return { ...result, date: value };
      return result;
    }
    for (const offset of [0, 1, 2]) {
      if (datePart === relative.format(offset, "day")) return { ...result, date: addDays(day, offset) };
    }
    const forms = (["short", "long"] as const).map(
      (weekday) => new Intl.DateTimeFormat(locale, { weekday, timeZone: "UTC" }),
    );
    for (let offset = 0; offset < 7; offset++) {
      const date = addDays(day, offset);
      if (forms.some((format) => format.format(Date.parse(date + "T12:00:00Z")) === datePart))
        return { ...result, date };
    }
  }
  return result;
}

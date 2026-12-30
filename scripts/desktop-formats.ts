import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { interfaceLanguages } from "../platform/core/src/localization.ts";

/*
 * Writes how each language of the workspace writes dates, times and numbers into `apps/desktop/ui/formats.json`, for
 * the desktop client, which has no `Intl`. They are taken from the `Intl` that the page formats with, as patterns whose
 * parts the client fills in (`apps/desktop/ui/src/formats.rs`). Run it with Node 24 when a language is added:
 *
 *   node scripts/desktop-formats.ts && pnpm format apps/desktop/ui/formats.json apps/desktop/ui/tests/formats.json
 *
 * Every pattern is tried here on each month and each day of the week before it is written. `ui/tests/formats.json` has
 * examples in the words of `Intl` itself, which the client's test holds its own to.
 */

const tags = [...interfaceLanguages.map(({ tag }) => tag), "en-GB"];
type Options = Intl.DateTimeFormatOptions;
/** The currencies with a sign that differs from language to language. Any other is written by its code, as this one. */
const currencies = ["USD", "CNY", "EUR", "GBP", "JPY", "HKD", "TWD", "KRW", "INR", "AUD", "CAD", "VND"];
const plainCurrency = "CHF";

const dates: Record<string, Options> = {
  yMMMd: { year: "numeric", month: "short", day: "numeric" },
  MMMd: { month: "short", day: "numeric" },
  yMMMMd: { year: "numeric", month: "long", day: "numeric" },
  MMMMd: { month: "long", day: "numeric" },
  yMMMMEEEEd: { year: "numeric", month: "long", day: "numeric", weekday: "long" },
  MMMMEEEEd: { month: "long", day: "numeric", weekday: "long" },
  yMMMEd: { year: "numeric", month: "short", day: "numeric", weekday: "short" },
  MMMEd: { month: "short", day: "numeric", weekday: "short" },
  yMMMM: { year: "numeric", month: "long" },
  yMMM: { year: "numeric", month: "short" },
  MMMM: { month: "long" },
  MMM: { month: "short" },
  yMd: { year: "numeric", month: "numeric", day: "numeric" },
  Md: { month: "numeric", day: "numeric" },
};
const times: Record<string, Options> = {
  hm: { hour: "numeric", minute: "2-digit", hour12: true },
  hms: { hour: "numeric", minute: "2-digit", second: "2-digit", hour12: true },
  h: { hour: "numeric", hour12: true },
};

/** The dates a pattern is tried on: every month, days of one and of two figures, every day of the week. */
const tried = Array.from({ length: 12 }, (_, month) =>
  [3, 9, 14, 15, 16, 17, 18, 25].map((day) => new Date(Date.UTC(2026, month, day, 9, 5, 7))),
).flat();
const figures = (locale: string) =>
  [...Array(10).keys()].map((digit) => new Intl.NumberFormat(locale, { useGrouping: false }).format(digit));
/** `format` writes a plain space before AM where `formatToParts` has a narrow one. */
const spaced = (text: string) => text.replaceAll("\u202f", " ");
const latin = (text: string, digits: string[]) =>
  digits.reduce((out, digit, at) => out.replaceAll(digit, `${at}`), text);

function language(tag: string) {
  const digits = figures(tag);
  const format = (options: Options) => new Intl.DateTimeFormat(tag, { timeZone: "UTC", ...options });
  const part = (options: Options, date: Date, type: string) =>
    format(options)
      .formatToParts(date)
      .find((part) => part.type === type)?.value ?? "";
  const { calendar } = format({}).resolvedOptions();
  // The first day of each month of the language's own calendar.
  const field = (date: Date) => Number(latin(part({ month: "numeric" }, date, "month"), digits));
  const months: Date[] = [];
  for (let day = Date.UTC(2026, 0, 1); months.filter(Boolean).length < 12; day += 86_400_000) {
    const date = new Date(day);
    months[field(date) - 1] ??= date;
  }
  const week = [...Array(7).keys()].map((day) => new Date(Date.UTC(2024, 0, 1 + day)));
  const names = {
    MMMM: months.map((date) => part(dates.MMMMd, date, "month")),
    LLLL: months.map((date) => part(dates.MMMM, date, "month")),
    MMM: months.map((date) => part(dates.MMMd, date, "month")),
    LLL: months.map((date) => part(dates.MMM, date, "month")),
    EEEE: week.map((date) => part(dates.MMMMEEEEd, date, "weekday")),
    cccc: week.map((date) => part({ weekday: "long" }, date, "weekday")),
    EEE: week.map((date) => part(dates.MMMEd, date, "weekday")),
    ccc: week.map((date) => part({ weekday: "short" }, date, "weekday")),
    ccccc: week.map((date) => part({ weekday: "narrow" }, date, "weekday")),
    a: [9, 21].map((hour) => spaced(part(times.hm, new Date(Date.UTC(2026, 0, 1, hour)), "dayPeriod"))),
  };
  type Names = keyof typeof names;
  const numbers = (date: Date) => {
    const numeric = { year: "numeric", month: "numeric", day: "numeric" } as const;
    const [y, M, d] = (["year", "month", "day"] as const).map((type) =>
      Number(latin(part(numeric, date, type), digits)),
    );
    return { y, M, d, h: date.getUTCHours() % 12 || 12, mm: date.getUTCMinutes(), ss: date.getUTCSeconds() };
  };
  const own = (value: number, width: number) =>
    String(value)
      .padStart(width, "0")
      .replace(/\d/g, (digit) => digits[Number(digit)]);
  const fill = (pattern: string, date: Date) => {
    const { y, M, d, h, mm, ss } = numbers(date);
    const day = (date.getUTCDay() + 6) % 7;
    return pattern.replace(/\{(\w+)\}/g, (_, name: string) => {
      if (name === "a") return names.a[date.getUTCHours() < 12 ? 0 : 1];
      if (name in names) return names[name as Names][/^[Ec]/.test(name) ? day : M - 1];
      const value = { y, M, d, h, m: mm, s: ss }[name[0]] as number;
      return own(value, name.length);
    });
  };
  const pattern = (options: Options, date: Date) => {
    const { M } = numbers(date);
    return format(options)
      .formatToParts(date)
      .map(({ type, value }) => {
        if (type === "year") return "{y}";
        if (type === "day") return value.length > 1 && latin(value, digits).startsWith("0") ? "{dd}" : "{d}";
        if (type === "hour") return "{h}";
        if (type === "minute") return "{mm}";
        if (type === "second") return "{ss}";
        if (type === "dayPeriod") return "{a}";
        if (type === "weekday") return value === names.EEEE[(date.getUTCDay() + 6) % 7] ? "{EEEE}" : "{EEE}";
        if (type === "month") {
          const known = (["MMMM", "LLLL", "MMM", "LLL"] as const).filter((form) => names[form][M - 1] === value);
          const wide = options.month === "long" ? ["MMMM", "LLLL"] : ["MMM", "LLL"];
          const best = known.find((form) => wide.includes(form)) ?? known[0];
          return best ? `{${best}}` : latin(value, digits).startsWith("0") ? "{MM}" : "{M}";
        }
        return spaced(value);
      })
      .join("");
  };
  /** The pattern that writes every date as `Intl` does. */
  const found = (name: string, options: Options) => {
    const candidates = new Set(tried.map((date) => pattern(options, date)));
    const good = [...candidates].find((one) =>
      tried.every((date) => fill(one, date) === spaced(format(options).format(date))),
    );
    if (good) return good;
    const near = [...candidates][0];
    const wrong = tried.find((date) => fill(near, date) !== spaced(format(options).format(date)))!;
    throw new Error(`${tag} ${name}: ${near} writes ${fill(near, wrong)}, not ${format(options).format(wrong)}`);
  };
  const number = new Intl.NumberFormat(tag).formatToParts(-1234567.5);
  const said = (type: string) => number.find((part) => part.type === type)?.value ?? "";
  // A date and a time beside each other: what stands between them, and which comes first.
  const medium = spaced(format({ dateStyle: "medium" }).format(tried[0]));
  const clock = spaced(format({ timeStyle: "short" }).format(tried[0]));
  const both = spaced(format({ dateStyle: "medium", timeStyle: "short" }).format(tried[0]));
  const beside = both.replace(medium, "{date}").replace(clock, "{time}");
  if (!/^\{(date|time)\}\D+\{(date|time)\}$/.test(beside))
    throw new Error(`${tag}: ${both} is no ${medium} and ${clock}`);
  // An amount of money and one that is owed, around the figures.
  const money = (currency: string) =>
    [1, -1].map((amount) =>
      new Intl.NumberFormat(tag, { style: "currency", currency, maximumFractionDigits: 0 })
        .formatToParts(amount)
        .map(({ type, value }) => (type === "integer" ? "{n}" : value))
        .join(""),
    );
  const other = money(plainCurrency);
  if (!other.every((one) => one.includes(plainCurrency))) throw new Error(`${tag} has a sign for ${plainCurrency}`);
  // How things are named one after the other: what stands between two, and in more of them between the last two.
  const named = (names: string[]) =>
    new Intl.ListFormat(tag, { type: "conjunction" })
      .formatToParts(names)
      .filter(({ type }) => type === "literal")
      .map(({ value }) => value);
  const [between, between2, last] = named(["A", "B", "C", "D"]);
  if (between !== between2) throw new Error(`${tag} begins a list another way`);
  const locale = new Intl.Locale(tag) as Intl.Locale & { getWeekInfo?(): { firstDay: number } };
  return {
    tag,
    calendar,
    digits: digits.join(""),
    group: said("group"),
    point: said("decimal"),
    // With the mark of the direction that stands before it in Arabic and Persian.
    minus: new Intl.NumberFormat(tag).format(-1).replace(new Intl.NumberFormat(tag).format(1), ""),
    apart: new Intl.NumberFormat(tag).format(1234).length > 4 ? 4 : 5,
    twelve: format({ hour: "numeric" }).resolvedOptions().hour12 === true,
    first: locale.getWeekInfo?.().firstDay ?? 1,
    beside,
    colon: part({ hour: "numeric", minute: "2-digit", hour12: false }, tried[0], "literal"),
    list: { between, last, pair: named(["A", "B"])[0] },
    money: Object.fromEntries([
      ...currencies.map((currency) => [currency, money(currency)]),
      ["", other.map((one) => one.replace(plainCurrency, "{code}"))],
    ]),
    percent: new Intl.NumberFormat(tag, { style: "percent" })
      .format(0.5)
      .replace(/\d+|[\u0660-\u0669\u06f0-\u06f9]+/u, "{n}"),
    names,
    dates: Object.fromEntries(Object.entries(dates).map(([name, options]) => [name, found(name, options)])),
    times: Object.fromEntries(Object.entries(times).map(([name, options]) => [name, found(name, options)])),
  };
}

/** What `Intl` itself says, for the client's test: three days in every form, two times, and three numbers. */
const days = ["2026-03-01", "2025-12-23", "2028-08-09"];
const moments = ["2026-03-01T09:05:07Z", "2026-03-01T21:46:00Z"];
const amounts = [1234, -1234567.5, 0.25];
const sums = [
  [4200, "USD"],
  [-1234567.5, "EUR"],
  [980, "JPY"],
  [12, "SEK"],
] as const;
function examples(tag: string) {
  const format = (options: Options) => new Intl.DateTimeFormat(tag, { timeZone: "UTC", ...options });
  const said = (forms: Record<string, Options>, all: string[]) =>
    Object.fromEntries(
      Object.entries(forms).map(([name, options]) => [
        name,
        all.map((one) => spaced(format(options).format(new Date(one)))),
      ]),
    );
  return {
    dates: said(dates, days),
    times: said(times, moments),
    beside: spaced(format({ dateStyle: "medium", timeStyle: "short" }).format(new Date(moments[0]))),
    numbers: amounts.map((amount) => new Intl.NumberFormat(tag).format(amount)),
    sums: sums.map(([amount, currency]) => new Intl.NumberFormat(tag, { style: "currency", currency }).format(amount)),
  };
}

const write = (name: string, of: (tag: string) => unknown) => {
  const file = new URL(`../apps/desktop/ui/${name}`, import.meta.url);
  writeFileSync(file, JSON.stringify(Object.fromEntries(tags.map((tag) => [tag, of(tag)])), null, 1) + "\n");
  console.log(`${tags.length} languages in ${fileURLToPath(file)}`);
};
write("formats.json", language);
write("tests/formats.json", examples);

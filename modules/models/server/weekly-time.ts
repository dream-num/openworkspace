import { addDays, intlZoneRules, localFromMilliseconds } from "@open-workspace/intl/time";

// Use one observation per local workday. A retry burst must not outvote
// other weeks. Compare wall time across DST, never an elapsed UTC week.
export function weeklyTime(
  evidence: readonly { createdAt: number }[],
  dates: Set<string>,
  zone: string,
): string | undefined {
  const latest = [...dates].sort().at(-1);
  if (!latest) return;
  const first = new Map<string, number>();
  for (const { createdAt } of evidence) {
    const offset = intlZoneRules.offsetSeconds(zone, createdAt);
    if (offset === undefined) return;
    const local = localFromMilliseconds(createdAt + offset * 1000);
    const date = local.slice(0, 10);
    if (!dates.has(date)) continue;
    const minute = Number(local.slice(11, 13)) * 60 + Number(local.slice(14, 16));
    first.set(date, Math.min(first.get(date) ?? minute, minute));
  }
  const minutes: number[] = [];
  for (let i = 0; i < 4; i++) {
    const value = first.get(addDays(latest, -7 * i));
    if (value === undefined) return;
    minutes.push(value);
  }
  // A recent shift change invalidates an older majority. Keep a real
  // observed minute, including nonstandard shifts and late-night runs.
  const median = minutes.toSorted((a, b) => a - b)[1];
  const close = (value: number) => Math.abs(value - median) <= 15;
  if (!close(minutes[0]) || minutes.filter(close).length < 3) return;
  return String(Math.floor(median / 60)).padStart(2, "0") + ":" + String(median % 60).padStart(2, "0");
}

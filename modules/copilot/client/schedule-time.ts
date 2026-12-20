export type Preset = "daily" | "weekdays" | "weekly" | "monthly" | "custom";

export function cronFor(preset: Exclude<Preset, "custom">, time: string, weekday: string, monthDay: string): string {
  const [rawHour = "9", rawMinute = "0"] = time.split(":");
  const hour = Math.max(0, Math.min(23, Number(rawHour) || 0));
  const minute = Math.max(0, Math.min(59, Number(rawMinute) || 0));
  if (preset === "daily") return `${minute} ${hour} * * *`;
  if (preset === "weekdays") return `${minute} ${hour} * * 1-5`;
  if (preset === "weekly") return `${minute} ${hour} * * ${weekday}`;
  return `${minute} ${hour} ${monthDay} * *`;
}

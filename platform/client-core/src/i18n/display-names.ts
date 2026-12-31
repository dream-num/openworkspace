import chineseRegions from "./regions.zh-CN.ts";

const shortNames = new Map(Object.entries(chineseRegions));

/** Keep the same region name on its own and inside a language label such as English (Hong Kong). */
export function displayNames(locale: string, type: "language" | "region"): Pick<Intl.DisplayNames, "of"> {
  const names = new Intl.DisplayNames(locale, { type });
  if (locale !== "zh-CN") return names;

  const regions = type === "region" ? names : new Intl.DisplayNames(locale, { type: "region" });
  return {
    of(code) {
      if (type === "region") return shortNames.get(code) ?? names.of(code);
      const label = names.of(code);
      const region = new Intl.Locale(code).region;
      if (!region) return label;
      const short = shortNames.get(region);
      if (!short) return label;
      const original = regions.of(region);
      return original ? label?.replace(original, short) : label;
    },
  };
}

import { interfaceLanguages, productDefaults } from "@open-workspace/core/localization";
import { canonicalize } from "@open-workspace/intl/negotiate";
import { displayNames } from "./i18n/display-names.ts";

/** A browser can report a bare language such as "en". Show the region its formatters actually use. */
export function browserFormatLocale() {
  const tag = canonicalize(navigator.language);
  if (!tag || !Intl.DateTimeFormat.supportedLocalesOf(tag).length) return productDefaults.formatLocale;
  const locale = new Intl.Locale(tag);
  const region = locale.region ?? locale.maximize().region;
  const format = region ? new Intl.Locale(tag, { region }).toString() : tag;
  return format.length <= 35 ? format : productDefaults.formatLocale;
}

/** Keep full locale tags on the wire. Only show the language when a region has several conventions. */
export function formatRegionChoices(uiLocale: string, ...extra: string[]) {
  const tags = new Set<string>();
  for (const { tag } of interfaceLanguages) {
    tags.add(tag);
    // Group the four regional formats without adding a new interface language.
    if (uiLocale === "zh-CN" && tag === "zh-CN") {
      tags.add("zh-HK");
      tags.add("zh-MO");
    }
  }
  tags.add("en-GB");
  for (const tag of extra) tags.add(tag);
  const regions = displayNames(uiLocale, "region");
  const languages = displayNames(uiLocale, "language");
  const choices = [...tags].map((tag) => ({ tag, region: new Intl.Locale(tag).region }));
  return choices.map(({ tag, region }) => {
    const unique = region && !choices.some((other) => other.tag !== tag && other.region === region);
    const name = unique ? regions.of(region) : languages.of(tag);
    return { tag, name: name ?? tag };
  });
}

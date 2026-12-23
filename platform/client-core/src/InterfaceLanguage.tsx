import { localeNames, useLocale, useT } from "./i18n";
import { interfaceLocales } from "./localization";
import { SelectControl } from "./ui/Select";

export function InterfaceLanguage({ onChange, testId }: { onChange: (locale: string) => void; testId?: string }) {
  const t = useT();
  const locale = useLocale();
  const choices = interfaceLocales();
  if (choices.length < 2) return null;
  return <SelectControl className="ow-ui-select" data-testid={testId} aria-label={t("workspace.language")}
    value={locale} onChange={event => onChange(event.target.value)}>
    {choices.map(tag => <option key={tag} value={tag} lang={tag} dir="auto">{localeNames[tag]}</option>)}
  </SelectControl>;
}

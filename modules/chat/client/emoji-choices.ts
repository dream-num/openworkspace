import hidden from "./emoji-hidden.json" with { type: "json" };

const hiddenByLanguage: Readonly<Record<string, readonly string[]>> = hidden;

/** Limit what the picker offers without changing messages or saved reactions. */
export function emojiChoices(locale: string, values: string[]) {
  const excluded = hiddenByLanguage[locale];
  return excluded ? values.filter((value) => !excluded.includes(value)) : values;
}

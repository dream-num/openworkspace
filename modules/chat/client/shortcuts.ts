// The toolbar, composer and shortcut list use the same bindings. Shifted digits
// come through as punctuation on some layouts, so use their physical key code.
export const formatting = {
  bold: { key: "B", mark: "*" },
  italic: { key: "I", mark: "_" },
  underline: { key: "U", mark: "U" },
  strikethrough: { key: "Shift+X", mark: "~" },
  bulletedList: { key: "Shift+8", line: "bullet" },
  numberedList: { key: "Shift+7", line: "number" },
  blockQuote: { key: "Shift+9", line: "quote" },
  code: { key: "Shift+C", mark: "`" },
  insertLink: { key: "K" },
} as const;

export function formatShortcut(event: Pick<KeyboardEvent, "key" | "code" | "shiftKey">) {
  const letter = /^Digit[789]$/.test(event.code) ? event.code.slice(-1) : event.key.toUpperCase();
  const key = event.shiftKey ? "Shift+" + letter : letter;
  return Object.values(formatting).find((action) => action.key === key);
}

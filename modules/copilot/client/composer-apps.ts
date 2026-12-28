import { appOfKind, describe, kindById } from "@open-workspace/client-core/apps";

const editors = ["doc", "sheet", "base", "slide", "smartdoc", "board"] as const;
export type ComposerApp = (typeof editors)[number];

export function isComposerApp(value: unknown): value is ComposerApp {
  return editors.some((id) => id === value);
}

/** Authoring is distinct from limiting a question to read-only sources. Both menus use the same installed editors. */
export function composerApps(query: string) {
  const term = query.trim().toLocaleLowerCase();
  return editors.flatMap((id) => {
    const kind = kindById(id),
      app = appOfKind(id);
    if (!kind || kind.creatable === false || !app || app.state === "planned") return [];
    const { label, plural } = describe(id);
    if (term && ![label, plural, id, kind.label, app.name].some((value) => value.toLocaleLowerCase().includes(term)))
      return [];
    return [{ id, name: label }];
  });
}

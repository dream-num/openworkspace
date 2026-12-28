import { defaultCategoryPosition } from "@open-workspace/core/document-management";
import type { OrgTemplateSummary, StarterGallery } from "@open-workspace/core/document-management";
import { useEffect, useState } from "react";
import { templateCategoryName, templateText } from "../apps";
import type { FileKind } from "../apps";
import { callCapability } from "../capabilities";
import { useLocale, useT } from "../i18n";
import { nameFilter } from "../names";

const defaults: StarterGallery = { hidden: [], categories: [] };

/** Don't flash an unfiltered catalog while resolving the current audience. */
export function useStarterGallery(kind: string, managed: boolean): { gallery?: StarterGallery; retry?: () => void } {
  const [state, setState] = useState<{ kind: string; gallery?: StarterGallery }>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!managed) return;
    let active = true;
    callCapability<StarterGallery>("office.template.builtin.gallery", { kind })
      .then((gallery) => {
        if (active) setState({ kind, gallery });
      })
      .catch(() => {
        if (active) setState({ kind });
      });
    return () => {
      active = false;
    };
  }, [kind, managed, attempt]);
  if (!managed) return { gallery: defaults };
  if (state?.kind !== kind) return {};
  if (state.gallery) return { gallery: state.gallery };
  return {
    retry: () => {
      setState(undefined);
      setAttempt((value) => value + 1);
    },
  };
}

export interface TemplateChoice {
  id: string;
  title: string;
  detail: string;
  category?: string;
  label?: string;
  template?: OrgTemplateSummary;
}

/** Use only categories represented in this editor, after visibility and audience filtering.
 * Search narrows the selected category without switching it when there are no matches. */
export function useTemplateChoices(
  made: FileKind | undefined,
  gallery: StarterGallery | undefined,
  published: OrgTemplateSummary[] | undefined,
  query: string,
  category: string,
) {
  const t = useT();
  const locale = useLocale();
  let types = new Map<string, string>();
  const choices: TemplateChoice[] = [];
  const label = (item: Pick<OrgTemplateSummary, "departmentName" | "scope">, name: string) =>
    name + " · " + (item.departmentName ?? t(`workspace.templates.scope.${item.scope ?? "organization"}`));
  if (published) {
    for (const template of published) {
      const id = template.typeId ?? `category:${template.category}`;
      const detail = label(template, template.category);
      types.set(id, detail);
      choices.push({ id: template.id, title: template.title, detail, category: id, template });
    }
  } else if (made && gallery) {
    const positions = new Map<string, number>();
    for (const entry of made.templates ?? []) {
      if (!entry.category) continue;
      const id = "default:" + entry.category;
      if (!positions.has(id)) positions.set(id, defaultCategoryPosition(positions.size));
    }
    const visible = (made.templates ?? []).filter((entry) => !gallery.hidden.includes(entry.id));
    const assigned = new Map<string, string>();
    for (const group of gallery.categories) {
      const members = visible.filter((entry) => group.starterIds.includes(entry.id));
      if (!members.length) continue;
      types.set(group.id, label(group, templateCategoryName(group, locale)));
      positions.set(group.id, group.position ?? 100);
      for (const entry of members) assigned.set(entry.id, group.id);
    }
    for (const entry of visible) {
      let id = assigned.get(entry.id);
      if (!id && entry.category) {
        id = "default:" + entry.category;
        types.set(id, t(`workspace.templates.category.${entry.category}`));
      }
      choices.push({
        id: entry.id,
        title: templateText(made.id, entry, "name", locale),
        detail: templateText(made.id, entry, "subtitle", locale),
        category: id,
        label: id && types.get(id),
      });
    }
    types = new Map([...types].sort(([a], [b]) => positions.get(a)! - positions.get(b)!));
  }
  const selected = types.has(category) ? category : "";
  const matches = nameFilter(query, locale);
  const shown = choices.filter(
    (choice) =>
      (!selected || choice.category === selected) &&
      matches([choice.title, choice.detail, choice.label, choice.template?.description].join(" ")),
  );
  return { types, selected, shown };
}

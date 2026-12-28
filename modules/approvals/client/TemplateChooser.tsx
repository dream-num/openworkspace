import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { Star, StarFilled } from "@open-workspace/client-core/ui/icons";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { savedStarterText } from "@open-workspace/core/approval-starters";
import type { ApprovalCategory, ApprovalTemplateView } from "@open-workspace/core/approvals";
import { useState } from "react";
import { readDraft, rememberChoices, savedChoices } from "./drafts";

export function formKey(scope: string, template: ApprovalTemplateView) {
  return scope && scope + ".form." + template.id + "." + template.activeVersion;
}

export function TemplateChooser({
  templates,
  scope,
  pick,
  categories,
}: {
  categories?: ApprovalCategory[];
  templates: ApprovalTemplateView[];
  scope: string;
  pick: (id: string) => void;
}) {
  const t = useT();
  const locale = useLocale();
  const [query, setQuery] = useState("");
  const key = scope && scope + ".favorites";
  const [favorites, setFavorites] = useState(() => savedChoices(key));
  const recent = savedChoices(scope && scope + ".recent");
  function toggle(id: string) {
    const next = favorites.includes(id) ? favorites.filter((item) => item !== id) : [id, ...favorites];
    setFavorites(next);
    rememberChoices(key, next);
  }
  const [category, setCategory] = useState("");
  const choices = categories?.filter((c) =>
    templates.some((template) => (template.publishedCategory ?? template.category) === c.id),
  );
  const entries = templates
    .filter((template) => !category || (template.publishedCategory ?? template.category) === category)
    .map((template) => {
      const name = savedStarterText(template.slug, "name", template.name, locale);
      const description = savedStarterText(template.slug, "description", template.description, locale);
      const draft = !!readDraft(formKey(scope, template));
      const favorite = favorites.includes(template.id);
      const order = recent.indexOf(template.id);
      return { name, description, draft, favorite, id: template.id, order };
    })
    .filter((entry) =>
      (entry.name + " " + entry.description).toLocaleLowerCase(locale).includes(query.trim().toLocaleLowerCase(locale)),
    );
  const sections = [
    { title: "approvals.chooser.drafts", rows: entries.filter((entry) => entry.draft) },
    { title: "approvals.chooser.favorites", rows: entries.filter((entry) => !entry.draft && entry.favorite) },
    {
      title: "approvals.chooser.recent",
      rows: entries
        .filter((entry) => !entry.draft && !entry.favorite && entry.order >= 0)
        .sort((a, b) => a.order - b.order),
    },
    {
      title: "approvals.chooser.other",
      rows: entries.filter((entry) => !entry.draft && !entry.favorite && entry.order < 0),
    },
  ];
  return (
    <div className="ap-chooser">
      <label className="ap-field">
        <input
          type="search"
          placeholder={t("approvals.chooser.search")}
          aria-label={t("approvals.chooser.search")}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </label>
      {choices && choices.length > 1 && (
        <label className="ap-field">
          <span>{t("approvals.classification")}</span>
          <SelectControl value={category} onChange={(event) => setCategory(event.target.value)}>
            <option value="">{t("approvals.filter.all")}</option>
            {choices.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </SelectControl>
        </label>
      )}
      {!entries.length && (
        <p>
          <output>{t("approvals.chooser.noMatch")}</output>
        </p>
      )}
      {sections
        .filter((section) => section.rows.length)
        .map((section) => (
          <section key={section.title}>
            <h3>{t(section.title)}</h3>
            <div className="ap-choices">
              {section.rows.map((entry) => (
                <div key={entry.id}>
                  <button type="button" className="ap-choice" onClick={() => pick(entry.id)}>
                    <strong>{entry.name}</strong>
                    <small>{entry.description}</small>
                  </button>
                  <IconButton
                    icon={entry.favorite ? StarFilled : Star}
                    label={t(entry.favorite ? "approvals.chooser.unstar" : "approvals.chooser.star", {
                      name: entry.name,
                    })}
                    onClick={() => toggle(entry.id)}
                  />
                </div>
              ))}
            </div>
          </section>
        ))}
    </div>
  );
}

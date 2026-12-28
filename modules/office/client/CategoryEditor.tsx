import { describe, kindById, templateCategoryName } from "@open-workspace/client-core/apps";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { Miniature } from "@open-workspace/client-core/Miniature";
import { nameFilter } from "@open-workspace/client-core/names";
import { Modal, ProductIcon } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Search, X } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import type { StarterKind } from "@open-workspace/core/document-management";
import { useState } from "react";
import type { Category, Starter } from "./TemplateTypes";

interface Props {
  kind: StarterKind;
  destination: string;
  category?: Category;
  starters: Starter[];
  busy: boolean;
  error: string;
  onClose: () => void;
  save: (changes: { name: string; position: number; starterIds: string[] }) => Promise<void>;
}

export function CategoryEditor({ kind, destination, category, starters, busy, error, onClose, save }: Props) {
  const t = useT();
  const locale = useLocale();
  const [name, setName] = useState(category?.name ?? "");
  const [position, setPosition] = useState(String(category?.position ?? 100));
  const [selected, setSelected] = useState(category?.type?.starterIds ?? []);
  const [query, setQuery] = useState("");
  const matches = nameFilter(query, locale);
  const group = category?.defaultCategory;
  const belongs = (item: Starter) => item.group === group && !item.assigned;
  const count = selected.length + starters.filter(belongs).length;
  // Keep unavailable rows in place so an administrator can undo a removal before saving.
  const missing = (category?.type?.starterIds ?? []).filter((id) => !starters.some((item) => item.id === id));
  // Keep the opening order stable while a checkbox is toggled under the pointer or keyboard focus.
  const initiallySelected = (item: Starter) => belongs(item) || (!!category && item.assigned?.id === category.id);
  const visible = starters
    .filter((item) => matches([item.title, item.detail, t(`workspace.templates.category.${item.group}`)].join(" ")))
    .sort((a, b) => Number(initiallySelected(b)) - Number(initiallySelected(a)));
  function toggle(id: string, include: boolean) {
    setSelected((previous) => (include ? [...previous, id] : previous.filter((value) => value !== id)));
  }

  return (
    <Modal
      className="odm-category-dialog"
      labelledBy="odm-edit-title"
      onClose={() => {
        if (!busy) onClose();
      }}
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!busy && name.trim()) void save({ name: name.trim(), position: Number(position), starterIds: selected });
        }}
      >
        <div className="odm-collection-head">
          <h2 id="odm-edit-title">
            {t(category ? "office.admin.library.editCategory" : "office.admin.library.newCategory")}
          </h2>
          <button
            className="odm-icon"
            type="button"
            onClick={onClose}
            disabled={busy}
            aria-label={t("workspace.close")}
          >
            <X size={20} />
          </button>
        </div>
        <div className="odm-product">
          <ProductIcon kind={kind} size={20} />
          {describe(kind, locale).label} · <UserText>{destination}</UserText>
        </div>
        {busy && <LoadingBar label={t("office.admin.library.save")} />}
        <div className="odm-category-fields">
          <TextField
            label={t("office.admin.library.typeName")}
            value={name}
            maxLength={60}
            required
            onChange={(event) => setName(event.target.value)}
            disabled={busy}
          />
          <TextField
            type="number"
            label={t("office.admin.library.rank")}
            value={position}
            min={0}
            max={9999}
            onChange={(event) => setPosition(event.target.value)}
            required
            disabled={busy}
          />
        </div>
        <div className="odm-choice-head">
          <strong aria-live="polite">{t("office.admin.library.starters", { count })}</strong>
          <label className="odm-search">
            <Search size={20} />
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              aria-label={t("office.admin.library.search")}
              placeholder={t("office.admin.library.search")}
            />
          </label>
        </div>
        <div className="odm-choice-list">
          {!visible.length && !missing.length && <p className="odm-empty">{t("office.admin.library.noMatches")}</p>}
          <div className="odm-options">
            {visible.map((item) => {
              const fixed = belongs(item);
              const other = item.assigned && item.assigned.id !== category?.id ? item.assigned : undefined;
              const checked = fixed || selected.includes(item.id);
              return (
                <label key={item.id} className="odm-option" data-checked={checked} data-locked={!!other}>
                  <input
                    type="checkbox"
                    aria-label={item.title}
                    disabled={busy || fixed || !!other}
                    checked={checked}
                    onChange={(event) => toggle(item.id, event.target.checked)}
                  />
                  <span className="odm-picture" data-frame={kindById(kind)?.frame ?? "page"}>
                    <Miniature kind={kind} templateId={item.id} />
                  </span>
                  <span>
                    <strong>
                      <UserText>{item.title}</UserText>
                    </strong>
                    <small>
                      {other
                        ? t("office.admin.library.assigned", { name: templateCategoryName(other, locale) })
                        : item.removed
                          ? t("office.admin.library.hidden")
                          : t(`workspace.templates.category.${item.group}`)}
                    </small>
                  </span>
                </label>
              );
            })}
          </div>
          {missing.length > 0 && (
            <fieldset className="odm-fields">
              <legend>{t("office.admin.library.unavailableStarters")}</legend>
              {missing.map((id) => (
                <label key={id} className="odm-inline">
                  <input
                    type="checkbox"
                    checked={selected.includes(id)}
                    disabled={busy}
                    onChange={(event) => toggle(id, event.target.checked)}
                  />
                  <UserText>{id}</UserText>
                </label>
              ))}
            </fieldset>
          )}
        </div>
        <p className="odm-muted">
          {t(group ? "office.admin.library.defaultHint" : "office.admin.library.starterHint")}
        </p>
        {error && (
          <p role="alert" className="ad-error">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <Button disabled={busy} onClick={onClose}>
            {t("office.admin.library.cancel")}
          </Button>
          <Button type="submit" variant="filled" disabled={busy || !name.trim()}>
            {t(category ? "office.admin.library.save" : "office.admin.library.create")}
          </Button>
        </div>
      </form>
    </Modal>
  );
}

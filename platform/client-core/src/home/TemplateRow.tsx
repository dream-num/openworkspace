import { TEMPLATE_SCOPES } from "@open-workspace/core/document-management";
import type { OrgTemplateSummary, StarterGallery } from "@open-workspace/core/document-management";
import { useState } from "react";
import { describe } from "../apps";
import type { FileKind } from "../apps";
import { TemplatePicture } from "../covers";
import { nounParams, useLocale, useT } from "../i18n";
import { Miniature } from "../Miniature";
import { NewMark } from "../shell";
import { UserText } from "../text";
import { Button } from "../ui/Button";
import { Chip } from "../ui/Chip";
import { Eye } from "../ui/icons";
import { LoadingBar } from "../ui/LoadingBar";
import { SelectControl } from "../ui/Select";
import { TextField } from "../ui/TextField";
import { Dialog } from "./dialogs";
import { useTemplateChoices } from "./template-choices";
import type { TemplateChoice } from "./template-choices";

export { useStarterGallery, useTemplateChoices } from "./template-choices";

export function StarterGalleryStatus({ gallery, retry }: { gallery?: StarterGallery; retry?: () => void }) {
  const t = useT();
  if (gallery) return null;
  if (!retry) return <LoadingBar label={t("workspace.templateGallery")} />;
  return (
    <div className="error" role="alert">
      {t("workspace.templates.loadFailed")}{" "}
      <Button variant="text" onClick={retry}>
        {t("workspace.tryAgain")}
      </Button>
    </div>
  );
}

export function TemplateCategoryFilter({
  types,
  selected,
  onChange,
}: {
  types: Map<string, string>;
  selected: string;
  onChange: (value: string) => void;
}) {
  const t = useT();
  if (!types.size) return null;
  return (
    <fieldset className="ow-group ph-template-categories" aria-label={t("workspace.templates.type")}>
      <Chip selected={!selected} onClick={() => onChange("")}>
        {t("workspace.templates.allTypes")}
      </Chip>
      {[...types].map(([id, label]) => (
        <Chip key={id} selected={selected === id} onClick={() => onChange(id)}>
          <UserText>{label}</UserText>
        </Chip>
      ))}
    </fieldset>
  );
}

export function TemplateRow({
  made,
  gallery,
  published,
  expanded,
  disabledReason,
  busy,
  create,
  usePublished: openPublished,
  caption,
}: {
  made: FileKind;
  gallery?: StarterGallery;
  busy?: boolean;
  caption?: (choice: TemplateChoice) => string;
  published?: OrgTemplateSummary[];
  expanded: boolean;
  disabledReason?: string;
  create: (templateId?: string) => void;
  usePublished?: (template: OrgTemplateSummary) => void;
}) {
  const t = useT();
  const locale = useLocale();
  const kind = made.id;
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState("");
  const [type, setType] = useState("");
  const [preview, setPreview] = useState<string>();
  const scoped = published?.filter((entry) => !scope || scope === (entry.scope ?? "organization"));
  const { types, selected: category, shown } = useTemplateChoices(made, gallery, scoped, query, type);
  const selected = shown.find((entry) => entry.id === preview);
  const choose = (choice: TemplateChoice) => (choice.template ? openPublished?.(choice.template) : create(choice.id));
  const picture = (choice: TemplateChoice) =>
    choice.template ? (
      <TemplatePicture key={choice.id} template={choice.template} />
    ) : (
      <Miniature kind={kind} templateId={choice.id} />
    );

  return (
    <>
      {expanded && (published?.length ?? made.templates?.length ?? 0) > 0 && (
        <div className="ph-template-filters">
          <TextField
            type="search"
            aria-label={t("workspace.templates.search")}
            placeholder={t("workspace.templates.search")}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          {published && (
            <SelectControl
              aria-label={t("workspace.templates.audience")}
              value={scope}
              onChange={(event) => {
                setScope(event.target.value);
                setType("");
              }}
            >
              <option value="">{t("workspace.templates.allScopes")}</option>
              {TEMPLATE_SCOPES.filter((value) =>
                published.some((entry) => (entry.scope ?? "organization") === value),
              ).map((value) => (
                <option key={value} value={value}>
                  {t(`workspace.templates.scope.${value}`)}
                </option>
              ))}
            </SelectControl>
          )}
          <TemplateCategoryFilter types={types} selected={category} onChange={setType} />
        </div>
      )}
      <div className={`ph-template-row ${expanded ? "expanded" : ""}`} role="tabpanel">
        {!published && !query.trim() && !category && (
          <button
            type="button"
            className="ph-template"
            disabled={busy || !!disabledReason}
            title={disabledReason}
            onClick={() => create()}
          >
            <span className="ph-template-preview ph-template-blank">
              <NewMark size={56} />
            </span>
            <span className="ph-template-caption">
              <strong>{t("workspace.blankKind", nounParams(describe(kind, locale).label))}</strong>
            </span>
          </button>
        )}
        {!shown.length && (published || query.trim()) && (
          <p className="ph-template-empty">
            <output>
              {t(published?.length === 0 ? "workspace.templates.organizationEmpty" : "workspace.templates.noMatches")}
            </output>
          </p>
        )}
        {shown.map((choice) => (
          <div key={choice.id} className="ph-template-choice">
            <button
              type="button"
              className="ph-template"
              disabled={busy || !!disabledReason}
              title={disabledReason || choice.template?.description || choice.title}
              onClick={() => choose(choice)}
            >
              <span className="ph-template-preview">{picture(choice)}</span>
              <span className="ph-template-caption">
                <strong>
                  <UserText>{choice.title}</UserText>
                </strong>
                <small>
                  <UserText>{caption?.(choice) ?? choice.detail}</UserText>
                </small>
              </span>
            </button>
            {expanded && (
              <button
                type="button"
                className="ph-template-peek"
                aria-label={t("workspace.templates.preview", { name: choice.title })}
                onClick={() => setPreview(choice.id)}
              >
                <Eye size={18} />
              </button>
            )}
          </div>
        ))}
      </div>
      {selected && (
        <Dialog title={selected.title} className="ph-template-dialog" onClose={() => setPreview(undefined)}>
          <p>
            <UserText>{caption?.(selected) ?? selected.detail}</UserText>
          </p>
          <div className="ph-template-picture" data-frame={made.frame ?? "page"}>
            {picture(selected)}
          </div>
          {selected.template?.preview && (
            <p>
              <UserText>{selected.template.preview}</UserText>
            </p>
          )}
          {selected.template?.description && (
            <p>
              <UserText>{selected.template.description}</UserText>
            </p>
          )}
          <div className="dialog-actions">
            <Button variant="text" onClick={() => setPreview(undefined)}>
              {t("workspace.close")}
            </Button>
            <Button
              disabled={busy || !!disabledReason}
              title={disabledReason}
              onClick={() => {
                setPreview(undefined);
                choose(selected);
              }}
            >
              {t("workspace.templates.use")}
            </Button>
          </div>
        </Dialog>
      )}
    </>
  );
}

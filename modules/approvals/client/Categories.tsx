import { useT } from "@open-workspace/client-core/i18n";
import { Modal, errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import {
  ArrowDown,
  ArrowUp,
  Building,
  ClipboardList,
  DollarSign,
  Folder,
  FolderKanban,
  Globe,
  KeyRound,
  Merge,
  Pencil,
  Plus,
  ShieldCheck,
  Tag,
  Users,
  X,
} from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { approvalCategoryIcons } from "@open-workspace/core/approvals";
import type { ApprovalCatalog, ApprovalCategoryEdit } from "@open-workspace/core/approvals";
import { useId, useState } from "react";
import { approvalsApi } from "./api";
import "./management.css";

const icons = {
  folder: Folder,
  people: Users,
  money: DollarSign,
  cart: ClipboardList,
  office: Building,
  shield: ShieldCheck,
  travel: Globe,
  project: FolderKanban,
  key: KeyRound,
  tag: Tag,
};

export function Categories({
  catalog,
  onChange,
}: {
  catalog: ApprovalCatalog;
  onChange: (value: ApprovalCatalog) => void;
}) {
  const t = useT();
  const title = useId();
  const [editor, setEditor] = useState<ApprovalCategoryEdit>();
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const { categories, revision } = catalog;
  const current = categories.find((c) => c.id === editor?.id);
  const merging = editor?.action === "merge";
  const editing = editor?.action === "create" || editor?.action === "edit";
  const active = categories.filter((c) => c.enabled);
  function open(next?: ApprovalCategoryEdit) {
    setEditor(next);
    setError("");
    setNotice("");
  }
  async function save(input: ApprovalCategoryEdit) {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const next = await approvalsApi.changeCategory(input);
      onChange(next);
      setEditor(undefined);
      setNotice(t("approvals.catalog.saved"));
    } catch (cause) {
      setError(errorText(cause));
      if (!editor)
        await approvalsApi
          .catalog()
          .then(onChange)
          .catch(() => undefined);
    } finally {
      setBusy(false);
    }
  }
  const close = () => {
    if (!busy) open();
  };
  return (
    <section className="ap-management" aria-label={t("approvals.categories")}>
      <div className="ap-management-head">
        <div>
          <h2>{t("approvals.categories")}</h2>
          <p>{t("approvals.catalog.lead")}</p>
        </div>
        <Button
          variant="filled"
          icon={Plus}
          onClick={() => open({ revision, action: "create", name: "", icon: "tag" })}
        >
          {t("approvals.catalog.create")}
        </Button>
      </div>
      {error && !editor && (
        <p className="ap-error" role="alert">
          {error}
        </p>
      )}
      {notice && <output className="sr-only">{notice}</output>}
      <div className="ap-category-list">
        {categories.map((c, index) => {
          const Icon = icons[c.icon];
          const target = categories.find((item) => item.id === c.mergedInto);
          return (
            <fieldset className="ow-group ap-category" key={c.id} data-enabled={c.enabled} aria-label={c.name}>
              <span className="ap-category-icon">
                <Icon size={20} />
              </span>
              <div className="ap-category-name">
                <strong>{c.name}</strong>
                <small>
                  {target
                    ? t("approvals.catalog.merged", { name: target.name })
                    : c.enabled
                      ? t("approvals.catalog.usage", { count: c.templateCount ?? 0 })
                      : t("approvals.catalog.inactive")}
                </small>
              </div>
              {!target && (
                <>
                  <IconButton
                    icon={ArrowUp}
                    label={t("approvals.catalog.up", { name: c.name })}
                    disabled={!index || busy}
                    onClick={() => save({ action: "up", revision, id: c.id })}
                  />
                  <IconButton
                    icon={ArrowDown}
                    label={t("approvals.catalog.down", { name: c.name })}
                    disabled={index === categories.length - 1 || busy}
                    onClick={() => save({ action: "down", revision, id: c.id })}
                  />
                  <IconButton
                    icon={Pencil}
                    label={t("approvals.catalog.editName", { name: c.name })}
                    disabled={busy}
                    onClick={() => open({ revision, action: "edit", id: c.id, name: c.name, icon: c.icon })}
                  />
                </>
              )}
            </fieldset>
          );
        })}
      </div>
      <p className="ap-caption">{t("approvals.catalog.history")}</p>
      {editor && (
        <Modal className="ap-modal ap-compact ap-edit-category" labelledBy={title} onClose={close}>
          <div className="ap-panel-head">
            <h2 id={title}>{t(`approvals.catalog.${editor.action}`)}</h2>
            <IconButton icon={X} label={t("approvals.action.close")} onClick={close} />
          </div>
          <div className="ap-modal-body ap-form">
            {editing && (
              <>
                <label className="ap-field">
                  <span>{t("approvals.catalog.name")}</span>
                  <input
                    ref={focusOnMount}
                    maxLength={80}
                    value={editor.name}
                    onChange={(event) => setEditor({ ...editor, name: event.target.value })}
                  />
                </label>
                <div>
                  <p>{t("approvals.catalog.icon")}</p>
                  <div className="ap-actions">
                    {approvalCategoryIcons.map((key) => {
                      const Icon = icons[key];
                      return (
                        <button
                          type="button"
                          key={key}
                          aria-label={t(`approvals.icon.${key}`)}
                          title={t(`approvals.icon.${key}`)}
                          aria-pressed={editor.icon === key}
                          onClick={() => setEditor({ ...editor, icon: key })}
                        >
                          <Icon size={20} />
                        </button>
                      );
                    })}
                  </div>
                </div>
                {current && (
                  <div className="ap-catalog-more">
                    <p>{t("approvals.catalog.history")}</p>
                    <div className="ap-actions">
                      <Button
                        icon={Merge}
                        disabled={busy || !active.some((c) => c.id !== current.id)}
                        onClick={() => open({ revision, action: "merge", id: current.id })}
                      >
                        {t("approvals.catalog.merge")}
                      </Button>
                      <Button
                        disabled={busy || (current.enabled && (!!current.templateCount || active.length === 1))}
                        onClick={() =>
                          open({ revision, action: current.enabled ? "disable" : "enable", id: current.id })
                        }
                      >
                        {t(current.enabled ? "approvals.catalog.disable" : "approvals.catalog.enable")}
                      </Button>
                    </div>
                    {!!current.templateCount && (
                      <small>{t("approvals.catalog.inUse", { count: current.templateCount })}</small>
                    )}
                  </div>
                )}
              </>
            )}
            {merging && current && (
              <>
                <p>{t("approvals.catalog.mergeHint", { name: current.name, count: current.templateCount ?? 0 })}</p>
                <label className="ap-field">
                  <span>{t("approvals.catalog.target")}</span>
                  <SelectControl
                    value={editor.target ?? ""}
                    onChange={(e) => setEditor({ ...editor, target: e.target.value })}
                  >
                    <option value="">{t("approvals.catalog.choose")}</option>
                    {active
                      .filter((c) => c.id !== current.id)
                      .map((c) => (
                        <option key={c.id} value={c.id}>
                          {c.name}
                        </option>
                      ))}
                  </SelectControl>
                </label>
              </>
            )}
            {!merging && !editing && current && (
              <p>
                {t(current.enabled ? "approvals.catalog.confirmDisable" : "approvals.catalog.confirmEnable", {
                  name: current.name,
                })}
              </p>
            )}
            {error && (
              <p className="ap-error" role="alert">
                {error}
              </p>
            )}
          </div>
          <footer className="ap-modal-footer">
            <Button disabled={busy} onClick={close}>
              {t("approvals.action.cancel")}
            </Button>
            <Button
              variant="filled"
              disabled={busy || (editing && !editor.name?.trim()) || (merging && !editor.target)}
              onClick={() => save(editor)}
            >
              {t(editing ? "approvals.action.save" : `approvals.catalog.${editor.action}`)}
            </Button>
          </footer>
        </Modal>
      )}
    </section>
  );
}

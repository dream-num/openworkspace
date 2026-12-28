import { appName, appOfKind, describe } from "@open-workspace/client-core/apps";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { can } from "@open-workspace/client-core/model";
import type { Kind, WorkspaceFile } from "@open-workspace/client-core/model";
import { serverStatus } from "@open-workspace/client-core/server";
import { errorText, filePath, ProductIcon } from "@open-workspace/client-core/shell";
import { filesChanged, openForCollaboration } from "@open-workspace/client-core/storage";
import { composing, embedded, limited, limitedInput, NAME_LENGTH, UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { editorsFor } from "@open-workspace/client-core/uploads";
import { useState } from "react";
import { editUpload } from "./edit-upload";

function productName(kind: Kind) {
  const app = appOfKind(kind);
  return app ? appName(app) : describe(kind).label;
}

/** The upload notice, file menu and read-only viewer all keep their place when a copy opens. */
export function EditCopyDialog({
  file,
  initialKind,
  previewSnapshot,
  onClose,
}: {
  file: WorkspaceFile;
  initialKind: Kind;
  previewSnapshot?: unknown;
  onClose(): void;
}) {
  const t = useT();
  const editors = editorsFor(file);
  const [kind, setKind] = useState(initialKind);
  const [name, setName] = useState(() => file.name.replace(/\.[^.]+$/, "") || file.name);
  const [error, setError] = useState("");
  const [created, setCreated] = useState<WorkspaceFile>();
  const action = usePendingAction();
  const busy = !!action.pending;
  const copyName = limited(name.trim(), NAME_LENGTH);
  const disabled = !copyName || !can(file, "canDuplicate");

  async function create() {
    if (disabled) return;
    setError("");
    // Open during the user's click, before the network request outlasts browser activation.
    const tab = window.open("", "_blank");
    try {
      if (tab) {
        tab.opener = null;
        tab.document.documentElement.lang = document.documentElement.lang;
        tab.document.documentElement.dir = document.documentElement.dir;
        tab.document.title = t("drive.copyDialog.creating");
        tab.document.body.textContent = tab.document.title;
      }
      if (!(await serverStatus(true))?.ok) throw new Error(t("drive.startTheWorkspaceServerPnpmServe"));
      const copy = await editUpload(file, kind, copyName);
      if (previewSnapshot !== undefined && kind === editors[0]) {
        // The new tab cannot see the viewer's in-memory conversion. Seed the copy's unit before opening it.
        try {
          await openForCollaboration(copy.id, previewSnapshot);
          filesChanged();
        } catch {
          // The copy still has its original bytes. Its editor can convert those on first open.
        }
      }
      if (!tab || tab.closed) {
        setCreated(copy);
        return;
      }
      tab.location.replace(new URL(filePath(copy), window.location.href).href);
      onClose();
    } catch (err) {
      tab?.close();
      setError(errorText(err));
    }
  }

  if (created)
    return (
      <Dialog title={t("drive.fileCopied")} className="dv-copy-dialog" onClose={onClose}>
        <p className="dv-copy-body">
          <UserText>{created.name}</UserText>
        </p>
        <div className="dialog-actions">
          <Button onClick={onClose}>{t("drive.close")}</Button>
          <Button variant="filled" href={filePath(created)} target="_blank" rel="noopener noreferrer" onClick={onClose}>
            {t("drive.openInNewTab")}
          </Button>
        </div>
      </Dialog>
    );

  return (
    <Dialog
      title={t("drive.copyDialog.title")}
      className="dv-copy-dialog"
      onClose={() => {
        if (!busy) onClose();
      }}
    >
      <form
        className="dv-copy-form"
        data-testid="drive-edit-copy-dialog"
        onSubmit={(event) => {
          event.preventDefault();
          void action.run("copy", create);
        }}
      >
        <p className="dv-copy-body">
          {t("drive.copyDialog.body", { name: embedded(file.name), app: productName(kind) })}
        </p>
        <label className="dv-copy-field">
          <span>{t("drive.copyDialog.nameLabel")}</span>
          <input
            type="text"
            value={name}
            dir="auto"
            disabled={busy}
            required
            onChange={(event) => setName(limitedInput(event, NAME_LENGTH))}
            onKeyDown={(event) => {
              if (event.key === "Enter" && composing(event)) event.preventDefault();
            }}
          />
        </label>
        {editors.length > 1 && (
          <div className="dv-copy-apps" role="radiogroup" aria-label={t("drive.copyDialog.appLabel")}>
            <span className="dv-copy-apps-label">{t("drive.copyDialog.appLabel")}</span>
            <div className="dv-copy-app-pills">
              {editors.map((editor) => (
                <button
                  key={editor}
                  type="button"
                  // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Each copy destination has a focusable radio card containing its own icon and description.
                  role="radio"
                  aria-checked={kind === editor}
                  className={`dv-copy-app-pill${kind === editor ? " active" : ""}`}
                  disabled={busy}
                  onClick={() => setKind(editor)}
                >
                  <ProductIcon kind={editor} size={18} />
                  <span>{productName(editor)}</span>
                </button>
              ))}
            </div>
          </div>
        )}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <Button disabled={busy} onClick={onClose}>
            {t("workspace.cancel")}
          </Button>
          <Button
            type="submit"
            variant="filled"
            data-testid="drive-edit-copy-confirm"
            {...action.button("copy", disabled)}
          >
            {t(busy ? "drive.copyDialog.creating" : "drive.copyDialog.confirm")}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

import { useEffect, useState } from "react";
import { getShellContribution, useShellContribution } from "./frames/shell-store";
import { Dialog } from "./home/dialogs";
import { useT } from "./i18n";
import { togglePanel, useAssistantAvailable } from "./panels";
import { composing } from "./text";
import { Button } from "./ui/Button";
import { shortcutText } from "./ui/menu";

export function WorkspaceShortcuts({ file }: { file: boolean }) {
  const t = useT();
  const assistant = useAssistantAvailable();
  const [shown, setShown] = useState(false);
  useEffect(() => {
    function press(event: KeyboardEvent) {
      if (
        event.defaultPrevented ||
        composing(event) ||
        event.altKey ||
        event.shiftKey ||
        !(event.ctrlKey || event.metaKey)
      )
        return;
      const key = event.key.toLowerCase();
      if (shown && key === "/") {
        event.preventDefault();
        if (!event.repeat) setShown(false);
        return;
      }
      if (shown || document.querySelector('dialog[open], [role="dialog"][aria-modal="true"]')) return;
      if (file) {
        const search = getShellContribution("onSearchShortcut");
        if (key !== "k" || !search) return;
        event.preventDefault();
        if (!event.repeat) search();
      } else if (key === "/") {
        event.preventDefault();
        if (!event.repeat) setShown(true);
      } else if (key === "j" && assistant) {
        event.preventDefault();
        if (!event.repeat) togglePanel("copilot");
      } else if (key === "k") {
        // A focused editor or an app with its own search box can claim the key first.
        const fields = document.querySelectorAll<HTMLInputElement>('input[type="search"], [role="search"] input');
        const field = Array.from(fields).find((input) => !input.disabled && input.getClientRects().length);
        event.preventDefault();
        if (field) {
          field.focus();
          field.select();
        } else if (!event.repeat) location.hash = "#/search";
      }
    }
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, [shown, assistant, file]);
  if (!shown) return null;
  return (
    <Dialog title={t("workspace.shortcuts.title")} className="ow-shortcuts" onClose={() => setShown(false)}>
      <ShortcutList assistant={assistant} />
      <div className="dialog-actions">
        <Button variant="text" className="text-button" onClick={() => setShown(false)}>
          {t("workspace.close")}
        </Button>
      </div>
    </Dialog>
  );
}

function ShortcutList({ assistant }: { assistant: boolean }) {
  const t = useT();
  const page = useShellContribution("shortcuts");
  const lines = [
    { label: t("workspace.search"), keys: "Mod+K" },
    { label: t("workspace.shortcuts.title"), keys: "Mod+/" },
    ...(assistant ? [{ label: t("workspace.shortcuts.assistant"), keys: "Mod+J" }] : []),
    ...(page ?? []),
  ];
  return (
    <dl>
      {lines.map(({ label, keys }) => (
        <div key={keys + label}>
          <dt>{label}</dt>
          <dd>
            <kbd dir="ltr">{shortcutText(keys)}</kbd>
          </dd>
        </div>
      ))}
    </dl>
  );
}

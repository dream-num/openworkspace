import type { EditorFrameProps } from "@open-workspace/client-core/frames/places";

/**
 * Slack's thin file editor frame (S4, docs/ui/slack/shell.md):
 * sits inside the full-width rounded sheet beneath the persistent 40px top bar and collapsible 70px rail.
 * Because `capabilities.fileFrameOwnsWorkspacePlaces` is `false`, `Editor.tsx` omits duplicated global
 * `panels` and `account` here and leaves them in the outer `AppShell`.
 */
export function EditorFrame({
  root,
  kind,
  phone,
  chrome = "full",
  floatingBar,
  menusHidden,
  printRestricted,
  home,
  name,
  fileActions,
  access,
  back,
  saveState,
  menus,
  actions,
  panels,
  account,
  toolbar,
  error,
  status,
  canvas,
  overlays,
}: EditorFrameProps) {
  const floating = !phone && chrome === "floating";
  const chromeClass = !phone && chrome !== "full" ? ` editor-${chrome}` : "";
  return (
    <main
      ref={root}
      className={`editor-shell editor-${kind} editor-${phone ? "mobile" : "desktop"}${chromeClass} ${menusHidden ? "menus-hidden" : ""}`}
      data-print-restricted={printRestricted || undefined}
    >
      {!floating && (
        <header className="editor-header">
          {home}
          <div className="editor-titleblock">
            <div className="editor-titlerow">
              {name}
              {fileActions}
              {access}
              {saveState}
            </div>
            {menus}
          </div>
          <div className="editor-header-actions">
            {back}
            {actions}
            {panels}
            {account}
          </div>
        </header>
      )}
      {toolbar}
      {error}
      {status}
      {floating ? (
        <div className="editor-stage">
          {canvas}
          {floatingBar}
        </div>
      ) : (
        canvas
      )}
      {overlays}
    </main>
  );
}

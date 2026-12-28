import type { OfficeKind } from "./kinds";
import type { EditorSession } from "./session";

export type FormatTarget = "page" | "text" | "shape" | "table" | "image" | "chart" | "drawing";

export function formatTarget(session: EditorSession): FormatTarget {
  if (session.selectedShape?.()) return "shape";
  return session.selectedObject?.() ?? (session.hasTextTarget?.() ? "text" : "page");
}

export function blocksText(target: FormatTarget) {
  return target === "image" || target === "chart" || target === "drawing";
}

const formattingKeys = {
  KeyB: "bold",
  KeyI: "italic",
  KeyU: "underline",
  "Shift+KeyX": "strikethrough",
  "Shift+KeyL": "left",
  "Shift+KeyE": "center",
  "Shift+KeyR": "right",
} as const;

export type FormatKey = (typeof formattingKeys)[keyof typeof formattingKeys];

// Workspace shortcuts whose SDK binding is absent or runs a different command.
const menuKeys: Record<string, string> = {
  KeyO: "Mod+O",
  KeyP: "Mod+P",
  Slash: "Mod+/",
  Backslash: "Mod+\\",
  "Shift+KeyH": "Mod+Shift+H",
  "Alt+KeyM": "Mod+Alt+M",
  "Shift+KeyP": "Mod+Shift+P",
  "Shift+Period": "Mod+Shift+.",
  "Shift+Comma": "Mod+Shift+,",
  BracketLeft: "Mod+[",
  BracketRight: "Mod+]",
  "Shift+Digit9": "Mod+Shift+9",
  "Alt+KeyF": "Mod+Alt+F",
  "Shift+KeyV": "Mod+Shift+V",
  "Alt+KeyV": "Mod+Alt+V",
  "Alt+KeyT": "Mod+Alt+T",
  "Alt+KeyG": "Mod+Alt+G",
  "Alt+Shift+KeyG": "Mod+Alt+Shift+G",
  "Alt+Shift+KeyB": "Mod+Alt+Shift+B",
  Enter: "Mod+Enter",
  KeyD: "Mod+D",
  KeyF: "Mod+F",
  ArrowUp: "Mod+ArrowUp",
  ArrowDown: "Mod+ArrowDown",
  "Shift+ArrowUp": "Mod+Shift+ArrowUp",
  "Shift+ArrowDown": "Mod+Shift+ArrowDown",
};

function menuKey(event: KeyboardEvent, kind: OfficeKind) {
  if (!event.ctrlKey && !event.metaKey) {
    if (kind !== "sheet" || !event.shiftKey || event.altKey) return;
    if (event.code === "F11" || event.code === "F2") return "Shift+" + event.code;
    return;
  }
  const code = (event.altKey ? "Alt+" : "") + (event.shiftKey ? "Shift+" : "") + event.code;
  if (kind === "sheet" && code === "KeyK") return "Mod+K";
  if (kind === "slide" && code === "KeyM" && event.ctrlKey) return "Ctrl+M";
  return menuKeys[code];
}

/** Leave ordinary typing, clipboard commands and SDK text navigation with the focused editor. */
export function officeShortcuts(
  container: HTMLElement,
  kind: OfficeKind,
  session: EditorSession,
): NonNullable<EditorSession["handleShortcut"]> {
  return (event, invoke) => {
    if (!(event.ctrlKey || event.metaKey || event.shiftKey) || event.getModifierState("AltGraph")) return;
    const element = event.target;
    if (!(element instanceof Element)) return;
    if (element !== document.body && !container.contains(element)) return;
    if (element.closest('[role="dialog"], [role="menu"], [data-u-comp="sidebar"], [data-u-comp="sidebar-header"]'))
      return;
    const editor = element.closest('[data-u-comp="editor"]');
    // The Smart Tables canvas uses a hidden input to route grid keys, even outside cell editing.
    const grid = kind === "base" && element.matches('[data-u-comp="base-canvas-keyboard-input"]');
    if (!editor && !grid && element.closest('input, textarea, [contenteditable="true"], [role="textbox"]')) return;
    // The embedded Docs editor binds subscript and superscript even when PDF cannot save the change.
    if (
      kind === "pdf" &&
      editor &&
      !event.shiftKey &&
      !event.altKey &&
      (event.code === "Comma" || event.code === "Period")
    ) {
      event.preventDefault();
      event.stopImmediatePropagation();
      return;
    }
    const edit = session.formatShortcut && handleFormatShortcut(event, session, element);
    if (edit) return edit;
    if (event.defaultPrevented || event.repeat) return;
    const shortcut = menuKey(event, kind);
    if (!shortcut) return;
    // Let the focused text editor paste plain text without also pasting into the last grid range.
    if (
      kind === "sheet" &&
      shortcut === "Mod+Shift+V" &&
      (session.isCellEditing?.() || session.selectedShape?.()?.editing)
    ) {
      event.stopImmediatePropagation();
      return;
    }
    const moving = event.code === "ArrowUp" || event.code === "ArrowDown";
    if (moving && (kind !== "slide" || editor)) return;
    // A slide and an object on it use the same arrows. Never let a disabled object command move a slide.
    const group = moving ? (formatTarget(session) === "page" ? "slide" : "arrange") : undefined;
    if (!invoke(shortcut, group)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
  };
}

// These editor shortcuts otherwise fall through to the paragraph or range behind a drawing.
const rangeKeys = new Set([
  "Backslash",
  "BracketLeft",
  "BracketRight",
  "Period",
  "Comma",
  "Shift+KeyJ",
  "Shift+Period",
  "Shift+Comma",
  "Shift+Digit1",
  "Shift+Digit2",
  "Shift+Digit3",
  "Shift+Digit4",
  "Shift+Digit5",
  "Shift+Digit6",
  "Shift+Digit7",
  "Shift+Digit8",
  "Shift+Digit9",
]);

/** Only claim keys sent to the live canvas. Sidebar fields, dialogs and comments own their own shortcuts. */
function handleFormatShortcut(event: KeyboardEvent, session: EditorSession, element: Element) {
  if (!(event.ctrlKey || event.metaKey)) return;
  // A selected Slides chart can leave focus on the workbench itself.
  if (
    !element.matches('[data-u-comp="workbench-layout"]') &&
    !element.closest('[data-u-comp="editor"], [data-u-comp="render-canvas"]')
  )
    return;
  if (event.altKey) {
    if (!event.shiftKey && /^Digit[0-5]$/.test(event.code)) {
      const target = formatTarget(session);
      if (blocksText(target) || (target === "shape" && !session.selectedShape?.()?.editing)) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    }
    return;
  }
  const code = (event.shiftKey ? "Shift+" : "") + event.code;
  const key = Object.hasOwn(formattingKeys, code) ? formattingKeys[code as keyof typeof formattingKeys] : undefined;
  if (!key && !rangeKeys.has(code)) return;
  const target = formatTarget(session);
  // Keep native shortcuts for paragraphs, headers, footers and cell rich text.
  // The SDK has no range binding for the three alignment shortcuts shown in Sheets.
  let run: (() => unknown) | undefined;
  if (target === "page" && session.alignRange && (key === "left" || key === "center" || key === "right")) {
    if (!session.isCellEditing?.()) run = () => session.alignRange?.(key);
  } else if (target === "shape" || target === "text" || (target === "table" && session.hasTextTarget)) {
    if (key) run = () => session.formatShortcut?.(key);
    else if (target !== "shape" || session.selectedShape?.()?.editing) return;
  } else if (!blocksText(target)) {
    return;
  }
  event.preventDefault();
  event.stopImmediatePropagation();
  if (!event.repeat) return run;
}

/*
 * The frame around an open file when the program that shows the page draws it itself (DT5): the desktop client draws
 * an editor's name, menus and toolbar with its own components, and the page draws the document. Both sides speak
 * through messages of the page's own window. The page says what there is and how it stands, and does what it is told,
 * with the entries and the rights it would have used itself. A client that asks for nothing gets the page's own frame.
 */

/**
 * The version of these messages. A client writes the one it speaks on the document's element (`data-editor-chrome`)
 * before the page starts. A page that speaks another keeps its own frame, and the client draws none until it is told
 * of one: either side may be older.
 */
export const EDITOR_CHROME = 1;
/** The key of a message's data under which the page speaks, and the one under which it is spoken to. */
export const EDITOR_SAYS = "openWorkspaceEditor";
export const EDITOR_HEARS = "openWorkspaceFrame";

/** One entry of a menu, in the person's language. `null` between two entries is a line. */
export interface ChromeItem {
  id: string;
  label: string;
  /** A name of `ChromeIcons`, or `kind:<file kind>` for a product's own mark. */
  icon?: string;
  /** As it is printed: "⌘Z". */
  shortcut?: string;
  /** A second line that explains the entry. */
  note?: string;
  /** Present for an entry with a state. */
  checked?: boolean;
  /** Why it cannot be chosen now. Absent when it can. */
  off?: string;
  /** What stands under it. */
  items?: ChromeEntry[];
  /** How `items` are laid out: as a list, in threes as pictures of list styles, or in one row. */
  layout?: ChromeLayout;
  /** The marks of the three levels of a list style, which stand for its label. */
  preview?: readonly [string, string, string];
  /** What it opens instead of `items`: rows and columns to choose, or something only the page can show. */
  panel?: ChromePanel;
  /** Of an entry that was searched for: the menus it stands under. */
  path?: string;
}
export type ChromeEntry = ChromeItem | null;
export type ChromeLayout = "list" | "grid" | "row";
export type ChromePanel = "table" | "page";

/** One choice of a list in the toolbar. A style's name is written in the style. */
export interface ChromeOption {
  value: string;
  label: string;
  size?: number;
  weight?: number;
  italic?: true;
  /** In the quieter color of secondary text. */
  quiet?: true;
  family?: string;
}

/** One control of the toolbar or of the actions beside the name: what it is, apart from how it stands. */
export type ChromeTool = { id: string; label: string; shortcut?: string } & (
  | { type: "button"; icon?: string; /** Show the label too. */ named?: true }
  | { type: "select"; placeholder: string; options: ChromeOption[]; width?: number }
  | { type: "stepper"; min: number; max: number; decrease: string; increase: string }
  | { type: "color"; icon?: string; reset?: string; custom: string }
  /**
   * `text` in place of the icon, or beside it where there are both. With `primary` its button does the usual thing, and
   * an arrow opens the list. `arrow` is the small triangle that stands beside some of the others.
   */
  | {
      type: "menu";
      icon?: string;
      text?: string;
      arrow?: true;
      primary?: true;
      layout?: ChromeLayout;
      panel?: ChromePanel;
    }
);

/** How a control stands at the selection. */
export interface ChromeState {
  /** Why it cannot be used now. */
  off?: string;
  /** Whether its format is on. */
  on?: true;
  /** The value of a list, a number or a color. */
  value?: string | number;
  /** The icon it shows now, where that follows the selection. */
  icon?: string;
}

/** What stands over the document. */
export interface ChromeHead {
  file: { id: string; name: string; kind: string; starred: boolean };
  /** What this person may do with it. Absent: why not. */
  off: { rename?: string; move?: string; share?: string; history?: string };
  /** Which of the page's own buttons the editor has. */
  has: { history: boolean; comments: boolean };
  save: { state: "saved" | "saving" | "connecting" | "error"; text: string } | null;
  /** What has to be known about the file: that it can only be read, or that an AI wrote in it. */
  badges: { id: string; text: string; hint: string }[];
  /** Who else is in the file. */
  people: { id: string; name: string; picture?: string }[];
  menus: { id: string; label: string }[];
  /** The product's own prominent actions, such as starting a slideshow. */
  actions: ChromeTool[];
}

/** The icons by name, each a path in Material Symbols' view box (`0 -960 960 960`). */
export type ChromeIcons = Record<string, string>;
/** The icons of what no message names, as every frame has it: the star, the way to another folder, whether it is saved,
 *  the history, the comments, sharing, the search of the menus, and what hides them. */
export const CHROME_OWN_ICONS = [
  "Star",
  "StarFilled",
  "FolderInput",
  "CloudCheck",
  "CloudUpload",
  "CircleAlert",
  "Eye",
  "MessageSquareText",
  "History",
  "Lock",
  "UserPlus",
  "Link",
  "Ellipsis",
  "Search",
  "ChevronUp",
  "ChevronDown",
  "Minus",
  "Plus",
  "Check",
] as const;

/** What the page says. */
export type ChromeSaid =
  /** `null`: there is no document, or it is shown without a frame. */
  | { kind: "head"; head: ChromeHead | null }
  /** The toolbar in its groups, with the search's name and the colors every color control offers. */
  | { kind: "tools"; groups: ChromeTool[][]; colors: string[][]; side: ChromeTool[] }
  /** How the controls of the toolbar and of the head's actions stand, by id. One that is not named has no state. */
  | { kind: "states"; states: Record<string, ChromeState> }
  /** Said before the first message that names them. Those of what every frame has itself come before the head, in the
   *  drawing for a small size: `CHROME_OWN_ICONS`. */
  | { kind: "icons"; icons: ChromeIcons }
  /** The answer to `list` and `find`. */
  | { kind: "list"; ask: number; entries: ChromeEntry[] }
  /** The person chose File › Rename: the frame holds the name. */
  | { kind: "rename" }
  /** Keys for something that the frame holds, pressed in the document: the search of the menus (Alt+/), or the menus
   *  that go away and come back (Ctrl+Shift+F). */
  | { kind: "keys"; of: "search" | "hide" };

/** What the page's own buttons do. `save` tries again after a failure. */
export type ChromeAct = "star" | "move" | "share" | "link" | "history" | "comments" | "save";

/** What the page is told. */
export type ChromeCommand =
  /** Say everything again: whoever draws the frame has just come. */
  | { do: "say" }
  /** What stands in a menu (`in: "menu"`) or a control (`in: "tool"`) now. */
  | { do: "list"; ask: number; in: "menu" | "tool"; id: string }
  /** The entries of the menus whose name holds this text. */
  | { do: "find"; ask: number; text: string }
  /** An entry of the menus. */
  | { do: "run"; id: string }
  /** A control: its button, the value that was chosen, a color, or none (`reset`). */
  | { do: "press"; id: string }
  | { do: "choose"; id: string; value: string }
  | { do: "step"; id: string; value: number }
  | { do: "reset"; id: string }
  /** An entry in the list of a control. */
  | { do: "pick"; id: string; item: string }
  /** The size of a table, chosen in an entry of the menus or in a control. */
  | { do: "table"; in: "menu" | "tool"; id: string; rows: number; columns: number }
  /** Show what only the page can, at this distance from its left edge. */
  | { do: "panel"; in: "menu" | "tool"; id: string; x: number }
  | { do: "rename"; name: string }
  | { do: ChromeAct };

const text = (value: unknown, most = 200): value is string => typeof value === "string" && value.length <= most;
const count = (value: unknown, least: number, most: number): value is number =>
  typeof value === "number" && Number.isFinite(value) && value >= least && value <= most;
const place = (value: unknown): value is "menu" | "tool" => value === "menu" || value === "tool";

/** A command as it arrived, or nothing when it is none. A frame of the page's may send messages as well. */
export function readChromeCommand(given: unknown): ChromeCommand | undefined {
  if (typeof given !== "object" || given === null) return undefined;
  const {
    do: act,
    id,
    ask,
    in: where,
    text: words,
    value,
    item,
    rows,
    columns,
    x,
    name,
  } = given as Record<string, unknown>;
  switch (act) {
    case "say":
    case "star":
    case "move":
    case "share":
    case "link":
    case "history":
    case "comments":
    case "save":
      return { do: act };
    case "list":
      return count(ask, 0, Number.MAX_SAFE_INTEGER) && place(where) && text(id)
        ? { do: act, ask, in: where, id }
        : undefined;
    case "find":
      return count(ask, 0, Number.MAX_SAFE_INTEGER) && text(words) ? { do: act, ask, text: words } : undefined;
    case "run":
    case "press":
    case "reset":
      return text(id) ? { do: act, id } : undefined;
    case "choose":
      return text(id) && text(value, 1000) ? { do: act, id, value } : undefined;
    case "step":
      return text(id) && count(value, -1e6, 1e6) ? { do: act, id, value } : undefined;
    case "pick":
      return text(id) && text(item) ? { do: act, id, item } : undefined;
    case "table":
      return place(where) &&
        text(id) &&
        count(rows, 1, 100) &&
        count(columns, 1, 100) &&
        Number.isInteger(rows) &&
        Number.isInteger(columns)
        ? { do: act, in: where, id, rows, columns }
        : undefined;
    case "panel":
      return place(where) && text(id) && count(x, 0, 20_000) ? { do: act, in: where, id, x } : undefined;
    case "rename":
      return text(name, 2000) ? { do: act, name } : undefined;
    default:
      return undefined;
  }
}

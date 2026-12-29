import { Menu } from "@base-ui/react/menu";
import {
  CHROME_OWN_ICONS,
  EDITOR_CHROME,
  EDITOR_HEARS,
  EDITOR_SAYS,
  readChromeCommand,
} from "@open-workspace/core/editor-chrome";
import type {
  ChromeAct,
  ChromeCommand,
  ChromeEntry,
  ChromeHead,
  ChromeIcons,
  ChromeItem,
  ChromeOption,
  ChromePanel,
  ChromeSaid,
  ChromeState,
  ChromeTool,
} from "@open-workspace/core/editor-chrome";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import type { EditorFrameProps } from "../frames/places";
import { translate, translateText } from "../i18n";
import type { Locale } from "../i18n";
import { composing } from "../text";
import {
  Check,
  ChevronDown,
  ChevronUp,
  CircleAlert,
  CloudCheck,
  CloudUpload,
  Ellipsis,
  Eye,
  FolderInput,
  History,
  Link,
  Lock,
  MessageSquareDiff,
  MessageSquareText,
  Minus,
  Pencil,
  Plus,
  Search,
  Star,
  StarFilled,
  UserPlus,
} from "../ui/icons";
import { entryLabel, groupLabel, isAvailable, reasonFor, reasonText, shortcutText } from "../ui/menu";
import type { MenuAction, MenuEntry, MenuGroup } from "../ui/menu";
import { Entries, flattenMenuGroups } from "../ui/MenuBar";
import { menuIcon } from "../ui/menuIcons";
import { palette } from "../ui/palette";
import { symbolPath } from "../ui/symbol";
import { findChosen, findCommands, foundPanel } from "../ui/Toolbar";
import type { ToolEntry, ToolMenuAction } from "../ui/Toolbar";
import type { EditorContext } from "./session";

/*
 * The frame around an editor when the program that shows the page draws it itself, as the desktop client does (DT5):
 * the contract is platform/core/src/editor-chrome.ts. The page draws the document and what stands over it, says what
 * the menus and the toolbar hold, and runs the entries it is told to. What an entry does, whether it can be chosen
 * and why not come from the same menus and tools as in the page's own frame.
 */

/** Whether the program around this page draws the frame. It says so before the page starts, and in this version. */
export const drawnOutside = () => document.documentElement.dataset.editorChrome === String(EDITOR_CHROME);

/**
 * WebKit answers "auto" to the first question for the size of an element that has only just come into the page. Univer's
 * engine takes the size of its canvas' room that way as soon as the canvas is in it, has none, and Slides then draws the
 * slide half a page away from its place for as long as it is open (Univer 1.7.0, WebKit 26). An element that was asked
 * for its box has a size.
 */
function answerFirstSizes() {
  const ask = window.getComputedStyle;
  window.getComputedStyle = (element, part) => {
    if (element.lastElementChild instanceof HTMLCanvasElement) element.getBoundingClientRect();
    return ask.call(window, element, part);
  };
}
if (drawnOutside()) answerFirstSizes();

type Context = EditorContext;
type Tool = Exclude<ToolEntry<Context>, "separator">;
type ToolMenu = Extract<Tool, { type: "menu" }>;

/** Between an entry of the menus and what was found in the panel it opens, in the id the frame gets of both. */
const WITHIN = "#";
/** The editing mode of a document, which has no entry of its own in the toolbar. */
const MODE = "editing-mode";

/** The icons of what every frame has itself. The frame asks for them by name alone, so each stands here. */
const OWN: Record<(typeof CHROME_OWN_ICONS)[number], MenuAction<Context>["icon"]> = {
  Star,
  StarFilled,
  FolderInput,
  CloudCheck,
  CloudUpload,
  CircleAlert,
  Eye,
  MessageSquareText,
  History,
  Lock,
  UserPlus,
  Link,
  Ellipsis,
  Search,
  ChevronUp,
  ChevronDown,
  Minus,
  Plus,
  Check,
};

/** What the shell tells the frame about, with what the frame's own buttons do. */
export interface Outside {
  /** Absent while the file opens, and where it is shown without a frame. */
  shown:
    | false
    | {
        head: Omit<ChromeHead, "menus" | "actions">;
        menus: MenuGroup<Context>[];
        /** Every command, as the search of the menus finds it. */
        searchable: MenuGroup<Context>[];
        tools: ToolEntry<Context>[];
        actions: ToolEntry<Context>[];
        modes: boolean;
        /** One button for all menus, in products that keep the SDK's own tools. */
        single: false | string;
        /** Absent while the document opens: there are no menus yet. */
        context: Context | undefined;
      };
  locale: Locale;
  /** The namespace of the app's messages. */
  messages: string;
  run(action: () => unknown): void;
  rename(name: string): void;
  act: Record<ChromeAct, () => unknown>;
}

/** Speaks for the shell. Answers what the page itself still has to draw: a panel that only it can show. */
export function useOutside(active: boolean, given: Outside): ReactNode {
  const now = useRef(given);
  useLayoutEffect(() => {
    now.current = given;
  });
  const last = useRef<{ head?: string; tools?: string; states?: string; icons: Set<string> }>({ icons: new Set() });
  const [panel, setPanel] = useState<{
    x: number;
    menu: boolean;
    draw: (now: Outside, close: () => void) => ReactNode;
  }>();

  const say = (said: ChromeSaid, icons: ChromeIcons = {}) => {
    const fresh = Object.entries(icons).filter(([name]) => !last.current.icons.has(name));
    for (const [name] of fresh) last.current.icons.add(name);
    if (fresh.length) post({ kind: "icons", icons: Object.fromEntries(fresh) });
    post(said);
  };
  const tell = () => {
    const words = describe(now.current);
    const { shown } = now.current;
    if (shown) words.own();
    const head: ChromeHead | null = shown
      ? { ...shown.head, menus: words.menus(), actions: words.tools(shown.actions).flat() }
      : null;
    const tools = shown
      ? { groups: words.tools(shown.tools), colors: palette, side: shown.modes ? [words.mode()] : [] }
      : { groups: [], colors: [], side: [] };
    const states = shown ? words.states([...shown.tools, ...shown.actions]) : {};
    // Most moves of the selection change how a few controls stand, and nothing of what they are.
    for (const [kind, said] of [
      ["head", { kind: "head", head }],
      ["tools", { kind: "tools", ...tools }],
      ["states", { kind: "states", states }],
    ] as const) {
      const text = JSON.stringify(said);
      if (last.current[kind] === text) continue;
      last.current[kind] = text;
      say(said, words.icons);
    }
  };
  useEffect(() => {
    if (active) tell();
  });
  useEffect(() => {
    if (!active) return;
    const hear = (event: MessageEvent) => {
      // Only this window's own: a frame in the page has another source.
      if (event.source !== window || event.origin !== window.location.origin) return;
      const command = readChromeCommand((event.data as Record<string, unknown> | null)?.[EDITOR_HEARS]);
      if (command) obey(command);
    };
    const obey = (command: ChromeCommand) => {
      if (command.do === "say") {
        last.current = { icons: new Set() };
        tell();
        return;
      }
      const { shown, run, act, rename } = now.current;
      if (!shown) return;
      const words = describe(now.current);
      const context = shown.context!;
      setPanel(undefined);
      switch (command.do) {
        case "list":
          return say(
            {
              kind: "list",
              ask: command.ask,
              entries: command.in === "menu" ? words.menu(command.id) : words.list(command.id),
            },
            words.icons,
          );
        case "find":
          return say({ kind: "list", ask: command.ask, entries: words.find(command.text) }, words.icons);
        case "rename":
          return rename(command.name);
        case "run": {
          const entry = findEntry(
            [...shown.menus, ...shown.searchable].flatMap((group) => group.entries),
            command.id,
          );
          if (entry?.run && isAvailable(entry, context)) run(() => entry.run!(context));
          return;
        }
        case "table":
        case "panel": {
          const [id, target] = command.id.split(WITHIN);
          const entry =
            command.in === "menu"
              ? findEntry(
                  [...shown.menus, ...shown.searchable].flatMap((group) => group.entries),
                  id,
                )
              : menuTool(id);
          if (!entry || entry.blocked?.(context)) return;
          if (command.do === "table") {
            if (entry.table) run(() => entry.table!(context, command.rows, command.columns));
          } else if (command.in === "tool") {
            const tool = menuTool(id);
            if (tool?.panel)
              setPanel({
                x: command.x,
                menu: false,
                draw: ({ shown: here }, close) => tool.panel!((here && here.context) || context, close),
              });
          } else {
            // As the menus have it when it is drawn: what is selected decides what stands in it.
            setPanel({
              x: command.x,
              menu: true,
              draw: ({ shown: here, locale, messages, run: act }, close) => {
                if (!here || !here.context) return null;
                const current = here.context;
                const chosen = [here.menus, here.searchable]
                  .map((menus) => findChosen(menus, current, messages, locale, { id, target }))
                  .find(Boolean);
                return (
                  chosen &&
                  foundPanel(chosen, current, close, (entries) => (
                    <Entries
                      entries={entries}
                      context={current}
                      run={act}
                      close={close}
                      locale={locale}
                      messages={messages}
                    />
                  ))
                );
              },
            });
          }
          return;
        }
        case "press":
        case "choose":
        case "step":
        case "reset":
        case "pick": {
          const tool = toolOf(command.id);
          if (!tool || ("blocked" in tool && tool.blocked?.(context))) return;
          if (command.do === "press" && tool.type === "button" && tool.run) run(() => tool.run!(context));
          if (command.do === "press" && tool.type === "menu" && tool.primary) run(() => tool.primary!(context));
          if (
            command.do === "choose" &&
            tool.type === "select" &&
            tool.options.some((option) => option.value === command.value)
          )
            run(() => tool.run(context, command.value));
          if (command.do === "choose" && tool.type === "color" && /^#[0-9a-f]{6}$/i.test(command.value))
            run(() => tool.run(context, command.value));
          if (command.do === "step" && tool.type === "stepper")
            run(() => tool.run(context, Math.min(tool.max, Math.max(tool.min, command.value))));
          if (command.do === "reset" && tool.type === "color" && tool.reset) run(() => tool.reset!.run(context));
          if (command.do === "pick" && tool.type === "menu") {
            const item = tool.entries?.find(
              (one): one is ToolMenuAction<Context> => one !== "separator" && one.id === command.item,
            );
            if (item && !item.blocked?.(context)) run(() => item.run(context));
          }
          return;
        }
        default:
          run(() => act[command.do]());
      }
    };
    const toolOf = (id: string) => {
      const { shown } = now.current;
      return shown
        ? [...shown.tools, ...shown.actions].find((tool): tool is Tool => tool !== "separator" && tool.id === id)
        : undefined;
    };
    const menuTool = (id: string): ToolMenu | undefined => {
      const tool = toolOf(id);
      return tool?.type === "menu" ? tool : undefined;
    };
    // The document has the keyboard, and the frame what these keys are for.
    const keys = (event: KeyboardEvent) => {
      if (composing(event)) return;
      const of =
        event.altKey && event.code === "Slash"
          ? "search"
          : (event.ctrlKey || event.metaKey) && event.shiftKey && event.code === "KeyF"
            ? "hide"
            : undefined;
      if (!of) return;
      event.preventDefault();
      post({ kind: "keys", of });
    };
    window.addEventListener("message", hear);
    window.addEventListener("keydown", keys);
    return () => {
      window.removeEventListener("message", hear);
      window.removeEventListener("keydown", keys);
      last.current = { icons: new Set() };
      post({ kind: "head", head: null });
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [active]);
  if (!panel) return null;
  const marks = given.shown ? given.shown.menus.find((group) => group.triggerData)?.triggerData : undefined;
  return (
    <PagePanel key={panel.x} x={panel.x} menu={panel.menu} marks={marks} close={() => setPanel(undefined)}>
      {panel.draw(given, () => setPanel(undefined))}
    </PagePanel>
  );
}

/** The person chose to rename the file in one of the page's own menus: the frame has the name. */
export const askForName = () => post({ kind: "rename" });

const post = (said: ChromeSaid) => window.postMessage({ [EDITOR_SAYS]: said }, window.location.origin);

/** A panel of the page's under the frame's button, which has no place in the page to stand at. */
function PagePanel({
  x,
  menu,
  marks,
  close,
  children,
}: {
  x: number;
  /** It stands under an entry of the menus and can hold entries, and not under a control. */
  menu: boolean;
  marks: MenuGroup<Context>["triggerData"];
  close: () => void;
  children: ReactNode;
}) {
  // The frame can be wider than the page. A panel keeps to what it stands under, so that has to be in the page.
  const anchor = useMemo(
    () => ({ getBoundingClientRect: () => new DOMRect(Math.min(x, window.innerWidth - 8), 4, 0, 0) }),
    [x],
  );
  return (
    <Menu.Root
      defaultOpen
      modal={false}
      onOpenChange={(open) => {
        if (!open) close();
      }}
    >
      <Menu.Portal>
        <Menu.Positioner anchor={anchor} className="ow-layer" side="bottom" align="start" collisionPadding={8}>
          <Menu.Popup {...marks} className={`${menu ? "ow-menu" : "ow-popup"} ow-menu-panel editor-outside-panel`}>
            {children}
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}

/** What the page draws then: the document, what is wrong with it, and what stands over it. */
export function OutsideEditorFrame({
  root,
  kind,
  chrome = "full",
  printRestricted,
  error,
  status,
  canvas,
  overlays,
}: EditorFrameProps) {
  return (
    <main
      ref={root}
      className={`editor-shell editor-${kind} editor-desktop editor-outside`}
      data-chrome={chrome}
      data-print-restricted={printRestricted || undefined}
    >
      {error}
      {status}
      {canvas}
      {overlays}
    </main>
  );
}

export function findEntry<C>(entries: MenuEntry<C>[], id: string): MenuAction<C> | undefined {
  for (const entry of entries) {
    if (entry === "separator") continue;
    if (entry.id === id) return entry;
    const nested = entry.children && findEntry(entry.children, id);
    if (nested) return nested;
  }
}

/** Puts the menus and tools as they are now into the frame's words. */
function describe({ shown, locale, messages }: Outside) {
  const icons: ChromeIcons = {};
  const t = (id: string) => translate(id, locale);
  const tl = (key: string, english: string) => translateText(`${messages}.menu.${key}`, english, locale);
  const icon = (drawn: MenuAction<Context>["icon"]): { icon?: string } => {
    const name = drawn && "displayName" in drawn ? drawn.displayName : undefined;
    if (!drawn || !name) return {};
    const path = symbolPath(drawn);
    if (path) icons[name] = path;
    return path || name.startsWith("kind:") ? { icon: name } : {};
  };
  const shortcut = (keys: string | undefined) => (keys ? { shortcut: shortcutText(keys) } : {});
  const panelOf = (entry: { table?: unknown; panel?: unknown }): { panel?: ChromePanel } =>
    entry.table ? { panel: "table" } : entry.panel ? { panel: "page" } : {};
  const context = shown ? shown.context : undefined;

  const entry = (one: MenuAction<Context>): ChromeItem => ({
    id: one.id,
    label: entryLabel(messages, one, locale, context!),
    ...icon(one.icon ?? menuIcon(one.id)),
    ...shortcut(one.shortcut),
    ...panelOf(one),
    ...(one.checked ? { checked: Boolean(one.checked(context!)) } : {}),
    ...(isAvailable(one, context!) ? {} : { off: reasonText(one, locale, context!) }),
    ...(one.preview ? { preview: one.preview } : {}),
    ...(one.children ? { items: entries(one.children), ...(one.layout ? { layout: one.layout } : {}) } : {}),
  });
  const entries = (all: readonly MenuEntry<Context>[]): ChromeEntry[] =>
    all.map((one) => (one === "separator" ? null : entry(one)));
  const item = (one: ToolMenuAction<Context>): ChromeItem => {
    const variant = one.labelFor?.(context!);
    const why = one.blocked?.(context!);
    return {
      id: one.id,
      label: one.literal
        ? (variant?.label ?? one.label)
        : variant
          ? tl(`${one.id}.${variant.key}`, variant.label)
          : tl(one.id, one.label),
      ...icon(one.icon),
      ...shortcut(one.shortcut),
      ...(one.checked ? { checked: Boolean(one.checked(context!)) } : {}),
      ...(why ? { off: reasonFor(why, locale) } : {}),
      ...(one.preview ? { preview: one.preview } : {}),
    };
  };
  const tool = (one: Tool): ChromeTool => {
    const own = { id: one.id, label: tl(one.id, one.label), ...("shortcut" in one ? shortcut(one.shortcut) : {}) };
    switch (one.type) {
      case "button":
        return { ...own, type: "button", ...icon(one.icon), ...(one.showLabel ? { named: true } : {}) };
      case "select":
        return {
          ...own,
          type: "select",
          placeholder: one.placeholder ? tl(`${one.id}.placeholder`, one.placeholder) : own.label,
          ...(one.width ? { width: one.width } : {}),
          options: one.options.map((option): ChromeOption => ({
            value: option.value,
            label: option.literal ? option.label : tl(`${one.id}.${option.value}`, option.label),
            ...look(option.style),
          })),
        };
      case "stepper":
        return {
          ...own,
          type: "stepper",
          min: one.min,
          max: one.max,
          decrease: tl(`${one.id}.decrease`, one.decrease),
          increase: tl(`${one.id}.increase`, one.increase),
        };
      case "color":
        return {
          ...own,
          type: "color",
          ...icon(one.icon),
          custom: t("workspace.custom"),
          ...(one.reset ? { reset: tl(`${one.id}.reset`, one.reset.label) } : {}),
        };
      case "menu":
        return {
          ...own,
          type: "menu",
          ...(one.text ? { text: one.text } : icon(one.icon)),
          ...(one.arrow ? { arrow: true } : {}),
          ...(one.primary ? { primary: true } : {}),
          ...(one.layout ? { layout: one.layout } : {}),
          ...panelOf(one),
        };
    }
  };
  const state = (one: Tool): ChromeState => {
    const why = "blocked" in one ? one.blocked?.(context!) : undefined;
    const missing = one.type === "button" && !one.run;
    const value =
      one.type === "select" || one.type === "stepper" || one.type === "color" ? one.value?.(context!) : undefined;
    const turned = one.type === "menu" && one.iconFor ? icon(one.iconFor(context!)) : {};
    return {
      ...(why
        ? { off: reasonFor(why, locale) }
        : missing
          ? { off: reasonFor((one as { reason?: Parameters<typeof reasonFor>[0] }).reason ?? "unsupported", locale) }
          : {}),
      ...("active" in one && one.active?.(context!) ? { on: true } : {}),
      ...(value === undefined || value === null ? {} : { value }),
      ...turned,
    };
  };
  const modes = (): ChromeItem[] =>
    (
      [
        ["editing", Pencil],
        ["suggesting", MessageSquareDiff],
        ["viewing", Eye],
      ] as const
    ).map(([mode, drawn]) => ({
      id: mode,
      label: t(`workspace.mode.${mode}`),
      note: t(`workspace.mode.${mode}.note`),
      checked: mode === "editing",
      ...icon(drawn),
      ...(mode === "editing" ? {} : { off: t("workspace.notSupportedByTheInstalledEditor") }),
    }));
  return {
    icons,
    own: () => {
      for (const name of CHROME_OWN_ICONS) icon(OWN[name]);
    },
    menus: () =>
      !shown || !shown.menus.length
        ? []
        : shown.single
          ? [{ id: "all", label: shown.single }]
          : shown.menus.map((group) => ({ id: group.id, label: groupLabel(messages, group, locale) })),
    menu(id: string): ChromeEntry[] {
      if (!shown) return [];
      if (shown.single) return entries(flattenMenuGroups(shown.menus));
      return entries(shown.menus.find((group) => group.id === id)?.entries ?? []);
    },
    list(id: string): ChromeEntry[] {
      if (id === MODE) return modes();
      const found = shown
        ? [...shown.tools, ...shown.actions].find(
            (one): one is ToolMenu => one !== "separator" && one.type === "menu" && one.id === id,
          )
        : undefined;
      return (found?.entries ?? []).map((one) => (one === "separator" ? null : item(one)));
    },
    find: (text: string): ChromeEntry[] =>
      !shown
        ? []
        : findCommands(shown.searchable, context!, messages, locale, text).map((found) => ({
            ...entry(found.action),
            items: undefined,
            label: found.label,
            path: found.path,
            ...(found.target
              ? { id: found.action.id + WITHIN + found.target, icon: undefined, ...icon(menuIcon(found.target)) }
              : {}),
          })),
    tools: (all: readonly ToolEntry<Context>[]) =>
      all
        .reduce<ChromeTool[][]>(
          (groups, one) => {
            if (one === "separator") groups.push([]);
            else groups[groups.length - 1].push(tool(one));
            return groups;
          },
          [[]],
        )
        .filter((group) => group.length),
    states: (all: readonly ToolEntry<Context>[]) =>
      Object.fromEntries(
        all
          .filter((one): one is Tool => one !== "separator")
          .map((one) => [one.id, state(one)] as const)
          .filter(([, one]) => Object.keys(one).length),
      ),
    mode: (): ChromeTool => ({
      id: MODE,
      label: t("workspace.editingMode"),
      type: "menu",
      ...icon(Pencil),
      text: t("workspace.editing"),
      arrow: true,
    }),
  };
}

/** The part of a style that a choice's name is written in. */
function look(style: CSSProperties | undefined): Partial<ChromeOption> {
  if (!style) return {};
  const size = typeof style.fontSize === "number" ? style.fontSize : Number.parseFloat(String(style.fontSize));
  const weight = Number(style.fontWeight);
  return {
    ...(size > 0 ? { size } : {}),
    ...(weight > 0 ? { weight } : {}),
    ...(style.fontStyle === "italic" ? { italic: true } : {}),
    ...(style.color === "var(--ow-color-on-surface-variant)" ? { quiet: true } : {}),
    ...(style.fontFamily ? { family: String(style.fontFamily) } : {}),
  };
}

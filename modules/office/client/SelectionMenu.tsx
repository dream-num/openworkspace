import { can } from "@open-workspace/client-core/model";
import { SlidersHorizontal } from "@open-workspace/client-core/ui/icons";
import type { MenuAction, MenuEntry } from "@open-workspace/client-core/ui/menu";
import type { SlideTableSelectionService } from "@univerjs-pro/slides-table-ui";
import {
  EDITOR_ACTIVATED,
  FOCUSING_SHAPE_TEXT_EDITOR,
  HorizontalAlign,
  IContextService,
  IUniverInstanceService,
  LocaleService,
  UniverInstanceType,
} from "@univerjs/core";
import type { DocumentDataModel, IDocumentBody, Injector, ITextStyle } from "@univerjs/core";
import { DocSelectionManagerService } from "@univerjs/docs";
import { getStyleInTextRange } from "@univerjs/docs-ui";
import { IDrawingManagerService } from "@univerjs/drawing";
import type { ITextRangeWithStyle } from "@univerjs/engine-render";
import {
  ComponentManager,
  connectInjector,
  IconManager,
  IMenuManagerService,
  IRibbonService,
  useObservable,
  useToolbarItemStatus,
} from "@univerjs/ui";
import type { IMenuItem, IMenuSchema, IValueOption } from "@univerjs/ui";
import { useMemo } from "react";
import type { ComponentType, ReactNode } from "react";
import type { Observable } from "rxjs";
import { PickerPanel } from "./NativeMenu";
import type { EditorContext, EditorSession, SelectionFormat } from "./session";

export interface SelectionTools {
  selectionTab(key: string): IMenuSchema | undefined;
}

export const shapeFormatTabs = {
  doc: "docs-shape-ui.ribbon.shape-format",
  sheet: "sheets-shape-ui.ribbon.shape-format",
  slide: "slides-ui.ribbon.shapeFormat",
};

/** The SDK finishes editing on an outside pointerdown, including a click in an unmarked portal. */
function selectionControls(container: HTMLElement, table?: SlideTableSelectionService) {
  const shell = container.closest(".editor-shell");
  function mark(event: MouseEvent) {
    if (!(event.target instanceof Element)) return;
    const control = event.target.closest('.ow-toolbar, .ow-menubar-button[data-group="format"], .ow-menu, .ow-popup');
    // Base UI mounts menu and picker popups outside the editor shell.
    if (!control || (!shell?.contains(control) && !control.closest(".ow-layer"))) return;
    // The slide cell editor checks for its own popup on click. Otherwise it commits and
    // clears the cell range before the menu command runs, leaving the whole table selected.
    const click = event.type === "click";
    if (click && table?.getSelection()?.kind !== "text") return;
    if (!click) table?.markTableInternalInteraction();
    const attribute = click ? "data-u-comp" : "data-u-editor-interaction-boundary";
    if (control.hasAttribute(attribute)) return;
    control.setAttribute(attribute, click ? "editor-ui-floating-toolbar-popup" : "true");
    setTimeout(() => control.removeAttribute(attribute), 0);
  }
  return (active: boolean) => {
    if (active) {
      window.addEventListener("pointerdown", mark, true);
      if (table) window.addEventListener("click", mark, true);
    } else {
      window.removeEventListener("pointerdown", mark, true);
      if (table) window.removeEventListener("click", mark, true);
    }
  };
}

export function selectionTextStyle(body: IDocumentBody, range: ITextRangeWithStyle, defaults: ITextStyle) {
  if (range.collapsed) return getStyleInTextRange(body, range, defaults);
  // The SDK includes the default in the largest size of a range. Use it only when no run sets a size.
  const { fs, ...rest } = defaults;
  const text = getStyleInTextRange(body, range, rest);
  return { ...text, fs: text.fs ?? fs };
}

export function paragraphAlignment(value?: HorizontalAlign): SelectionFormat["align"] {
  if (value === HorizontalAlign.CENTER) return "center";
  if (value === HorizontalAlign.RIGHT) return "right";
  if (value === HorizontalAlign.JUSTIFIED) return "justify";
  if (value === HorizontalAlign.LEFT) return "left";
}

/** Inline commands read the current document, which can be the text inside a shape or a cell. */
export function inlineTextFormat(injector: Injector) {
  const context = injector.get(IContextService);
  if (!context.getContextValue(FOCUSING_SHAPE_TEXT_EDITOR) && !context.getContextValue(EDITOR_ACTIVATED)) return;
  const doc = injector
    .get(IUniverInstanceService)
    .getCurrentUnitOfType<DocumentDataModel>(UniverInstanceType.UNIVER_DOC);
  const range = injector.get(DocSelectionManagerService).getActiveTextRange();
  const body = doc?.getBody();
  if (!doc || !body || !range) return;
  const text = selectionTextStyle(body, range, doc.getDocumentStyle().textStyle ?? {});
  const paragraph = body.paragraphs?.find((p) => p.startIndex >= range.startOffset);
  return {
    align: paragraphAlignment(paragraph?.paragraphStyle?.horizontalAlign),
    bold: Boolean(text.bl),
    italic: Boolean(text.it),
    underline: Boolean(text.ul?.s),
    strikethrough: Boolean(text.st?.s),
    font: text.ff ?? undefined,
    size: text.fs ?? undefined,
    textColor: text.cl?.rgb ?? undefined,
    highlightColor: text.bg?.rgb ?? undefined,
  };
}

/** The ribbon stays hidden. Its service filters contextual tabs and groups as the selection changes. */
export function selectionTools(
  injector: Injector,
  container?: HTMLElement,
  table?: SlideTableSelectionService,
): SelectionTools & Required<Pick<EditorSession, "watchSelection">> {
  let tabs: IMenuSchema[] = [];
  return {
    selectionTab: (key) => tabs.find((tab) => tab.key === key),
    watchSelection(listener) {
      if (!injector.has(IRibbonService)) return () => {};
      const controls = container && selectionControls(container, table);
      let inline = false;
      const sync = () =>
        controls?.(
          inline ||
            Boolean(table?.getSelection()) ||
            tabs.some((tab) => tab.key === "slides-table-ui.ribbon.tableDesign"),
        );
      const subscription = injector.get(IRibbonService).ribbon$.subscribe((current) => {
        tabs = current.filter((tab) => tab.contextual);
        sync();
        listener();
      });
      if (container) {
        if (table)
          subscription.add(
            table.selection$.subscribe(() => {
              sync();
              listener();
            }),
          );
        // Images and charts can take focus without contributing a contextual tab.
        if (injector.has(IDrawingManagerService))
          subscription.add(injector.get(IDrawingManagerService).focus$.subscribe(listener));
        const context = injector.get(IContextService);
        // Entering the inline editor can leave the same shape tab open.
        subscription.add(
          context.subscribeContextValue$(FOCUSING_SHAPE_TEXT_EDITOR).subscribe((active) => {
            inline = Boolean(active);
            sync();
            listener();
          }),
        );
        subscription.add(() => controls?.(false));
      }
      return () => subscription.unsubscribe();
    },
  };
}

type Session = EditorSession & SelectionTools & { injector: Injector };
type Render<S extends Session> = (entries: MenuEntry<EditorContext<S>>[]) => ReactNode;

// The shell asks for a synchronous snapshot on menu open. Univer's selection streams replay their current value.
function current<T>(source?: Observable<T>) {
  let value: T | undefined;
  source
    ?.subscribe((next) => {
      value = next;
    })
    .unsubscribe();
  return value;
}

function choicesFor<S extends Session>(session: S, item: IMenuItem, options: IValueOption[], selected: () => unknown) {
  const locale = session.injector.get(LocaleService);
  const command = ("selectionsCommandId" in item && item.selectionsCommandId) || item.commandId || item.id;
  return options.flatMap((choice, index): MenuAction<EditorContext<S>>[] => {
    const target = choice.commandId ?? choice.id ?? command;
    const text = typeof choice.label === "string" ? choice.label : choice.value?.toString();
    if (!text || !session.commands.has(target)) return [];
    return [
      {
        id: item.id + "." + index,
        label: locale.t(text),
        literal: true,
        checked: item.value$ ? () => choice.value !== undefined && choice.value === selected() : undefined,
        blocked: () => choice.disabled && "selection",
        run: () => {
          const params = typeof choice.params === "function" ? choice.params(choice.value) : choice.params;
          return session.commands.execute(target, params ?? { value: choice.value });
        },
      },
    ];
  });
}

/** Use the installed plugin's localized commands and selection rules even when its ribbon is hidden. */
export function ribbonActions<S extends Session>(session: S) {
  const { injector, commands } = session;
  const locale = injector.get(LocaleService);
  const items = new Map<string, IMenuSchema>();
  function collect(rows: IMenuSchema[]) {
    for (const row of rows) {
      if (row.item) items.set(row.key, row);
      if (row.children) collect(row.children);
    }
  }
  if (injector.has(IMenuManagerService)) collect(injector.get(IMenuManagerService).getMenuByPositionKey("ribbon"));
  return function action(id: string, key: string, label?: string): MenuAction<EditorContext<S>>[] {
    const row = items.get(key);
    const item = row?.item;
    if (!item) return [];
    const caption = label ?? itemCaption(item);
    if (!caption) return [];
    const command = item.commandId ?? item.id;
    const entry: MenuAction<EditorContext<S>> = {
      id,
      label: label ?? locale.t(caption),
      literal: !label,
      blocked: ({ file }) => {
        if (file && !can(file, "canEdit")) return "access";
        return (current(item.hidden$) || current(item.disabled$)) && "selection";
      },
    };
    if (row.children?.length) {
      entry.children = row.children.flatMap((child) => action(child.key, child.key));
    } else if ("selections" in item && item.selections) {
      const options = Array.isArray(item.selections) ? item.selections : (current(item.selections) ?? []);
      const { embedded } = rowControl(item, options);
      if (embedded) {
        const target = item.selectionsCommandId ?? command;
        const control: ComponentType<PanelProps> | undefined = injector.get(ComponentManager).get(embedded.name);
        if (!control || !commands.has(target)) return [];
        const Panel = connectInjector(control, injector);
        entry.panel = (_, close) => (
          <PickerPanel padded>
            <Panel
              {...embedded.props}
              ariaLabel={entry.label}
              onChange={(value) => {
                close();
                void commands.execute(target, { value });
              }}
            />
          </PickerPanel>
        );
      } else {
        entry.children = choicesFor(session, item, options, () => current(item.value$));
      }
    } else if (commands.has(command)) {
      if (item.activated$) entry.checked = () => Boolean(current(item.activated$));
      entry.run = () => commands.execute(command, typeof item.params === "function" ? item.params() : item.params);
    } else return [];
    return [entry];
  };
}

export function selectionMenu<S extends Session>(
  id: string,
  label: string,
  tabKey: string,
  omit: string[] = [],
  unsupported: string[] = [],
): MenuAction<EditorContext<S>> {
  return {
    id,
    label,
    blocked: ({ session, file }) => {
      if (file && !can(file, "canEdit")) return "access";
      if (id === "format.shape" && session.selectionTab("docs-shape-ui.ribbon.smart-art")) return "selection";
      return !session.selectionTab(tabKey) && "selection";
    },
    panelItems: (context) => {
      const { session } = context;
      const locale = session.injector.get(LocaleService);
      const groups = session.selectionTab(tabKey)?.children ?? [];
      return groups.flatMap((group) =>
        (group.children ?? []).flatMap(({ item, children }) => {
          if (
            !item ||
            omit.includes(item.id) ||
            unsupported.includes(item.id) ||
            current(item.hidden$) ||
            current(item.disabled$)
          )
            return [];
          const choices = "selections" in item ? item.selections : undefined;
          const options = Array.isArray(choices) ? choices : (current(choices) ?? []);
          const { embedded, control } = rowControl(item, options);
          if (options.length && !embedded && !children?.length) {
            const actions = choicesFor(session, item, options, () => current(item.value$));
            if (!actions.some((action) => !action.blocked?.(context))) return [];
          } else if (
            !children?.length &&
            !session.commands.has(item.commandId ?? item.id) &&
            !(control && session.injector.get(ComponentManager).get(control.name))
          )
            return [];
          const caption = itemCaption(item) ?? (control && panelLabels[control.name]);
          return caption ? [{ id: item.id, label: locale.t(caption), literal: true }] : [];
        }),
      );
    },
    panel: ({ session }, close, render) => {
      const groups = session.selectionTab(tabKey)?.children ?? [];
      return (
        <div className="office-selection-actions">
          {groups.map((group) => (
            <div key={group.key} className="office-selection-group">
              {group.children?.map(
                (row) =>
                  row.item &&
                  !omit.includes(row.item.id) && (
                    <SelectionRow
                      key={row.key}
                      item={row.item}
                      row={row}
                      group={group}
                      session={session}
                      render={render}
                      close={close}
                      unsupported={unsupported.includes(row.item.id)}
                    />
                  ),
              )}
            </div>
          ))}
        </div>
      );
    },
  };
}

// Controls that only draw an icon or gallery in the ribbon need their SDK caption in a vertical menu.
const panelLabels: Record<string, string> = {
  "DocHeaderFooterRibbonControl.insertion": "docs-ui.mobile.insert",
  "DocHeaderFooterRibbonControl.navigation": "docs-ui.headerFooter.navigation",
  "DocHeaderFooterRibbonControl.options": "docs-ui.headerFooter.options",
  "DocHeaderFooterRibbonControl.position": "docs-ui.headerFooter.position",
  "docs-shape-ui.ribbon.shape-format.wrapping-style": "docs-drawing-ui.image-text-wrap.title",
  "docs-shape-ui.shape-format.style-ribbon-control": "shape-editor-ui.shapeStyle",
  "docs-shape-ui.shape-format.text-ribbon-control": "shape-editor-ui.toolbar.typography",
  "docs-shape-ui.shape-format.formula-ribbon-control": "shape-editor-ui.formulaBinding.panelTitle",
  "sheets-shape-ui.shape-format.style-ribbon-control": "shape-editor-ui.shapeStyle",
  "sheets-shape-ui.shape-format.text-ribbon-control": "shape-editor-ui.toolbar.typography",
  "sheets-shape-ui.shape-format.formula-ribbon-control": "shape-editor-ui.formulaBinding.panelTitle",
  "slide.shape-format.style-ribbon-control": "shape-editor-ui.shapeStyle",
  "slide.shape-format.effects-ribbon-control": "shape-editor-ui.effects.title",
  "slide.shape-format.text-ribbon-control": "shape-editor-ui.toolbar.typography",
  "slide.shape-format.text-effects-ribbon-control": "shape-editor-ui.effects.textTitle",
  "slide.shape-format.formula-ribbon-control": "shape-editor-ui.formulaBinding.panelTitle",
  "slides-ui.merge-shapes-label": "slides-ui.merge.title",
};

function itemCaption(item: IMenuItem) {
  return (
    item.title ??
    item.tooltip ??
    panelLabels[item.id] ??
    (typeof item.label === "object" ? panelLabels[item.label.name] : undefined)
  );
}

function rowControl(item: IMenuItem, options: IValueOption[]) {
  const option = options.length === 1 ? options[0] : undefined;
  const embedded = typeof option?.label === "object" && !option.id ? option.label : undefined;
  const control = embedded ?? (typeof item.label === "object" ? item.label : undefined);
  return { option, embedded, control };
}

type PanelProps = { value?: unknown; onChange?: (value: unknown) => void; ariaLabel: string };
type RowProps<S extends Session> = {
  session: S;
  item: IMenuItem;
  row: IMenuSchema;
  group: IMenuSchema;
  render: Render<S>;
  close: () => void;
  unsupported?: boolean;
};

/** Use the SDK's own visibility, current value, labels, palettes and selection-dependent command parameters. */
function SelectionRow<S extends Session>({ session, item, row, group, render, close, unsupported }: RowProps<S>) {
  const status = useToolbarItemStatus(item);
  const { injector, commands } = session;
  const locale = injector.get(LocaleService);
  const command = item.commandId ?? item.id;
  const selectionCommand = ("selectionsCommandId" in item && item.selectionsCommandId) || command;
  const choices = "selections" in item ? item.selections : undefined;
  const liveChoices = useObservable(Array.isArray(choices) ? null : choices);
  const options: IValueOption[] = Array.isArray(choices) ? choices : (liveChoices ?? []);
  const { option, embedded, control } = rowControl(item, options);
  const components = injector.get(ComponentManager);
  const Panel = useMemo(() => {
    const component: ComponentType<PanelProps> | undefined = control && components.get(control.name);
    return component && connectInjector(component, injector);
  }, [components, control?.name]);
  if (status.hidden) return null;

  const caption = itemCaption(item) ?? (control && panelLabels[control.name]);
  const label = locale.t(caption ?? group.title ?? group.key);
  const icons = injector.get(IconManager);
  const Icon = typeof item.icon === "string" && icons.has(item.icon) ? icons.get(item.icon) : undefined;
  const entry: MenuAction<EditorContext<S>> = {
    id: item.id,
    label,
    literal: true,
    icon: Icon ? ({ size }: { size?: number }) => <Icon style={{ width: size, height: size }} /> : SlidersHorizontal,
    blocked: () => status.disabled && "selection",
  };
  if (unsupported) return render([{ ...entry, reason: "unsupported" }]);
  const nested = (renderChildren: Render<S>) =>
    row.children?.map(
      (child) =>
        child.item && (
          <SelectionRow
            key={child.key}
            session={session}
            item={child.item}
            row={child}
            group={group}
            render={renderChildren}
            close={close}
          />
        ),
    );
  if (row.children?.length && !embedded) {
    entry.panel = (_, __, renderChildren) => <div className="office-selection-actions">{nested(renderChildren)}</div>;
  } else if (options.length && !embedded) {
    entry.children = choicesFor(session, item, options, () => status.value);
  } else if (Panel) {
    entry.panel = (_, __, renderChildren) => (
      <PickerPanel padded>
        <Panel
          {...control?.props}
          value={status.value}
          ariaLabel={label}
          onChange={
            embedded && commands.has(selectionCommand)
              ? (value) => {
                  close();
                  const params =
                    typeof option?.params === "function" ? option.params(value as string | number) : option?.params;
                  return commands.execute(selectionCommand, params ?? { value });
                }
              : undefined
          }
        />
        {nested(renderChildren)}
      </PickerPanel>
    );
  } else if (commands.has(command)) {
    if (item.activated$) entry.checked = () => status.activated;
    entry.run = () => {
      const params = typeof item.params === "function" ? item.params() : item.params;
      return commands.execute(command, params);
    };
  } else return null;
  return render([entry]);
}

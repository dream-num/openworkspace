import { useSession } from "@open-workspace/client-core/account";
import { useMinute, widgetSource, widgetText, WidgetHostContext } from "@open-workspace/client-core/desk";
import type { WidgetHost, WidgetReport } from "@open-workspace/client-core/desk";
import { translateText, useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDate } from "@open-workspace/client-core/model";
import { Button } from "@open-workspace/client-core/ui/Button";
import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  Check,
  CloudCheck,
  CloudUpload,
  Ellipsis,
  Eye,
  LayoutGrid,
  LayoutTemplate,
  Minus,
  Plus,
} from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Menu } from "@open-workspace/client-core/ui/Menu";
import type { MenuEntry } from "@open-workspace/client-core/ui/Menu";
import { Snackbar } from "@open-workspace/client-core/ui/Snackbar";
import type { IconProps } from "@open-workspace/client-core/ui/symbol";
import type {
  Desk as DeskState,
  DeskTemplate,
  DeskWidget,
  WidgetDeclaration,
  WidgetSize,
} from "@open-workspace/core/desk";
import { forwardRef, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, RefObject } from "react";
import { ManagementEntry, useWaitingForMe } from "../Entry";
import { areaOffered } from "../offered";
import { AddWidget } from "./AddWidget";
import { Backdrop, builtIn, Glass, useGlass } from "./Backdrop";
import { moved, moveTargets, place, reordered, resized, spanOf } from "./layout";
import { Looks, same } from "./Looks";
import { dropPicture } from "./own-store";
import { appColor, Shape, spanStyle, WidgetBody } from "./Tile";
import { useDesk } from "./useDesk";
import type { DeskLook } from "./useDesk";
import { useDrag } from "./useDrag";
import type { Grid } from "./useDrag";
import { useOwn } from "./useOwn";
import "./desk.css";

// The pack's ArrowRight is the disclosure triangle. Mirror the back arrow for a matching pair.
const ArrowForward = forwardRef<SVGSVGElement, IconProps>((props, ref) => (
  <ArrowLeft {...props} ref={ref} style={{ ...props.style, transform: "scaleX(-1)" }} />
));

/** Six columns, four where the page is narrow, and on a phone smaller square cells. */
function useGrid(board: RefObject<HTMLElement | null>): (Grid & { compact: boolean }) | undefined {
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const element = board.current!;
    const measure = () => setWidth(element.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [board]);
  return useMemo(() => {
    if (!width) return undefined;
    const columns = width >= 940 ? 6 : 4;
    const compact = width < 560;
    const gap = compact ? 10 : 14;
    const cell = (width - gap * (columns - 1)) / columns;
    return { columns, compact, gap, cell, row: compact ? cell : 92 };
  }, [width]);
}

export default function Desk({ requests, groups }: { requests: boolean; groups: boolean }) {
  const clock = useMinute();
  const t = useT();
  const session = useSession();
  const waiting = useWaitingForMe(requests, groups);
  const locale = useLocale();
  const [editing, setEditing] = useState(false);
  const [gallery, setGallery] = useState<{ preview?: string }>();
  const [looking, setLooking] = useState(false);
  /** `back`: undoing puts back the whole desk as it was before. */
  const [note, setNote] = useState<{ text: string; undo?: () => void; back?: boolean; added?: string }>();
  const board = useRef<HTMLDivElement>(null);
  const editButton = useRef<HTMLButtonElement>(null);
  const focusNext = useRef<string>(undefined);
  const { desk, set, reset, hold, retry, saveState } = useDesk((news) =>
    setNote((now) =>
      news !== "followed"
        ? { text: t(news === "changed" ? "workbench.desk.changed" : "workbench.desk.unsaved") }
        : // Going back would also take away what was changed elsewhere since.
          now?.back
          ? { text: now.text }
          : now,
    ),
  );
  const grid = useGrid(board);

  /* What the widgets say about themselves: that they have nothing to show, or the line for the top of the page. */
  const [reports, setReports] = useState<ReadonlyMap<string, WidgetReport>>(new Map());
  const known = useMemo(
    () =>
      new Map(
        (desk?.available ?? [])
          .filter(({ id }) => {
            const app = widgetSource(id);
            return app && areaOffered(session, app.id);
          })
          .map((widget) => [widget.id, widget]),
      ),
    [desk?.available, session],
  );
  // Empty widgets keep listening for content, but take no space in either mode.
  const configured = useMemo(
    () => (desk?.widgets ?? []).filter(({ widget }) => known.has(widget)),
    [desk?.widgets, known],
  );
  const hosts = useMemo(
    () =>
      new Map(
        configured.map(({ widget: id }): [string, WidgetHost] => [
          id,
          {
            say: ({ text, undo }) =>
              setNote({
                text,
                undo: undo && (() => undo().catch(() => setNote({ text: t("workspace.widget.undone") }))),
              }),
            report: (next) =>
              setReports((now) => {
                const before = now.get(id);
                return before?.empty === next.empty && before?.headline === next.headline
                  ? now
                  : new Map(now).set(id, next);
              }),
          },
        ]),
      ),
    [configured, t],
  );
  const shown = useMemo(() => configured.filter(({ widget }) => !reports.get(widget)?.empty), [configured, reports]);
  const name = (id: string) => widgetText(known.get(id)!, "label", locale);
  // An older offer to undo would take this change back too, so it goes.
  const change = (widgets: DeskWidget[]) => {
    setNote(undefined);
    set({ ...desk!, widgets });
  };

  const { held, start } = useDrag({ board, editing, grid, widgets: shown, hold, drop: reorder });
  const columns = grid?.columns ?? 6;
  const { places, rows } = place(held?.widgets ?? shown, columns);
  const landing = held && places.get(held.id);
  const targets = useMemo(() => (editing ? moveTargets(shown, columns) : undefined), [editing, shown, columns]);
  const headline = shown.map(({ widget }) => reports.get(widget)?.headline).find(Boolean);

  useEffect(() => {
    if (!note) return;
    const timer = window.setTimeout(() => setNote(undefined), note.undo ? 9000 : 6000);
    return () => window.clearTimeout(timer);
  }, [note]);
  useEffect(() => {
    const id = focusNext.current;
    if (id === undefined) return;
    focusNext.current = undefined;
    (
      board.current?.querySelector<HTMLElement>(`[data-widget="${id}"][tabindex]:not([hidden])`) ?? editButton.current
    )?.focus();
  });

  const backTo = (before: DeskState, widget?: string) => () => {
    focusNext.current = widget ?? "";
    set(before);
  };
  function reorder(widgets: DeskWidget[], id: string) {
    change(reordered(desk!.widgets, widgets));
    // The grid can backfill an earlier gap, so announce the position people can see.
    const { places } = place(widgets, columns);
    const here = places.get(id)!;
    const position =
      1 + [...places.values()].filter((at) => at.y < here.y || (at.y === here.y && at.x < here.x)).length;
    const text = t("workbench.desk.moved", { widget: name(id), position, count: widgets.length });
    setNote({ text, undo: backTo(desk!, id), back: true });
  }
  function moveTo(id: string, direction: "earlier" | "later") {
    const target = targets?.get(id)?.[direction];
    if (target) reorder(moved(shown, id, target.index), id);
  }
  function size(id: string, next: WidgetSize) {
    change(resized(desk!.widgets, id, next));
    const text = t("workbench.desk.sized", { widget: name(id), size: t(`workbench.desk.size.${next}`) });
    setNote({ text, undo: backTo(desk!, id), back: true });
  }
  function remove(id: string) {
    const index = shown.findIndex(({ widget }) => widget === id);
    const before = desk!;
    change(before.widgets.filter(({ widget }) => widget !== id));
    focusNext.current = index < 0 ? "" : ((shown[index + 1] ?? shown[index - 1])?.widget ?? "");
    setNote({ text: t("workbench.desk.removed", { widget: name(id) }), undo: backTo(before, id), back: true });
  }
  function choose(id: string, next: WidgetSize) {
    if (!desk || !known.has(id)) return;
    if (configured.some(({ widget }) => widget === id)) size(id, next);
    else {
      change([...desk.widgets, { widget: id, size: next }]);
      setNote({ text: t("workbench.desk.added", { widget: name(id) }), added: id, undo: backTo(desk), back: true });
    }
    setGallery(undefined);
    focusNext.current = editing ? id : undefined;
    requestAnimationFrame(() =>
      board.current?.querySelector(`[data-widget="${id}"]`)?.scrollIntoView({ block: "nearest" }),
    );
  }
  /**
   * A template takes the place of the whole arrangement; the first, on the quiet backdrop, is what everyone starts with. A desk that only looks like it
   * now may be without a widget the person removed, which its template leaves out while the app is off.
   */
  function look({
    template,
    backdrop,
    picture,
    pictureVersion,
    glass,
  }: Omit<DeskLook, "widgets"> & { template?: DeskTemplate }) {
    const before = desk!;
    const widgets = template?.widgets ?? before.widgets;
    if (template && same(widgets, before.templates[0]?.widgets ?? []) && backdrop === "calm" && !picture && glass)
      reset();
    else set({ widgets, backdrop, picture, pictureVersion, glass });
    setLooking(false);
    setEditing(false);
    setNote({
      text: t(template ? "workbench.desk.taken" : "workbench.desk.painted", {
        template: template ? translateText(`workbench.template.${template.id}.label`, template.label, locale) : "",
      }),
      undo: backTo(before),
      back: true,
    });
  }
  function keys(event: KeyboardEvent, widget: string) {
    if (!editing || held || event.target !== event.currentTarget || event.metaKey || event.ctrlKey || event.altKey)
      return;
    const ahead = getComputedStyle(event.currentTarget).direction === "rtl" ? "ArrowLeft" : "ArrowRight";
    const back = ahead === "ArrowLeft" ? "ArrowRight" : "ArrowLeft";
    if (event.key === ahead || event.key === "ArrowDown") moveTo(widget, "later");
    else if (event.key === back || event.key === "ArrowUp") moveTo(widget, "earlier");
    else return;
    event.preventDefault();
  }
  function entries({ widget, size: now }: DeskWidget, declaration: WidgetDeclaration): MenuEntry[] {
    const moves = targets?.get(widget);
    const rtl = document.documentElement.dir === "rtl";
    return [
      ...declaration.sizes.map((each) => {
        const [width, height] = spanOf(each, columns);
        return {
          id: each,
          checked: each === now,
          onSelect: () => {
            if (each !== now) size(widget, each);
          },
          label: (
            <span className="wd-size">
              {t(`workbench.desk.size.${each}`)}
              <bdi dir="ltr">
                {width} × {height}
              </bdi>
              <Shape size={each} columns={columns} />
            </span>
          ),
        };
      }),
      {
        id: "preview",
        label: t("workbench.desk.previewSizes"),
        icon: Eye,
        onSelect: () => setGallery({ preview: widget }),
      },
      { id: "sizes", separator: true as const },
      {
        id: "earlier",
        label: t("workbench.desk.earlier"),
        icon: moves?.earlier?.horizontal ? (rtl ? ArrowForward : ArrowLeft) : ArrowUp,
        disabled: !moves?.earlier,
        onSelect: () => moveTo(widget, "earlier"),
      },
      {
        id: "later",
        label: t("workbench.desk.later"),
        icon: moves?.later?.horizontal ? (rtl ? ArrowLeft : ArrowForward) : ArrowDown,
        disabled: !moves?.later,
        onSelect: () => moveTo(widget, "later"),
      },
      { id: "order", separator: true as const },
      { id: "remove", label: t("workbench.desk.remove"), icon: Minus, danger: true, onSelect: () => remove(widget) },
    ];
  }

  const mine = desk?.backdrop === "own";
  const own = useOwn(mine ? desk.picture : undefined, desk?.pictureVersion, true);
  const scene = mine ? own.scene : desk ? builtIn(desk.backdrop) : undefined;
  const painted = scene ? "" : undefined;
  const frosted = !!scene && desk!.glass;
  // The device keeps no picture the desk has given up or the person may not see any more.
  const given = !!desk && desk.pictureVersion === undefined;
  useEffect(() => {
    if (given) void dropPicture();
  }, [given]);
  useGlass(board, frosted);
  return (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Escape ends widget editing from any tile and returns focus to the edit control.
    <main
      className="wd"
      data-picture={painted}
      data-own={mine || undefined}
      style={scene?.style}
      aria-label={t("workbench.desk.title")}
      onKeyDown={(event) => {
        if (
          event.key === "Escape" &&
          editing &&
          !event.defaultPrevented &&
          event.currentTarget.contains(event.target as Node)
        ) {
          setEditing(false);
          editButton.current?.focus();
        }
      }}
    >
      <Backdrop scene={scene} />
      <header className="wd-head">
        <div className="wd-heading">
          <h1>{t("workbench.desk.title")}</h1>
          {editing && <span className="wd-hold">{t("workbench.desk.hold")}</span>}
        </div>
        <time>{displayDate(clock, locale, { month: "long", day: "numeric", weekday: "long" })}</time>
        {editing ? (
          <p className="wd-now wd-arrange">{t("workbench.desk.arrange")}</p>
        ) : (
          headline && <p className="wd-now">{headline}</p>
        )}
        <div className="wd-actions">
          {!editing && <ManagementEntry waiting={waiting} />}
          {desk && editing && (
            <>
              {saveState && (
                <output className="wd-saved">
                  {saveState === "saved" ? <CloudCheck size={18} aria-hidden /> : <CloudUpload size={18} aria-hidden />}
                  <span>{t(saveState === "saving" ? "workspace.saving" : "workspace.embedSaved")}</span>
                </output>
              )}
              <Button
                className="wd-tool"
                icon={LayoutTemplate}
                variant="tonal"
                title={t("workbench.desk.looks")}
                onClick={() => setLooking(true)}
              >
                <span>{t("workbench.desk.looks")}</span>
              </Button>
              <Button
                className="wd-tool"
                icon={Plus}
                variant="tonal"
                title={t("workbench.desk.add")}
                onClick={() => setGallery({})}
              >
                <span>{t("workbench.desk.add")}</span>
              </Button>
            </>
          )}
          {desk && (
            <Button
              ref={editButton}
              icon={editing ? Check : LayoutGrid}
              variant={editing ? "filled" : "tonal"}
              aria-pressed={editing}
              onClick={() => setEditing((value) => !value)}
            >
              {t(editing ? "workbench.desk.done" : "workbench.desk.edit")}
            </Button>
          )}
        </div>
      </header>
      {desk === undefined && <LoadingBar label={t("workbench.loading")} />}
      {desk === null && (
        <div className="wd-empty" role="alert">
          <p>{t("workbench.desk.unread")}</p>
          <Button variant="tonal" onClick={retry}>
            {t("workspace.tryAgain")}
          </Button>
        </div>
      )}
      <p id="wd-help" hidden>
        {t("workbench.desk.help")}
      </p>
      <div
        ref={board}
        className="wd-board"
        data-picture={painted}
        data-compact={grid?.compact || undefined}
        data-editing={editing || undefined}
        data-holding={held ? "move" : undefined}
        style={{ "--columns": columns, "--rows": rows, "--gap": (grid?.gap ?? 14) + "px" } as CSSProperties}
      >
        {grid && desk && (
          <>
            {landing && <div className="wd-landing" aria-hidden style={spanStyle(landing)} />}
            {configured.map((entry) => {
              const { widget, size } = entry;
              const drag = held?.id === widget ? held : undefined;
              const label = name(widget);
              const spot = places.get(widget);
              return (
                // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- In editing mode each tile can be moved with the keyboard or pointer.
                <article
                  key={widget}
                  className="wd-tile"
                  data-widget={widget}
                  data-size={size}
                  hidden={!spot}
                  data-held={drag ? "move" : undefined}
                  aria-label={label}
                  aria-describedby={editing ? "wd-help" : undefined}
                  // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- The tile itself is the keyboard move target only while arranging widgets.
                  tabIndex={editing ? 0 : undefined}
                  style={
                    {
                      ...appColor(widget),
                      ...(spot && spanStyle(spot)),
                      ...(drag && { "--px": drag.x + "px", "--py": drag.y + "px" }),
                    } as CSSProperties
                  }
                  onKeyDown={(event) => keys(event, widget)}
                  onPointerDown={(event) => {
                    if (editing && event.target === event.currentTarget) start(event, widget);
                  }}
                  onContextMenu={(event) => {
                    if (editing) event.preventDefault();
                  }}
                >
                  <div className="wd-body" inert={editing}>
                    {frosted && <Glass scene={scene} />}
                    <WidgetHostContext value={hosts.get(widget)!}>
                      <WidgetBody id={widget} size={size} columns={columns} compact={grid.compact} />
                    </WidgetHostContext>
                  </div>
                  {editing && spot && (
                    <Menu
                      trigger={
                        <i>
                          <Ellipsis size={20} aria-hidden />
                        </i>
                      }
                      triggerLabel={t("workbench.desk.options", { widget: label })}
                      triggerClassName="wd-more"
                      className="wd-menu"
                      entries={entries(entry, known.get(widget)!)}
                    />
                  )}
                </article>
              );
            })}
            {!configured.length && (
              <div className="wd-empty">
                <p>{t("workbench.desk.empty")}</p>
                {!editing && (
                  <>
                    <Button variant="filled" icon={LayoutTemplate} onClick={() => setLooking(true)}>
                      {t("workbench.desk.looks")}
                    </Button>
                    <Button variant="tonal" icon={Plus} onClick={() => setGallery({})}>
                      {t("workbench.desk.add")}
                    </Button>
                  </>
                )}
              </div>
            )}
            {configured.length > 0 && !places.size && (
              <div className="wd-empty">
                <p>{t("workbench.desk.quiet")}</p>
              </div>
            )}
          </>
        )}
      </div>
      {desk && grid && gallery && (
        <AddWidget
          desk={configured}
          widgets={[...known.values()]}
          grid={grid}
          preview={gallery.preview}
          reports={reports}
          close={() => setGallery(undefined)}
          remove={(id) => {
            setGallery(undefined);
            remove(id);
          }}
          choose={choose}
        />
      )}
      {desk && grid && looking && (
        <Looks
          now={{ ...desk, widgets: configured }}
          templates={desk.templates}
          known={known}
          grid={grid}
          close={() => setLooking(false)}
          choose={look}
        />
      )}
      {note && (
        <Snackbar
          className="wd-note"
          message={
            note.added && known.has(note.added) && reports.get(note.added)?.empty
              ? t("workbench.desk.hidden", { widget: name(note.added) })
              : note.text
          }
          actionLabel={note.undo && t("workbench.desk.undo")}
          onAction={
            note.undo &&
            (() => {
              setNote(undefined);
              note.undo!();
            })
          }
        />
      )}
    </main>
  );
}

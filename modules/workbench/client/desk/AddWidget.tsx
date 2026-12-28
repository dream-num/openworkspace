import { widgetSource, widgetText } from "@open-workspace/client-core/desk";
import type { WidgetReport } from "@open-workspace/client-core/desk";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { Check, EyeOff, Minus } from "@open-workspace/client-core/ui/icons";
import type { DeskWidget, WidgetDeclaration, WidgetSize } from "@open-workspace/core/desk";
import { useLayoutEffect, useState } from "react";
import type { CSSProperties } from "react";
import { spanOf } from "./layout";
import { appColor, Shape, spanStyle, WidgetBody } from "./Tile";
import type { Grid } from "./useDrag";

/** Every widget there is, in every size it offers, drawn as it will stand on the desk with sample content. */
export function AddWidget({
  desk,
  widgets,
  grid,
  preview,
  reports,
  close,
  choose,
  remove,
}: {
  desk: DeskWidget[];
  widgets: WidgetDeclaration[];
  grid: Grid & { compact: boolean };
  close(): void;
  choose(id: string, size: WidgetSize): void;
  preview?: string;
  reports: ReadonlyMap<string, WidgetReport>;
  remove(id: string): void;
}) {
  const t = useT();
  const locale = useLocale();
  const sizeOf = (id: string) => desk.find(({ widget }) => widget === id)?.size;
  const [chosen, setChosen] = useState(
    () => widgets.find(({ id }) => id === preview) ?? widgets.find(({ id }) => !sizeOf(id)) ?? widgets[0],
  );
  const [size, setSize] = useState<WidgetSize>(() => sizeOf(chosen.id) ?? chosen.first);
  // The dialog puts its content on the page after this component has mounted.
  const [stage, setStage] = useState<HTMLElement | null>(null);
  const [room, setRoom] = useState<[number, number]>();
  useLayoutEffect(() => {
    if (!stage) return;
    const observer = new ResizeObserver(() => setRoom([stage.clientWidth, stage.clientHeight]));
    observer.observe(stage);
    return () => observer.disconnect();
  }, [stage]);
  const present = sizeOf(chosen.id);
  const hidden = present && reports.get(chosen.id)?.empty;
  const label = widgetText(chosen, "label", locale);
  const action =
    present === size
      ? preview
        ? "workbench.desk.inUse"
        : "workbench.desk.already"
      : present
        ? "workbench.desk.useSize"
        : "workbench.desk.put";
  const [w, h] = spanOf(size, grid.columns);
  const width = w * (grid.cell + grid.gap) - grid.gap;
  const height = h * (grid.row + grid.gap) - grid.gap;
  const scale = room ? Math.min((room[0] - 40) / width, (room[1] - 40) / height, 1) : 1;
  const groups = [
    { id: "apps", title: t("workbench.desk.apps"), widgets: widgets.filter(({ general }) => !general) },
    { id: "general", title: t("workbench.desk.general"), widgets: widgets.filter(({ general }) => general) },
  ].filter((group) => group.widgets.length);
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) close();
      }}
      className="wd-gallery"
      title={
        preview ? (
          <>
            {t("workbench.desk.previewSizes")} · {label}
          </>
        ) : (
          t("workbench.desk.add")
        )
      }
      closeLabel={t("workspace.close")}
      actions={
        <>
          {hidden && (
            <>
              <output className="wd-notice">{t("workbench.desk.hidden", { widget: label })}</output>
              <Button variant="text" icon={Minus} onClick={() => remove(chosen.id)}>
                {t("workbench.desk.remove")}
              </Button>
            </>
          )}
          {(!hidden || present !== size) && (
            <Button variant="filled" disabled={present === size} onClick={() => choose(chosen.id, size)}>
              {t(action)}
            </Button>
          )}
        </>
      }
    >
      {!preview && (
        <div className="wd-choices">
          {groups.map((group) => (
            <fieldset key={group.id}>
              <legend>{group.title}</legend>
              {group.widgets.map((widget) => {
                const app = widgetSource(widget.id)!;
                const Icon = app.widgets![widget.id].icon ?? app.icon;
                const Status = reports.get(widget.id)?.empty ? EyeOff : Check;
                return (
                  <label key={widget.id} className="wd-choice">
                    <input
                      type="radio"
                      name="wd-widget"
                      checked={widget.id === chosen.id}
                      onChange={() => {
                        setChosen(widget);
                        setSize(sizeOf(widget.id) ?? widget.first);
                      }}
                    />
                    <Icon size={18} aria-hidden />
                    {widgetText(widget, "label", locale)}
                    {sizeOf(widget.id) && <Status size={16} aria-hidden />}
                  </label>
                );
              })}
            </fieldset>
          ))}
        </div>
      )}
      <div
        ref={setStage}
        className="wd-stage"
        data-compact={grid.compact || undefined}
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The preview arranges live widget elements as one labeled visual sample.
        role="img"
        aria-label={t("workbench.desk.sample", { widget: label, size: t(`workbench.desk.size.${size}`) })}
      >
        {room && (
          <div className="wd-model" inert style={{ width: width * scale, height: height * scale }}>
            <div
              className="wd-tile"
              data-size={size}
              style={
                { ...appColor(chosen.id), ...spanStyle({ x: 0, y: 0, w, h }), width, height, scale } as CSSProperties
              }
            >
              <div className="wd-body">
                <WidgetBody
                  key={chosen.id + size}
                  id={chosen.id}
                  size={size}
                  columns={grid.columns}
                  compact={grid.compact}
                  preview
                />
              </div>
            </div>
          </div>
        )}
      </div>
      <fieldset className="wd-sizes">
        <legend>{t("workbench.desk.sizes")}</legend>
        {chosen.sizes.map((each) => (
          <label key={each} className="wd-choice">
            <input type="radio" name="wd-size" checked={each === size} onChange={() => setSize(each)} />
            <Shape size={each} columns={grid.columns} />
            {t(`workbench.desk.size.${each}`)}
          </label>
        ))}
      </fieldset>
      <p className="wd-about">{widgetText(chosen, "description", locale)}</p>
    </Dialog>
  );
}

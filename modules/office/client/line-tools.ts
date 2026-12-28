import { AlignJustify, SquareDashed } from "@open-workspace/client-core/ui/icons";
import type { ToolEntry } from "@open-workspace/client-core/ui/Toolbar";

export type LineDash = "solid" | "dash" | "dot";

export function lineTools<C>(options: {
  width: (context: C) => number | undefined;
  dash: (context: C) => string | undefined;
  setWidth: (width: number) => unknown;
  setDash: (dash: LineDash) => unknown;
}): ToolEntry<C>[] {
  const styles = [
    ["solid", "Solid"],
    ["dash", "Dashed"],
    ["dot", "Dotted"],
  ] as const;
  return [
    {
      type: "menu",
      id: "tool.line-width",
      label: "Line weight",
      icon: AlignJustify,
      arrow: true,
      entries: [1, 2, 3, 4, 6, 8].map((width) => ({
        id: `tool.line-width.${width}`,
        label: `${width} px`,
        literal: true,
        checked: (context) => options.width(context) === width,
        run: () => options.setWidth(width),
      })),
    },
    {
      type: "menu",
      id: "tool.line-dash",
      label: "Line dash",
      icon: SquareDashed,
      arrow: true,
      entries: styles.map(([dash, label]) => ({
        id: `tool.line-dash.${dash}`,
        label,
        checked: (context) => options.dash(context) === dash,
        run: () => options.setDash(dash),
      })),
    },
  ];
}

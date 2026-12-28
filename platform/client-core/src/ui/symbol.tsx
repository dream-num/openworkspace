import { forwardRef } from "react";
import type { ForwardRefExoticComponent, RefAttributes, SVGProps } from "react";
import { packIcon } from "../interface";
import { resolveSymbolPath } from "./symbolPaths";
import type { SymbolPaths } from "./symbolPaths";

export type { SymbolPaths };
export { resolveSymbolPath };

export interface IconProps extends Omit<SVGProps<SVGSVGElement>, "ref"> {
  size?: number | string;
  /** Render the solid (FILL=1) variant when available (e.g. active navigation, starred, pinned, product marks). */
  filled?: boolean;
}

/** The drawings of the symbols, for a frame that draws them outside the page (editor/outside.tsx). */
const drawings = new WeakMap<object, SymbolPaths>();

/** A symbol's path in its smaller size, in the view box `0 -960 960 960`. None for artwork. */
export const symbolPath = (icon: object) => drawings.get(icon)?.d20;

export type IconComponent = ForwardRefExoticComponent<IconProps & RefAttributes<SVGSVGElement>>;

/** A workspace identity mark from an SVG sprite, with the same sizing and pack overrides as a symbol. */
export function artworkIcon(sprite: string, name: string, viewBox = "0 0 24 24"): IconComponent {
  const Mark = forwardRef<SVGSVGElement, IconProps>(function Mark({ size = 24, filled, style, ...props }, ref) {
    const Override = packIcon(name);
    const iconStyle = { flexShrink: 0, ...style };
    if (Override) return <Override ref={ref} size={size} filled={filled} style={iconStyle} {...props} />;
    return (
      <svg
        ref={ref}
        width={size}
        height={size}
        viewBox={viewBox}
        fill="currentColor"
        style={iconStyle}
        aria-hidden={props["aria-label"] ? undefined : true}
        {...props}
      >
        <use href={`${sprite}#${name}`} />
      </svg>
    );
  });
  Mark.displayName = name;
  return Mark;
}

/**
 * One Material Symbol as a React component, honoring optical size (opsz 20/24/48), active FILL=1 states,
 * and optional overrides from the installed InterfacePack (`interfaces/google` defaults to Material Symbols).
 */
export function symbol(paths: SymbolPaths): IconComponent {
  const Symbol = forwardRef<SVGSVGElement, IconProps>(function Symbol(
    { size = 24, filled, fill, color, style, ...rest },
    ref,
  ) {
    const isFilled = Boolean(filled || (fill && fill !== "none"));
    const Override = packIcon(paths.name);
    const iconStyle = { flexShrink: 0, ...style };
    if (Override) return <Override ref={ref} size={size} filled={isFilled} color={color} style={iconStyle} {...rest} />;
    return (
      <svg
        ref={ref}
        width={size}
        height={size}
        viewBox="0 -960 960 960"
        fill={color ?? "currentColor"}
        style={iconStyle}
        aria-hidden={rest["aria-label"] ? undefined : true}
        {...rest}
      >
        <path d={resolveSymbolPath(paths, size, isFilled)} />
      </svg>
    );
  });
  Symbol.displayName = paths.name;
  drawings.set(Symbol, paths);
  return Symbol;
}

/** How narrow and how wide a panel may be drawn, in whole pixels. */
export interface SplitterLimits {
  least: number;
  most: number;
}

/** Whole pixels, so that the width that is kept, the one that is drawn and the one a screen reader says agree. */
export const withinLimits = (width: number, { least, most }: SplitterLimits) =>
  Math.min(most, Math.max(least, Math.round(width)));

const STEP = 16;

/**
 * The width a key gives a panel at the end of the line: an arrow moves the edge the way it points, which draws the panel
 * wider or narrower by the reading direction, and Home and End go to the limits. Nothing for any other key.
 */
export function keyedWidth(key: string, width: number, limits: SplitterLimits, rtl: boolean): number | undefined {
  switch (key) {
    case "ArrowLeft":
      return withinLimits(width + (rtl ? -STEP : STEP), limits);
    case "ArrowRight":
      return withinLimits(width + (rtl ? STEP : -STEP), limits);
    case "Home":
      return limits.least;
    case "End":
      return limits.most;
  }
}

import type { SplitterLimits } from "@open-workspace/client-core/ui/splitter-width";

// The conversation keeps what its own column needs beside Home's list, and a panel what a phone gives it.
const PANEL_LEAST = 320;
const PANEL_MOST = 800;
const CONVERSATION_LEAST = 360;

/**
 * How wide a panel beside a conversation may be when the two share this many pixels. Nothing when both cannot have what
 * they need at the least: then they share the room by halves, and there is nothing to choose.
 */
export function panelLimits(room: number): SplitterLimits | undefined {
  const most = Math.min(PANEL_MOST, Math.floor(room) - CONVERSATION_LEAST);
  return most > PANEL_LEAST ? { least: PANEL_LEAST, most } : undefined;
}

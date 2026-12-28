import { useT } from "@open-workspace/client-core/i18n";
import { Splitter } from "@open-workspace/client-core/ui/Splitter";
import { useState } from "react";
import type { ChatStorage } from "./local";
import { panelLimits } from "./panel-width";
import { holdPlace } from "./timeline-place";

const conversationOf = (edge: HTMLElement) => edge.closest<HTMLElement>(".ch-conversation");

// A thread stands beside the conversation with a gap, and the other panels without one.
function limits(edge: HTMLElement) {
  const conversation = conversationOf(edge);
  if (!conversation || !edge.nextElementSibling) return;
  return panelLimits(conversation.clientWidth - (parseFloat(getComputedStyle(conversation).columnGap) || 0));
}

function draw(width: number | undefined, edge: HTMLElement, byHand: boolean) {
  const conversation = conversationOf(edge);
  if (!conversation) return;
  // The rows wrap anew at every width: whoever reads the timeline or the thread stays where they are.
  const places = byHand ? Array.from(conversation.querySelectorAll<HTMLElement>(".ch-timeline"), holdPlace) : [];
  conversation.style.setProperty("--ch-panel-width", width === undefined ? "" : `${width}px`);
  for (const restore of places) restore?.();
}

/** The edge between a conversation and the panel after it. All panels of Chat have one width, kept on this device. */
export function PanelEdge({ storage }: { storage: ChatStorage }) {
  const t = useT();
  const [width, setWidth] = useState(storage.panelWidth.get);
  return (
    <Splitter
      className="ch-panel-edge"
      label={t("workspace.panelResize")}
      width={width}
      onWidth={(next) => {
        setWidth(next);
        storage.panelWidth.set(next);
      }}
      panel={(edge) => edge.nextElementSibling}
      room={conversationOf}
      limits={limits}
      draw={draw}
    />
  );
}

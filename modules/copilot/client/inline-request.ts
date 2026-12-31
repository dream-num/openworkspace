import { showAttentionInline } from "@open-workspace/client-core/attention";
import { requestPage } from "@open-workspace/core/request";
import { useCallback } from "react";

/** Keep the request in the bell, without a second card while its decision is in view. */
export function useInlineRequest(id?: string) {
  return useCallback(
    (node: HTMLElement | null) => {
      if (!node || !id) return;
      const links = new Set([requestPage(id)]);
      let release: (() => void) | undefined;
      const watch = new IntersectionObserver((entries) => {
        release?.();
        release = entries.at(-1)?.isIntersecting ? showAttentionInline(links) : undefined;
      });
      watch.observe(node);
      return () => {
        watch.disconnect();
        watch.takeRecords();
        release?.();
      };
    },
    [id],
  );
}

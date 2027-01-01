import { adminGroups, adminSections } from "@open-workspace/client-core/admin";
import type { AdminPlacement } from "@open-workspace/client-core/admin";

export type NavigationItem<T> = T & { divider: boolean };

function groupOrder({ group }: AdminPlacement) {
  return group ? adminGroups.indexOf(group) : -1;
}

/** Sort after access filtering so a hidden topic never leaves a leading divider. */
export function orderNavigation<T extends AdminPlacement>(pages: T[]): NavigationItem<T>[] {
  const ordered = [...pages].sort(
    (a, b) =>
      adminSections.indexOf(a.section) - adminSections.indexOf(b.section) ||
      groupOrder(a) - groupOrder(b) ||
      (a.topic ?? 0) - (b.topic ?? 0) ||
      a.order - b.order,
  );
  return ordered.map((page, index) => {
    const previous = ordered[index - 1];
    const divider =
      previous?.section === page.section &&
      (previous.group !== page.group || (previous.topic ?? 0) !== (page.topic ?? 0));
    return { ...page, divider };
  });
}

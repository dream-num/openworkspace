import type { WorkOption } from "@open-workspace/core/projects";
import type { ProjectItem } from "./project-sources";
import type { Work } from "./use-work";

export type GroupPath = [field: string, value: string][];
type Group = WorkOption & { items: ProjectItem[] };

// Index the options once per level. A parent-task field can have one option per task.
function partition(w: Work, field: string, board = false) {
  const other: WorkOption = { id: "", name: w.label("ungrouped"), color: "slate" };
  const entries = [other, ...(w.model.options.get(field) ?? [])];
  const order = new Map(entries.map((entry, index) => [entry.id, index]));
  const hidden = new Set(field === w.group ? w.view.hidden : []);
  return (items: ProjectItem[]) => {
    const buckets = new Map<number, Group>();
    function bucket(index: number) {
      const group = buckets.get(index) ?? { ...entries[index], items: [] };
      buckets.set(index, group);
      return group;
    }
    if (board) {
      const cycles = w.model.relative.get(field);
      entries.forEach(({ id }, index) => {
        if (!id || field === "parentTask") return;
        if (field === "owner" && !w.model.people.has(id)) return;
        if (field === "state" && !["open", "done"].includes(id)) return;
        if (cycles && ![...cycles.values()].includes(id)) return;
        bucket(index);
      });
    }
    for (const item of items) {
      const [id] = w.model.values(item, field);
      bucket(order.get(id) ?? 0).items.push(item);
    }
    return [...buckets.keys()]
      .sort((a, b) => a - b)
      .map((index) => buckets.get(index)!)
      .filter((g) => !hidden.has(g.id));
  };
}

export function groups(w: Work, items: ProjectItem[], board = false, field = w.group) {
  return partition(w, field, board)(items);
}

export function listGroups(w: Work, items: ProjectItem[]) {
  const levels = w.levels.map((field) => partition(w, field));
  const closed = new Set(w.collapsed);
  const sections: (Group & { path: GroupPath; key: string; closed: boolean })[] = [];
  function visit(rows: ProjectItem[], parent: GroupPath) {
    const depth = parent.length;
    for (const group of levels[depth](rows)) {
      const path: GroupPath = [...parent, [w.levels[depth], group.id]];
      // Siblings under different parents may have the same value, including the empty value.
      const key = JSON.stringify(path);
      const collapsed = closed.has(key);
      sections.push({ ...group, path, key, closed: collapsed });
      if (!collapsed && path.length < levels.length) visit(group.items, path);
    }
  }
  if (levels.length) visit(items, []);
  else sections.push({ id: "", name: "", color: "slate", items, path: [], key: "", closed: false });
  return sections;
}

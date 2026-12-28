import type { AgentNotice, ProjectSlot } from "@open-workspace/copilot-contracts";

type Project = NonNullable<AgentNotice["projects"]>[number];
type Translator = (key: string, values?: Record<string, string | number>) => string;
type Slide = { title: string; body: string; notes: string };
export type ReviewDraft =
  | { kind: "sheet"; name: string; rows: string[][] }
  | { kind: "slide"; name: string; slides: Slide[] };

// User-authored titles are always text, even when a title looks like a spreadsheet formula.
const literal = (value: string) => (/^\s*[=+@-]/.test(value) ? "'" + value : value);
const line = (value: string) => value.replace(/[\r\n]+/g, " ").trim();

/** The employee sees the same rows and speaker notes that Office will receive. Use only reauthorized private card data. */
export function reviewMaterials(
  projects: Project[],
  agenda: ProjectSlot[],
  t: Translator,
  formatBlock: (block: NonNullable<ProjectSlot["block"]>) => string,
  formatDate: (date: string) => string,
  include?: "sheet" | "slide",
): ReviewDraft[] {
  if (!projects.length) return [];
  const rows = [
    [
      t("copilot.material.project"),
      t("copilot.material.issue"),
      t("copilot.material.target"),
      t("copilot.material.action"),
      t("copilot.material.time"),
      t("copilot.material.source"),
    ],
  ];
  const slides: Slide[] = [];
  const review =
    projects.length > 1 ||
    projects.some((project) =>
      project.items.some((item) => ["deadline", "approaching", "today", "milestone", "missed"].includes(item.kind)),
    );
  const scheduled = (slot?: ProjectSlot) =>
    slot?.block
      ? formatBlock(slot.block)
      : slot?.blocked
        ? t("copilot.projectAlert.blocked")
        : slot
          ? t("copilot.projectAlert.noTime")
          : "";
  const covered = new Set<string>();
  for (const project of projects) {
    const route = "#/projects/p/" + encodeURIComponent(project.id) + "?section=progress";
    const notes: string[] = [];
    const body: string[] = [];
    for (const item of project.items) {
      const next = item.overlapWith ?? item.prerequisite ?? item.openTask;
      const date = formatDate(item.date);
      const issue = t(`copilot.projectAlert.${item.kind}`, { title: item.title, date });
      const action = next
        ? t(
            item.overlapWith
              ? "copilot.material.compare"
              : item.prerequisite
                ? "copilot.material.verify"
                : "copilot.material.check",
            { title: next.title },
          )
        : item.taskId
          ? t("copilot.material.check", { title: item.title })
          : t("copilot.material.confirm");
      const task = item.prerequisite?.id ?? item.openTask?.id ?? item.taskId;
      const slot = agenda.find((row) => row.taskId === task);
      const time =
        slot && covered.has(slot.taskId) ? t("copilot.material.sameBlock", { title: slot.title }) : scheduled(slot);
      if (slot) covered.add(slot.taskId);
      const source = item.taskId ? "#/calendar/tasks/item/" + encodeURIComponent(item.taskId) : route;
      const detail = item.count > 1 ? issue + " " + t("copilot.projectAlert.more", { count: item.count - 1 }) : issue;
      rows.push([project.title, detail, item.date, action, time, source].map(literal));
      body.push(line(detail));
      notes.push([line(action), time].filter(Boolean).join(" · "));
    }
    for (const slot of agenda) {
      if (slot.projectId !== project.id || covered.has(slot.taskId)) continue;
      rows.push(
        [
          project.title,
          slot.title,
          "",
          t("copilot.material.check", { title: slot.title }),
          scheduled(slot),
          "#/calendar/tasks/item/" + encodeURIComponent(slot.taskId),
        ].map(literal),
      );
      covered.add(slot.taskId);
    }
    if (body.length)
      slides.push({
        title: line(project.title),
        body: body.slice(0, 3).join("\n"),
        notes: [...new Set([...body.slice(3), ...notes].filter(Boolean))].join("\n"),
      });
  }
  const drafts: ReviewDraft[] = [];
  if (rows.length > 2 || review || include === "sheet")
    drafts.push({ kind: "sheet", name: t("copilot.material.tracker"), rows });
  if ((review || include === "slide") && slides.length && slides.length < 100) {
    const actions = agenda
      .filter((slot) => slot.block)
      .slice(0, 3)
      .map((slot) => line(slot.title) + " · " + scheduled(slot));
    const priorities = slides.map((slide) => slide.title + " · " + slide.body.split("\n")[0]);
    slides.unshift({
      title: t("copilot.material.brief"),
      body: (actions.length ? [t("copilot.material.suggested"), ...actions] : priorities.slice(0, 3)).join("\n"),
      notes: priorities.join("\n"),
    });
    drafts.push({ kind: "slide", name: t("copilot.material.brief"), slides });
  }
  return drafts;
}

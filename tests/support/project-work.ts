import { test as base } from "@playwright/test";
import type { Page } from "@playwright/test";
import type { ProjectRecord } from "../../platform/core/src/projects";
import { tool } from "./workspace";

export type TestProjects = {
  create(title: string): Promise<ProjectRecord>;
  track(id: string): void;
};

// The file reset leaves active projects in the header and in Chat's project picker.
export const test = base.extend<{ projects: TestProjects }>({
  projects: async ({ request }, provide) => {
    const ids: string[] = [];
    await provide({
      async create(title) {
        const project = await tool(request, "projects_project_create", { title });
        ids.push(project.id);
        return project;
      },
      track(id) {
        ids.push(id);
      },
    });
    for (const projectId of ids.reverse()) await tool(request, "projects_project_archive", { projectId });
  },
});

export async function chooseLayout(page: Page, name: "List" | "Board" | "Calendar" | "Gantt") {
  await page.locator(".pw-view").click();
  await page.locator(".pt-switch").getByRole("button", { name, exact: true }).click();
}

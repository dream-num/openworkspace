import type { Page } from "@playwright/test";
import { call, closeAccounts } from "./accounts";

// Active projects enable evidence collection in Chat. Leave other scenarios' projects alone.
export async function finishProjects(accounts: Page[], owner: Page, projectIds: string[]) {
  try {
    for (const projectId of projectIds) {
      await call(owner, "projects.project.archive", { projectId, note: "Test complete" });
    }
  } finally {
    await closeAccounts(accounts);
  }
}

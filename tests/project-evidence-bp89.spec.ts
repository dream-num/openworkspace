import { expect, test } from "@playwright/test";
import { decisionAnchorHref } from "../modules/projects/client/knowledge-navigation";
import { closeAccounts, prepareAccounts, visit } from "./support/accounts";

test("a saved evidence link opens the project list without fetching the retired record", async ({ browser }) => {
  const accounts = await prepareAccounts(browser, "Ada Lovelace");
  const [, ada] = accounts;
  try {
    const requests: string[] = [];
    ada.on("request", (request) => {
      if (/projects\.(decision|evidence)\.|\/projects\/decisions\//.test(request.url())) requests.push(request.url());
    });
    const link = decisionAnchorHref(
      { kind: "decision", decisionId: "prior-record", optionId: "prior-option", version: 2 },
      { evidenceId: "prior-evidence" },
    );
    await visit(ada, link);
    await expect(ada.locator(".prj-main .prj-heading")).toBeVisible();
    await expect(ada.locator("[data-anchor-focused]")).toHaveCount(0);
    await expect(ada.getByTestId("decision-state-badge")).toHaveCount(0);
    expect(requests).toEqual([]);
  } finally {
    await closeAccounts(accounts);
  }
});

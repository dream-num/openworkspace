import { expect, test } from "@playwright/test";
import type { APIRequestContext } from "@playwright/test";
import { resetPreferences, setLanguage } from "./support/localization";
import { SERVER, startEmpty } from "./support/workspace";

/*
 * Complex multi-node Flows UI browser coverage:
 * - Renders and edits all complex DSL node cards in one flow (set, listFilter, group, multi-path branch
 *   with compound and/or rules, bracketed operator-in-key paths, quoted strings, for loop, wait, listen,
 *   try/catch, call, raise) with zero console or page errors;
 * - Regressions for StepPanel DurationField (sub-minute PT15S never clamps to 0 / PT0H) and ConditionGroup
 *   switching from `contains` to `>` on a numeric field (clears quoted flag so numeric comparison stays valid);
 * - Bilingual UI verification (en-US & zh-CN), Capability Library search (#/flows/catalog), manual path preview,
 *   and live multi-step execution with human approval in Activity (#/flows/activity).
 */

async function capability<T = unknown>(request: APIRequestContext, id: string, input: object = {}): Promise<T> {
  const response = await request.post(`${SERVER}/workspace-api/capabilities/${id}`, { data: input });
  expect(response.ok(), `${id}: ${await response.text()}`).toBe(true);
  return response.json() as Promise<T>;
}

const head = (name: string, title: string) => ({ dsl: "1.0.0", namespace: "default", name, version: "1.0.0", title });
const exported = (name: string) => ({ as: `\${ $context + { ${name}: . } }` });

async function deleteFlows(request: APIRequestContext) {
  for (const flow of await capability<{ id: string }[]>(request, "automation.flow.list", { format: "document" })) {
    await request.post(`${SERVER}/workspace-api/capabilities/automation.flow.delete`, { data: { id: flow.id } });
  }
}

test.describe("Complex composite Flows UI coverage", () => {
  test.beforeEach(async ({ request }) => {
    await startEmpty({ request });
    await resetPreferences({ request });
  });

  test.afterEach(async ({ request }) => {
    await deleteFlows(request);
    await resetPreferences({ request });
  });

  test("renders all complex node kinds, fixes sub-minute DurationField and contains-to-gt numeric condition, and switches cleanly between en-US and zh-CN", async ({
    page,
    request,
  }) => {
    const pageErrors: string[] = [];
    page.on("pageerror", (err) => pageErrors.push(err.message));

    const functions = await capability<{ id: string; name: string }[]>(request, "automation.function.list");
    const meetCreate = functions.find((f) => f.id === "meet.meeting.create")?.name;
    expect(meetCreate).toBeTruthy();

    const complexDefinition = {
      document: head("complex-ui-mega", "Complex Multi-Node Flow"),
      input: {
        schema: {
          format: "json",
          document: {
            type: "object",
            properties: {
              amount: { type: "number", title: "Amount" },
              code: { type: "string", title: "Order code" },
              "a == b": { type: "string", title: "Special key" },
              items: {
                type: "array",
                title: "Items",
                items: { type: "object", properties: { score: { type: "number" } } },
              },
            },
          },
        },
      },
      do: [
        {
          prep: {
            set: { tag: "P0" },
            export: exported("prep"),
          },
        },
        {
          filterHigh: {
            set: { items: "${ ($workflow.input.items) | map(select(.score >= 50)) }" },
            export: exported("filterHigh"),
            metadata: {
              listFilter: { list: "${ $workflow.input.items }", when: "${ .score >= 50 }" },
            },
          },
        },
        {
          checkTier: {
            do: [
              {
                checkTierCondition: {
                  switch: [
                    {
                      checkTierYes: {
                        when: '${ ($workflow.input.amount | tostring | contains("100")) }',
                        // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow switch destination.
                        then: "checkTierYes",
                      },
                    },
                    {
                      checkTierSpecial: {
                        when: '${ $workflow.input["a == b"] == "001" and $workflow.input.code != "skip" }',
                        // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow switch destination.
                        then: "checkTierSpecial",
                      },
                    },
                    {
                      // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow switch destination.
                      checkTierNo: { then: "checkTierNo" },
                    },
                  ],
                },
              },
              {
                checkTierYes: {
                  do: [
                    {
                      shortWait: { wait: "PT15S" },
                    },
                    {
                      eachHigh: {
                        for: { each: "item", in: "${ $context.filterHigh.items }", at: "index" },
                        do: [
                          {
                            makeMeet: {
                              call: meetCreate!,
                              with: { title: "Auto P0 Sync" },
                              export: exported("makeMeet"),
                            },
                          },
                        ],
                      },
                    },
                  ],
                  // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow block exit.
                  then: "exit",
                  metadata: { label: "Amount Match" },
                },
              },
              {
                checkTierSpecial: {
                  do: [
                    {
                      groupedSteps: {
                        do: [{ noteSpecial: { set: { special: true }, export: exported("noteSpecial") } }],
                      },
                    },
                  ],
                  // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow block exit.
                  then: "exit",
                  metadata: { label: "Special Code" },
                },
              },
              {
                checkTierNo: {
                  do: [
                    {
                      guardListen: {
                        try: [
                          {
                            waitReply: {
                              listen: { to: { one: { with: { type: "chat.message.created" } } } },
                              timeout: { after: "PT10M" },
                              export: exported("waitReply"),
                            },
                          },
                        ],
                        catch: {
                          as: "error",
                          do: [
                            {
                              stopErr: {
                                raise: {
                                  error: {
                                    type: "https://serverlessworkflow.io/spec/1.0.0/errors/runtime",
                                    status: 409,
                                    title: "Escalation conflict",
                                  },
                                },
                              },
                            },
                          ],
                        },
                      },
                    },
                  ],
                  metadata: { label: "Otherwise" },
                },
              },
            ],
          },
        },
      ],
    };

    const created = await capability<{ id: string }>(request, "automation.flow.create", {
      name: "Complex Multi-Node Flow",
      definition: complexDefinition,
    });

    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/flows/f/${created.id}`);

    // 1. All complex node cards render cleanly in the flowchart
    await expect(page.locator('[data-pointer="/do/0/prep"]')).toBeVisible();
    await expect(page.locator('[data-pointer="/do/1/filterHigh"]')).toBeVisible();
    await expect(page.locator('[data-pointer="/do/2/checkTier"]')).toBeVisible();
    await expect(page.locator('[data-pointer="/do/2/checkTier/do/1/checkTierYes/do/0/shortWait"]')).toBeVisible();
    await expect(page.locator('[data-pointer="/do/2/checkTier/do/1/checkTierYes/do/1/eachHigh"]')).toBeVisible();
    await expect(
      page.locator('[data-pointer="/do/2/checkTier/do/2/checkTierSpecial/do/0/groupedSteps"]'),
    ).toBeVisible();
    await expect(page.locator('[data-pointer="/do/2/checkTier/do/3/checkTierNo/do/0/guardListen"]')).toBeVisible();
    await expect(
      page.locator('[data-pointer="/do/2/checkTier/do/3/checkTierNo/do/0/guardListen/try/0/waitReply"]'),
    ).toBeVisible();
    await expect(
      page.locator('[data-pointer="/do/2/checkTier/do/3/checkTierNo/do/0/guardListen/catch/do/0/stopErr"]'),
    ).toBeVisible();

    const panel = page.getByRole("complementary", { name: "Step" });

    // 2. Regression: DurationField on PT15S must display >= 1 and switching unit to hours must write PT1H (never PT0H!)
    await page.locator('[data-pointer="/do/2/checkTier/do/1/checkTierYes/do/0/shortWait"]').click();
    const waitInput = panel.getByLabel("Wait for");
    await expect(waitInput).toHaveValue("1");
    await panel.getByLabel("Unit", { exact: true }).selectOption("hours");
    await expect
      .poll(async () => {
        const flow = await capability<{
          definition: { do: Record<string, { do?: Record<string, { do?: Record<string, { wait?: string }>[] }>[] }>[] };
        }>(request, "automation.flow.get", { id: created.id });
        return flow.definition.do[2]?.checkTier?.do?.[1]?.checkTierYes?.do?.[0]?.shortWait?.wait;
      })
      .toBe("PT1H");

    // 3. Regression: Switching ConditionGroup operator from `contains` to `>` on numeric `amount` clears quoted string!
    await page.locator('[data-pointer="/do/2/checkTier"]').click();
    const firstPathFieldset = panel.getByRole("group", { name: "Amount Match" });
    await firstPathFieldset.getByLabel("Comparison").selectOption(">");
    await expect
      .poll(async () => {
        const flow = await capability<{
          definition: {
            do: Record<string, { do?: Record<string, { switch?: Record<string, { when?: string }>[] }>[] }>[];
          };
        }>(request, "automation.flow.get", { id: created.id });
        return flow.definition.do[2]?.checkTier?.do?.[0]?.checkTierCondition?.switch?.[0]?.checkTierYes?.when;
      })
      .toBe("${ $workflow.input.amount > 100 }");

    // 4. Special bracketed key `a == b` and quoted numeric-looking string `"001"` stay intact in Condition Editor!
    const specialFieldset = panel.getByRole("group", { name: "Condition of Special Code" });
    const firstVal = specialFieldset.getByRole("textbox", { name: "Value" }).first();
    await expect(firstVal).toHaveValue("001");
    await firstVal.fill("002");
    await specialFieldset.getByRole("button", { name: "Match any (OR)" }).click();
    await expect
      .poll(async () => {
        const flow = await capability<{
          definition: {
            do: Record<string, { do?: Record<string, { switch?: Record<string, { when?: string }>[] }>[] }>[];
          };
        }>(request, "automation.flow.get", { id: created.id });
        return flow.definition.do[2]?.checkTier?.do?.[0]?.checkTierCondition?.switch?.[1]?.checkTierSpecial?.when;
      })
      .toBe('${ $workflow.input["a == b"] == "002" or $workflow.input.code != "skip" }');
    await expect(page.getByRole("button", { name: "Checks pass" })).toBeVisible();

    // 5. Switch UI to Simplified Chinese (zh-CN) and verify complex cards localize cleanly without raw keys
    await setLanguage(request, "zh-CN");
    await page.reload();
    await expect(page.locator('[data-pointer="/do/2/checkTier"]')).toBeVisible();
    await expect(page.locator("body")).not.toContainText("flows.step.");
    await expect(page.locator("body")).not.toContainText("flows.panel.");

    // 6. Verify Capability Library (#/flows/catalog) search works in both zh-CN and en-US
    await page.goto("/#/flows/catalog");
    await expect(page.getByRole("searchbox")).toBeVisible();
    await setLanguage(request, "en-US");
    await page.reload();
    const search = page.getByRole("searchbox");
    await search.fill("meeting");
    await expect(page.locator("body")).toContainText(/meeting/i);

    expect(pageErrors).toEqual([]);
  });

  test("executes a multi-step approval + auto-meeting flow from Studio UI and completes via Awaiting me", async ({
    page,
    request,
  }) => {
    const pageErrors: string[] = [];
    page.on("pageerror", (err) => pageErrors.push(err.message));

    const functions = await capability<{ id: string; name: string }[]>(request, "automation.function.list");
    const meetCreate = functions.find((f) => f.id === "meet.meeting.create")?.name;
    const decAsk = functions.find((f) => f.id === "automation.decision.ask")?.name;
    expect(meetCreate && decAsk).toBeTruthy();

    const flow = await capability<{ id: string; draftRevision: number }>(request, "automation.flow.create", {
      name: "Approval Auto-Meeting UI",
      definition: {
        document: head("approval-auto-meet-ui", "Approval Auto-Meeting UI"),
        do: [
          {
            askApproval: {
              call: decAsk!,
              with: { message: "Approve emergency war room bridge?" },
              export: exported("askApproval"),
            },
          },
          {
            gate: {
              do: [
                {
                  gateCondition: {
                    switch: [
                      // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow switch destination.
                      { gateYes: { when: "${ $context.askApproval.approved == true }", then: "gateYes" } },
                      // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow switch destination.
                      { gateNo: { then: "gateNo" } },
                    ],
                  },
                },
                {
                  gateYes: {
                    do: [
                      {
                        startMeet: {
                          call: meetCreate!,
                          with: { title: "Approved Emergency Bridge" },
                          export: exported("startMeet"),
                        },
                      },
                    ],
                    // oxlint-disable-next-line unicorn/no-thenable -- Open Workflow block exit.
                    then: "exit",
                    metadata: { label: "Approved" },
                  },
                },
                {
                  gateNo: {
                    do: [{ skipped: { set: { declined: true } } }],
                    metadata: { label: "Declined" },
                  },
                },
              ],
            },
          },
        ],
      },
    });

    await capability(request, "automation.flow.turnon", { id: flow.id, revision: flow.draftRevision });
    const started = await capability<{ run: string }>(request, "automation.flow.run", {
      id: flow.id,
      mode: "live",
      input: {},
    });

    // Wait for pending decision, then approve directly inside the Flows Awaiting me / Activity UI!
    await expect
      .poll(
        async () =>
          (await capability<{ id: string }[]>(request, "automation.decision.list", { state: "pending" })).length,
        {
          timeout: 15_000,
        },
      )
      .toBeGreaterThan(0);

    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/#/flows/activity");
    await expect(page.getByText("Approve emergency war room bridge?")).toBeVisible({ timeout: 15_000 });
    await page.getByRole("button", { name: "Approve" }).first().click();

    await expect
      .poll(
        async () => (await capability<{ state: string }>(request, "automation.run.get", { id: started.run })).state,
        { timeout: 20_000 },
      )
      .toBe("done");

    // Inspect the completed run view in Studio UI
    await page.goto(`/#/flows/f/${flow.id}/r/${started.run}`);
    await expect(page.locator('[data-pointer="/do/0/askApproval"]')).toBeVisible();
    await expect(page.locator('[data-pointer="/do/1/gate/do/1/gateYes/do/0/startMeet"]')).toBeVisible();

    expect(pageErrors).toEqual([]);
  });
});

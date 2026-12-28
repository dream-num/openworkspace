import { expect, test } from "@playwright/test";
import { createTimeService } from "../platform/intl/src/time.ts";
import { turnOnWithDefaults } from "./support/features";
import { CORE, freshServer, makeAdministrator } from "./support/first-run";
import { startModelStub, STUB_KEY } from "./support/model-stub.mjs";
import { clickOnceWhilePending } from "./support/pending-action";

test("an employee previews, accepts and undoes a working-hours plan in Tasks (LAT-21, LAT-22)", async ({
  page,
}, info) => {
  test.setTimeout(150_000);
  const model = await startModelStub();
  const site = await freshServer(CORE + ",files,drive,office,calendar,todos,models,copilot", "embedded").catch(
    async (error) => {
      await model.close();
      throw error;
    },
  );
  try {
    await page.goto(site.link);
    await makeAdministrator(page);
    await expect(page.getByRole("heading", { name: /A model that works|Your workspace is ready/ })).toBeVisible({
      timeout: 30_000,
    });
    await expect
      .poll(
        async () =>
          (await (await page.request.get(site.origin + "/workspace-api/session")).json()).principal?.user?.name,
      )
      .toBe("Ada Lovelace");
    const call = async (id: string, data: object = {}) => {
      const response = await page.request.post(site.origin + "/workspace-api/capabilities/" + id, {
        data,
        headers: { origin: site.origin },
      });
      expect(response.status(), id + " " + (await response.text())).toBe(200);
      return response.json();
    };
    const connection = await call("models.connection.create", {
      preset: "openai-compatible",
      name: "Test model",
      address: model.url,
      key: STUB_KEY,
    });
    await call("models.connection.test", { id: connection.id });
    for (const [kind, name] of [
      ["chat", "gpt-4.1"],
      ["fast", "gpt-4.1-mini"],
    ])
      await call("models.default.set", { kind, model: { connection: connection.id, model: name } });
    await turnOnWithDefaults(call, ["copilot.assistant", "copilot.agentWork"]);
    const zone = new Date().getUTCHours() < 12 ? "Asia/Tokyo" : "America/New_York";
    await call("localization.preferences.update", { changes: { timeZone: { value: zone, expectedVersion: 0 } } });
    const time = createTimeService();
    const startHour = String(Number(time.toLocal(time.now(), zone).slice(11, 13)) + 1).padStart(2, "0") + ":00";
    await call("calendar.workinghours.save", {
      expectedVersion: 0,
      rules: {
        timeZone: zone,
        workingDays: [1, 2, 3, 4, 5, 6, 7],
        hours: [{ start: startHour, end: "23:59" }],
        holidays: [],
        exceptions: [],
      },
    });
    const item = await call("todos.item.create", { title: "Prepare launch notes", due: time.today(zone) });
    await page.goto(site.origin + "/#/calendar/tasks");
    await page.getByText("My task rules", { exact: true }).click();
    const planning = page.getByRole("checkbox", { name: "Plan tasks due this week in my working hours" });
    const confirm = page.getByRole("checkbox", { name: "Confirm dated actions from meetings I organized" });
    await expect(planning).toBeVisible();
    await expect(confirm).toBeVisible();
    await expect(planning).not.toBeChecked();
    await expect(confirm).not.toBeChecked();
    await page.getByText("Confirm dated actions from meetings I organized", { exact: true }).click();
    await expect(confirm).toBeChecked();
    await expect.poll(async () => (await call("todos.rules.settings")).enabled).toEqual(["organizedMeeting"]);
    const { name } = await call("copilot.agent.get");
    let previews = 0,
      handoffs = 0;
    page.on("request", (req) => {
      if (req.url().endsWith("/todos.rules.suggest")) previews++;
      if (req.url().endsWith("/todos.item.delegate")) handoffs++;
    });
    await page.getByRole("button", { name: item.title, exact: true }).click();
    const panel = page.getByRole("dialog", { name: "Task", exact: true });
    const assistant = panel.getByRole("region", { name, exact: true });
    const suggest = assistant.getByRole("button", { name: "Find a time" });
    const draft = assistant.getByRole("button", { name: "Draft a document" });
    const notes = assistant.getByLabel("Instructions for the draft (optional)");
    await expect(suggest).toHaveAttribute("aria-expanded", "false");
    await expect(draft).toHaveAttribute("aria-expanded", "false");
    await draft.click();
    await notes.fill("Keep it brief.");
    expect(previews).toBe(0);
    const control = "http://127.0.0.1:" + model.port + "/stub/";
    await page.request.post(control + "reset");
    await clickOnceWhilePending(suggest, "todos.rules.suggest", async () => {
      await expect(draft).toBeDisabled();
      await expect(draft).not.toHaveAttribute("aria-busy");
      await expect(assistant.getByText("Checking your working hours and busy times…")).toBeVisible();
      await assistant.screenshot({ path: info.outputPath("assistant-loading.png") });
      await page.emulateMedia({ reducedMotion: "reduce" });
      expect(await suggest.evaluate((node) => getComputedStyle(node, "::after").animationName)).toBe("none");
      await page.emulateMedia({ reducedMotion: "no-preference" });
    });
    await expect(notes).toBeHidden();
    await expect(assistant.getByRole("button", { name: "Accept suggestion" })).toBeVisible();
    await expect(assistant.getByText("Earliest opening in your working hours before the deadline")).toBeVisible();
    await expect(suggest).toBeEnabled();
    await expect(suggest).not.toHaveAttribute("aria-busy");
    expect(previews).toBe(1);
    const requests: { path: string }[] = await (await page.request.get(control + "requests")).json();
    expect(requests.filter((request) => request.path === "/v1/chat/completions")).toHaveLength(0);
    expect((await call("todos.item.get", { item: item.id })).planned).toBeUndefined();
    const { proposal } = await call("todos.rules.suggest", { item: item.id });
    expect(time.toLocal(proposal.start, zone).slice(11, 16)).toBe(startHour);
    expect(Date.parse(proposal.end) - Date.parse(proposal.start)).toBe(30 * 60_000);
    await info.attach("task-rule-preview", { body: await page.screenshot(), contentType: "image/png" });
    await clickOnceWhilePending(assistant.getByRole("button", { name: "Accept suggestion" }), "todos.rules.accept");
    const read = () => call("todos.item.get", { item: item.id });
    await expect.poll(async () => (await read()).planned?.startAt).toBe(proposal.start);
    const accepted = await read();
    expect(accepted.planned.endAt).toBe(proposal.end);
    expect(accepted.ruleChanges[0].rule).toBe("weeklyPlan");
    await expect(panel.getByLabel("Start date of task")).toHaveValue(accepted.planned.start.slice(0, 10));
    await expect(
      page.getByText(accepted.ruleChanges[0].agent.name + " planned this block in your working hours.", {
        exact: true,
      }),
    ).toBeVisible();
    await info.attach("task-rule-provenance", { body: await page.screenshot(), contentType: "image/png" });
    await clickOnceWhilePending(assistant.getByRole("button", { name: "Undo agent change" }), "todos.rules.undo");
    await expect.poll(async () => (await read()).planned).toBeUndefined();
    expect((await read()).due.date).toBe(item.due.date);
    await expect(panel.getByLabel("Start date of task")).toHaveValue("");
    await page.route("**/capabilities/todos.rules.suggest", (route) => route.abort(), { times: 1 });
    await suggest.click();
    await expect(assistant.getByText("Couldn’t load the suggestion.")).toBeVisible();
    await expect(suggest).toBeEnabled();
    await clickOnceWhilePending(
      assistant.getByRole("button", { name: "Try again" }),
      "todos.rules.suggest",
      async () => {
        await expect(suggest).toBeDisabled();
        await expect(suggest).not.toHaveAttribute("aria-busy");
      },
    );
    await expect(assistant.getByRole("button", { name: "Accept suggestion" })).toBeVisible();
    expect(previews).toBe(3);
    await draft.click();
    await expect(notes).toHaveValue("Keep it brief.");
    await panel.getByLabel("Start date of task").fill(time.today(zone));
    await expect(suggest).toHaveCount(0);
    await expect(notes).toHaveValue("Keep it brief.");
    expect(handoffs).toBe(0);
  } finally {
    await site.stop();
    await model.close();
  }
});

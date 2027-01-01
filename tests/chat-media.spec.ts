import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { ChatMessage, ConversationView } from "@open-workspace/chat-contracts";
import { expect, test } from "@playwright/test";
import type { Locator, Page, Request, Response } from "@playwright/test";
import { api, call, closeAccounts, make, PAGE, prepareAccounts, setAccountLanguage, visit } from "./support/accounts";
import { makeMinimalPdf } from "./support/pdf";

/*
 * Chat inline media and composer upload queue (CL2: CHAT-042, CHAT-043, CHAT-151, CHAT-152):
 *   - CHAT-AT-151: Multi-file drag-and-drop onto ordinary composer without disturbing typed text,
 *     simulated upload failure blocking send until Retry or Remove, clipboard image paste,
 *     and Drive upload folder + FileAccessDialog sharing path.
 *   - CHAT-AT-152: In-chat image zoom/pan lightbox without route change (buttons, keyboard, drag pan,
 *     reset, Escape restoring focus & timeline scroll), inline bubble video playback with zero bytes
 *     fetched before Play, HTTP 206 Partial Content seek with transferred bytes < full size, codec
 *     error UI, non-range source fallback, unmount/close cleanup, non-media viewer navigation + Back
 *     to conversation, revoked/restricted card protection, and 1440×900 / 390×844 layout checks.
 */

const idOf = async (page: Page): Promise<string> =>
  (await (await page.request.get(api("session"))).json()).principal.user.id as string;

const timeline = (page: Page) => page.getByRole("log", { name: "Messages" });
const message = (scope: Page | Locator, text: string) =>
  scope.getByRole("article", { name: /^Message from / }).filter({ hasText: text });

async function openConversation(page: Page, conversation: string) {
  await visit(page, `#/chat/c/${conversation}`);
  await expect(page.getByRole("textbox", { name: "Message", exact: true })).toBeVisible();
}

async function expectNoHorizontalOverflow(page: Page, label: string) {
  const metrics = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
  }));
  console.log(`[chat-media] overflow (${label}): scrollWidth=${metrics.scrollWidth}, innerWidth=${metrics.innerWidth}`);
  expect(metrics.scrollWidth, `${label}: horizontal overflow detected`).toBeLessThanOrEqual(metrics.innerWidth + 1);
}

/** Creates a genuine PNG image in the browser canvas so thumbnailing and <img> rendering work reliably. */
async function createPngBytes(page: Page, width = 320, height = 200, color = "#1a73e8"): Promise<number[]> {
  return page.evaluate(
    async ({ width, height, color }) => {
      const canvas = document.createElement("canvas");
      canvas.width = width;
      canvas.height = height;
      const ctx = canvas.getContext("2d")!;
      ctx.fillStyle = color;
      ctx.fillRect(0, 0, width, height);
      ctx.fillStyle = "#ffffff";
      ctx.fillRect(24, 24, width - 48, height - 48);
      ctx.fillStyle = "#1f1f1f";
      ctx.fillRect(48, 60, width - 96, 28);
      const blob = await new Promise<Blob>((resolve) => canvas.toBlob((out) => resolve(out!), "image/png"));
      return [...new Uint8Array(await blob.arrayBuffer())];
    },
    { width, height, color },
  );
}

/**
 * Generates a real playable 8-second faststart MP4 (~1.5 MB) with keyframes every second so Chrome
 * seeks via HTTP 206 Partial Content without downloading the entire file. Falls back to the checked-in
 * WebM fixture if ffmpeg is unavailable.
 */
function buildSeekableVideoFixture(): { name: string; mimeType: string; bytes: Buffer; large: boolean } {
  const dir = mkdtempSync(join(tmpdir(), "chat-media-video-"));
  const outPath = join(dir, "seekable.mp4");
  try {
    // Standard MP4 (moov after mdat) forces Chromium to issue real non-zero-offset HTTP 206 Range requests
    // to fetch metadata and seek without downloading the full video over fast loopback.
    execFileSync(
      "ffmpeg",
      [
        "-y",
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=640x360:rate=24:duration=14",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        "-b:v",
        "1500k",
        "-g",
        "24",
        outPath,
      ],
      { stdio: "pipe" },
    );
    const bytes = readFileSync(outPath);
    return { name: "seekable-demo.mp4", mimeType: "video/mp4", bytes, large: bytes.byteLength > 200_000 };
  } catch {
    const fallback = readFileSync(new URL("./support/meeting-replay-screen.webm", import.meta.url));
    return { name: "seekable-demo.webm", mimeType: "video/webm", bytes: fallback, large: false };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

async function pasteImage(box: Locator, png: number[]) {
  await box.evaluate((element, bytes) => {
    const dt = new DataTransfer();
    dt.items.add(new File([new Uint8Array(bytes)], "", { type: "image/png" }));
    const event = new ClipboardEvent("paste", { bubbles: true, cancelable: true, clipboardData: dt });
    element.dispatchEvent(event);
  }, png);
}

/** Dispatches dragenter, dragover, and optional drop with synthetic File entries onto a target selector. */
async function dispatchComposerDrag(
  page: Page,
  files: { name: string; type: string; bytes: number[] }[],
  phase: "over" | "drop",
) {
  await page.evaluate(
    ({ files, phase }) => {
      const target = document.querySelector(".ch-composer");
      if (!target) throw new Error("Missing .ch-composer");
      const dt = new DataTransfer();
      for (const file of files) {
        dt.items.add(new File([new Uint8Array(file.bytes)], file.name, { type: file.type }));
      }
      if (phase === "over") {
        target.dispatchEvent(new DragEvent("dragenter", { bubbles: true, cancelable: true, dataTransfer: dt }));
        target.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer: dt }));
      } else {
        target.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: dt }));
      }
    },
    { files, phase },
  );
}

test.describe("Chat inline media and multi-file upload queue (CL2: CHAT-AT-151, CHAT-AT-152)", () => {
  let accounts: Page[];
  let ids: Record<"hedy" | "ada" | "grace", string>;

  test.beforeAll(async ({ browser }) => {
    accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
    const [hedy, ada, grace] = accounts;
    ids = { hedy: await idOf(hedy), ada: await idOf(ada), grace: await idOf(grace) };
  });

  test.afterAll(async () => {
    await closeAccounts(accounts ?? []);
  });

  test("CHAT-AT-151: preview local files and Drive documents without sending or changing the draft", async () => {
    const info = test.info();
    test.setTimeout(180_000);
    const [, ada] = accounts;
    const name = `Budget ${Date.now()}`;
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name,
      people: [ids.grace],
    });
    try {
      const sheet = await make(ada, "sheet", name);
      await openConversation(ada, room.id);
      const box = ada.getByRole("textbox", { name: "Message", exact: true });
      await box.fill("Check these files before sending");
      const before = ada.url();
      const queue = ada.getByRole("list", { name: "Queued attachments" });
      await ada
        .locator('input[type="file"][aria-label="Upload from device"]')
        .setInputFiles("tests/fixtures/prices.xlsx");
      await ada.getByRole("button", { name: "Add", exact: true }).click();
      await ada.getByRole("button", { name: "Add from Drive" }).click();
      const picker = ada.getByRole("dialog", { name: "Add from Drive" });
      await picker.getByRole("option", { name: new RegExp(name) }).click();
      await picker.getByRole("button", { name: "Add to message" }).click();
      for (const file of ["prices.xlsx", name]) {
        const button = queue.getByRole("button", { name: `Preview ${file}` });
        const preview = ada.getByRole("dialog", { name: file, exact: true });
        const loading = preview.getByRole("progressbar");
        const resume = Promise.withResolvers<void>();
        const resource = file === name ? api(`files/${sheet}/content`) : "**/sheet-*.js";
        await ada.route(
          resource,
          async (route) => {
            await resume.promise;
            await route.continue();
          },
          { times: 1 },
        );
        try {
          await button.press("Enter");
          await expect(loading).toBeVisible();
          const stage = await preview.locator(".ch-file-stage").boundingBox();
          expect(await loading.boundingBox()).toEqual({ ...stage, height: 3 });
          await info.attach(file + " loading", { body: await ada.screenshot(), contentType: "image/png" });
        } finally {
          resume.resolve();
        }
        await expect(preview.locator(".ch-preview-office")).toHaveAttribute("data-state", "ready", { timeout: 45_000 });
        await expect(loading).toHaveCount(0);
        await expect(preview.locator('canvas[id^="univer-sheet-main-canvas_"]')).toBeVisible();
        await expect(preview.getByRole("button", { name: "Edit", exact: true })).toHaveCount(0);
        await preview.getByRole("button", { name: "Close", exact: true }).click();
        await expect(button).toBeFocused();
        await expect(button).toHaveCSS("outline-style", "none");
      }
      // The selection predates this watermark. Chat must check again before requesting any document content.
      expect((await ada.request.patch(api(`files/${sheet}`), { data: { watermark: "Draft" } })).ok()).toBe(true);
      const reads: string[] = [];
      const content = api(`files/${sheet}/content`);
      await ada.route(content, (route) => {
        reads.push(route.request().url());
        return route.abort();
      });
      await queue.getByRole("button", { name: `Preview ${name}` }).click();
      const restricted = ada.getByRole("dialog", { name, exact: true });
      await expect(restricted).toContainText("No preview available");
      await expect(restricted.getByRole("link", { name: "Open in Drive" })).toHaveAttribute("href", `#/file/${sheet}`);
      await expect(restricted.locator(".ch-preview-office")).toHaveCount(0);
      expect(reads).toHaveLength(0);
      await ada.keyboard.press("Escape");
      await ada.unroute(content);
      await dispatchComposerDrag(
        ada,
        [
          {
            name: "draft.MD",
            type: "application/octet-stream",
            bytes: [
              ...Buffer.from(
                "# Results\n\n$x^2$\n\n![hidden](https://example.invalid/pixel)\n\n~~~mermaid\nmindmap\n root((Plan))\n   Draft\n   Review\n~~~",
              ),
            ],
          },
          { name: "notes.txt", type: "text/plain", bytes: [...Buffer.from("Review this text")] },
          { name: "report.pdf", type: "application/octet-stream", bytes: [...makeMinimalPdf(["Report"])] },
          { name: "invalid.pdf", type: "text/html", bytes: [...Buffer.from("<h1>Not a PDF</h1>")] },
          { name: "clip.ogg", type: "audio/ogg", bytes: [...readFileSync("tests/support/silent-microphone.ogg")] },
        ],
        "drop",
      );
      await queue.getByRole("button", { name: "Preview report.pdf" }).click();
      const pdf = ada.getByRole("dialog", { name: "report.pdf" });
      await expect(pdf.locator("iframe")).toHaveAttribute("src", /^blob:/);
      await pdf.getByRole("button", { name: "Close", exact: true }).click();
      await queue.getByRole("button", { name: "Preview clip.ogg" }).click();
      const audio = ada.getByRole("dialog", { name: "clip.ogg" });
      await expect(audio.locator("audio[controls]")).toBeVisible();
      await audio.getByRole("button", { name: "Close", exact: true }).click();
      await ada.setViewportSize({ width: 390, height: 844 });
      await queue.getByRole("button", { name: "Preview draft.MD" }).click();
      const markdown = ada.getByRole("dialog", { name: "draft.MD" });
      await expect(markdown.getByRole("heading", { name: "Results" })).toBeVisible();
      await expect(markdown.locator("math")).toHaveCount(1);
      await expect(markdown.locator(".cp-node")).toHaveText(["Plan", "Draft", "Review"]);
      await expect(markdown.locator("article")).toContainText("hidden");
      await expect(markdown.locator("article img")).toHaveCount(0);
      await expectNoHorizontalOverflow(ada, "draft Markdown preview");
      await ada.keyboard.press("Escape");
      await queue.getByRole("button", { name: "Preview notes.txt" }).click();
      await expect(ada.getByRole("dialog", { name: "notes.txt" })).toContainText("Review this text");
      await expectNoHorizontalOverflow(ada, "draft text preview");
      await ada.keyboard.press("Escape");
      const notes = queue.locator('[data-file-name="notes.txt"]');
      const opener = notes.getByRole("button", { name: "Preview notes.txt" });
      await expect(opener).toBeFocused();
      await expect(opener).toHaveCSS("outline-style", "none");
      await expect(notes).toHaveCSS("outline-style", "none");
      await ada.keyboard.press("Tab");
      await ada.keyboard.press("Shift+Tab");
      await expect(opener).toBeFocused();
      await expect(notes).toHaveCSS("outline-style", "solid");
      await queue.getByRole("button", { name: "Preview invalid.pdf" }).click();
      const invalid = ada.getByRole("dialog", { name: "invalid.pdf" });
      await expect(invalid).toContainText("No preview available");
      await expect(invalid.locator("iframe")).toHaveCount(0);
      await ada.keyboard.press("Escape");
      await expect(box).toHaveValue("Check these files before sending");
      await expect(queue.getByRole("listitem")).toHaveCount(7);
      await expect(ada).toHaveURL(before);
      await expect(timeline(ada).getByRole("article", { name: /^Message from / })).toHaveCount(0);
    } finally {
      await ada.setViewportSize({ width: 1440, height: 900 });
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-041: successive pasted pictures give the group viewer access on Send without a dialog", async () => {
    test.setTimeout(120_000);
    const [hedy, ada, grace] = accounts;
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "group",
      people: [ids.grace, ids.hedy],
    });
    const bytes = await createPngBytes(ada);
    try {
      await setAccountLanguage(ada, "zh-CN");
      await ada.setViewportSize({ width: 320, height: 600 });
      await visit(ada, `#/chat/c/${room.id}`);
      const box = ada.getByRole("textbox", { name: "消息", exact: true });
      const queue = ada.locator(".ch-queue-item");
      for (const count of [1, 2]) {
        if (count === 2) await ada.setViewportSize({ width: 390, height: 844 });
        for (let index = 0; index < count; index++) await pasteImage(box, bytes);
        await expect(queue).toHaveCount(count);
        await expect(queue.filter({ hasText: "发送后 2 人可查看" })).toHaveCount(count);
        await expect(queue.first().getByRole("button", { name: /^查看图片 / })).toHaveAccessibleDescription(
          /发送后 2 人可查看/,
        );
        // The accessible description can be complete even when the visible audience is clipped.
        for (const status of await queue.locator(".ch-queue-status.ready").all()) {
          expect(await status.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
        }
        if (count === 2) await box.fill("Details");
        await expectNoHorizontalOverflow(ada, "picture access on send");
        await ada.screenshot({ path: test.info().outputPath(`picture-access-${count}.png`), animations: "disabled" });
        const sent = ada.waitForResponse(api("capabilities/chat.message.send"));
        await ada.getByRole("button", { name: "发送消息", exact: true }).click();
        const response = await sent;
        expect(response.ok()).toBe(true);
        const posted = (await response.json()) as ChatMessage;
        expect(posted.files).toHaveLength(count);
        await expect(queue).toHaveCount(0);
        await expect(ada.getByRole("dialog", { name: "有些人无法打开这些文件" })).toHaveCount(0);
        for (const file of posted.files) {
          expect(file.shared).toBe("viewer");
          expect(await call(grace, "drive.access.explain", { id: file.id })).toMatchObject({ role: "viewer" });
          expect((await hedy.request.get(api(`files/${file.id}/content`))).ok()).toBe(true);
        }
      }
    } finally {
      await ada.setViewportSize({ width: 1440, height: 900 });
      await setAccountLanguage(ada, "en-US");
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-041: a Drive link with a pasted image still asks before either file is shared", async () => {
    const [, ada, grace] = accounts;
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: `Picture and document ${Date.now()}`,
      people: [ids.grace],
    });
    const doc = await make(ada, "doc", `Private notes ${Date.now()}`);
    try {
      await openConversation(ada, room.id);
      const box = ada.getByRole("textbox", { name: "Message", exact: true });
      await pasteImage(box, await createPngBytes(ada));
      await expect(ada.locator(".ch-queue-item")).toContainText("1 viewer on send");
      await box.fill(`${PAGE}/#/file/${doc}`);
      await expect(ada.locator(".ch-queue-item")).toContainText("Only you");
      await box.press("Enter");
      const dialog = ada.getByRole("dialog", { name: "Some people can't open these files" });
      await expect(dialog).toContainText("Private notes");
      await expect(dialog).toContainText("Pasted image");
      await dialog.getByRole("button", { name: "Cancel" }).click();
      await expect(ada.locator(".ch-queue-item")).toHaveCount(1);
      expect((await grace.request.get(api(`files/${doc}/content`))).status()).toBe(404);
    } finally {
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-041: reconnect checks for new guests before retrying a picture", async () => {
    const [hedy, ada, grace] = accounts;
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: `Queued picture ${Date.now()}`,
      people: [ids.hedy],
      allowsGuests: true,
    });
    const url = api("capabilities/chat.message.send");
    const requests: { id: string; files: string[]; share?: string }[] = [];
    try {
      await openConversation(ada, room.id);
      const box = ada.getByRole("textbox", { name: "Message", exact: true });
      await pasteImage(box, await createPngBytes(ada));
      await expect(ada.locator(".ch-queue-item")).toContainText("1 viewer on send");
      await ada.route(url, (route) => {
        requests.push(route.request().postDataJSON());
        return requests.length === 1 ? route.abort() : route.continue();
      });
      await box.press("Enter");
      const retry = ada.getByRole("article", { name: "Not sent" }).getByRole("button", { name: "Try again" });
      await expect(retry).toBeVisible();
      expect(requests[0].share).toBe("viewer");
      await call(hedy, "organization.member.update", { userId: ids.grace, role: "guest" });
      await call(ada, "chat.member.add", { conversation: room.id, people: [ids.grace], history: { mode: "none" } });
      const checked = ada.waitForResponse(api("capabilities/chat.file.check"));
      await ada.evaluate(() => window.dispatchEvent(new Event("online")));
      expect(await (await checked).json()).toMatchObject({ external: true });
      await expect(retry).toBeVisible();
      expect(requests).toHaveLength(1);
      await retry.click();
      const dialog = ada.getByRole("dialog", { name: "Sharing with people outside your organization" });
      await dialog.getByRole("radio", { name: "Don't share" }).check();
      await dialog.getByRole("button", { name: "Send without sharing" }).click();
      await expect(retry).toHaveCount(0);
      await expect.poll(() => requests.length).toBe(2);
      expect(requests[1].id).toBe(requests[0].id);
      expect(requests[1].share).toBeUndefined();
      expect((await grace.request.get(api(`files/${requests[0].files[0]}/content`))).ok()).toBe(false);
    } finally {
      await ada.unroute(url);
      await call(hedy, "organization.member.update", { userId: ids.grace, role: "member" });
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-041: a refused send restores the saved picture and asks before retrying", async () => {
    const [, ada] = accounts;
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: `Retry picture ${Date.now()}`,
      people: [ids.grace],
    });
    try {
      await openConversation(ada, room.id);
      const box = ada.getByRole("textbox", { name: "Message", exact: true });
      await pasteImage(box, await createPngBytes(ada));
      const card = ada.locator(".ch-queue-item");
      await expect(card).toContainText("1 viewer on send");
      await ada.route(
        api("capabilities/chat.message.send"),
        (route) => route.fulfill({ status: 403, json: { code: "forbidden", message: "Not now." } }),
        { times: 1 },
      );
      await box.press("Enter");
      await expect(card).toContainText("Ready");
      await box.press("Enter");
      const access = ada.getByRole("dialog", { name: "Some people can't open these files" });
      await expect(access).toContainText("Pasted image");
      await access.getByRole("button", { name: "Cancel" }).click();
    } finally {
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-AT-151: mixed paste is one edit and draft uploads stay private until sent", async () => {
    const info = test.info();
    test.setTimeout(150_000);
    const [, ada, grace] = accounts;
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: `Mixed paste ${Date.now()}`,
      people: [ids.grace],
    });
    const name = `Orbit-${Date.now()}.txt`;
    const files = async () =>
      ((await (await ada.request.get(api("files"))).json()) as { name: string }[]).filter((file) => file.name === name);
    try {
      await openConversation(ada, room.id);
      const box = ada.getByRole("textbox", { name: "Message", exact: true });
      const queue = ada.getByRole("list", { name: "Queued attachments" });
      const paste = async () => {
        await box.focus();
        await box.evaluate(
          (element, { image, name }) => {
            const data = new DataTransfer();
            data.setData("text/plain", "Orbit briefing");
            data.setData(
              "text/html",
              "<p><strong>Orbit</strong> briefing</p><img src='cid:chart'><script>bad()</script>",
            );
            data.items.add(new File([new Uint8Array(image)], "chart.png", { type: "image/png" }));
            data.items.add(new File(["Agenda"], name, { type: "text/plain" }));
            element.dispatchEvent(
              new ClipboardEvent("paste", { bubbles: true, cancelable: true, clipboardData: data }),
            );
          },
          { image: await createPngBytes(ada), name },
        );
        await expect(queue.locator(".ready.ch-queue-item")).toHaveCount(2);
        await expect(box.locator("strong")).toHaveText("Orbit");
        await expect(box).not.toContainText("bad()");
      };
      await box.fill("Intro ");
      await paste();
      expect(await files()).toHaveLength(0);
      const options = ada.getByRole("button", { name: "Paste options" });
      await options.click();
      await expect(ada.getByRole("button", { name: "Paste as plain text" })).toBeVisible();
      await ada.screenshot({ path: info.outputPath("mixed-options.png"), animations: "disabled" });
      await ada.getByRole("button", { name: "Paste as plain text" }).click();
      await expect(queue).toHaveCount(0);
      await expect(box).toHaveValue("Intro Orbit briefing");
      await box.press("ControlOrMeta+z");
      await expect(box).toHaveValue("Intro ");
      await paste();
      await box.press("ControlOrMeta+z");
      await expect(queue).toHaveCount(0);
      await expect(box).toHaveValue("Intro ");
      await paste();
      await ada.reload();
      await expect(queue.locator(".ready.ch-queue-item")).toHaveCount(2);
      await expect(box.locator("strong")).toHaveText("Orbit");
      expect(await files()).toHaveLength(0);
      // The server commits the restored picture but the browser never receives that response.
      // Retrying must use its original session, even though the local File is gone.
      let completed = "";
      await ada.route(
        "**/workspace-api/uploads/*",
        async (route) => {
          completed = route.request().url();
          expect((await route.fetch()).status()).toBe(200);
          await route.abort("failed");
        },
        { times: 1 },
      );
      await ada.getByRole("button", { name: "Send message", exact: true }).click();
      const retry = queue.getByRole("button", { name: "Retry uploading chart.png" });
      await expect(retry).toBeVisible();
      const replay = ada.waitForResponse(
        (response) => response.url() === completed && response.request().method() === "PATCH",
      );
      await retry.click();
      expect((await replay).status()).toBe(200);
      await expect(queue.locator(".ready.ch-queue-item")).toHaveCount(2);
      await ada.getByRole("button", { name: "Send message", exact: true }).click();
      const dialog = ada.getByRole("dialog", { name: "Some people can't open these files" });
      await expect(dialog).toBeVisible();
      await dialog.getByRole("button", { name: "Share and send" }).click();
      await openConversation(grace, room.id);
      await expect(message(timeline(grace), "Orbit briefing")).toContainText(name);
      expect(await files()).toHaveLength(1);
    } finally {
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-AT-151: Office bitmap choices, safe images, attachment limits and audio playback", async () => {
    const info = test.info();
    test.setTimeout(150_000);
    const [, ada, grace] = accounts;
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: `Sheet paste ${Date.now()}`,
      people: [ids.grace],
    });
    const tracker = "https://example.invalid/clipboard-image";
    let requests = 0;
    await ada.route(tracker, (route) => {
      requests++;
      return route.abort();
    });
    try {
      await openConversation(ada, room.id);
      const box = ada.getByRole("textbox", { name: "Message", exact: true });
      const queue = ada.getByRole("list", { name: "Queued attachments" });
      const image = await createPngBytes(ada);
      const audio = Array.from(readFileSync(new URL("./support/silent-microphone.ogg", import.meta.url)));
      const paste = async (kind: "excess" | "inline-excess" | "html" | "sheet" | "sound") => {
        await box.focus();
        await box.evaluate(
          (element, { image, audio, tracker, kind }) => {
            const data = new DataTransfer();
            if (kind === "excess") {
              data.setData("text/plain", "do not split");
              for (let i = 0; i < 21; i++) data.items.add(new File(["sample"], i + ".txt"));
            } else if (kind === "inline-excess") {
              data.setData("text/plain", "reject the whole batch");
              data.setData(
                "text/html",
                Array.from(
                  { length: 21 },
                  (_, i) => `<img src="data:image/png;base64,${btoa(String.fromCharCode(...image, i))}">`,
                ).join(""),
              );
            } else if (kind === "html") {
              const source = "data:image/png;base64," + btoa(String.fromCharCode(...image));
              data.setData(
                "text/html",
                `<img src="cid:diagram"><img src="${tracker}"><img src="${source}"><img src="${source}"><div style="display:none"><img src="${source} "></div>`,
              );
              data.items.add(new File([new Uint8Array(image)], "diagram.png", { type: "image/png" }));
            } else if (kind === "sheet") {
              data.setData("text/plain", "Orbit\tDate\tRatio\r\nDelta\t\t45%\r\nAlpha\tToday\t\r\n");
              data.setData(
                "text/html",
                "<table><tr><th>Orbit</th><th>Date</th><th>Ratio</th></tr><tr><td>Delta</td><td></td><td>45%</td></tr><tr><td>Alpha</td><td>Today</td><td></td></tr></table>",
              );
              data.items.add(new File([new Uint8Array(image)], "image.png", { type: "image/png" }));
            } else {
              data.items.add(new File([new Uint8Array(audio)], "Orbit.ogg", { type: "audio/ogg" }));
            }
            element.dispatchEvent(
              new ClipboardEvent("paste", { bubbles: true, cancelable: true, clipboardData: data }),
            );
          },
          { kind, image, audio, tracker },
        );
      };
      await paste("excess");
      await expect(ada.getByText(/Attach up to 20 files/)).toBeVisible();
      await paste("inline-excess");
      await expect(ada.getByText(/Attach up to 20 files/)).toBeVisible();
      await expect(box).toHaveValue("");
      await expect(queue).toHaveCount(0);
      await paste("html");
      await expect(queue.locator(".ch-queue-item.ready")).toHaveCount(2);
      await expect(ada.getByText(/Some content could not be pasted/)).toBeVisible();
      expect(requests).toBe(0);
      await box.press("ControlOrMeta+z");
      await expect(queue).toHaveCount(0);
      await paste("sheet");
      const header = ["Orbit", "Date", "Ratio"];
      const cells = ["Delta", "", "45%", "Alpha", "Today", ""];
      await expect(box.locator("th")).toHaveText(header);
      await expect(box.locator("td")).toHaveText(cells);
      await expect(queue).toHaveCount(0);
      await ada.getByRole("button", { name: "Paste options" }).click();
      await ada.getByRole("button", { name: "Paste as image" }).click();
      await expect(box).toHaveValue("");
      const card = queue.getByRole("listitem");
      const save = card.getByRole("button", { name: "Save image.png to Drive" });
      const actions = card.locator(".ch-queue-actions");
      await expect(save).toBeEnabled();
      await box.hover();
      await expect(actions).toHaveCSS("opacity", "0");
      const bounds = await card.boundingBox();
      await card.hover();
      await expect(actions).toHaveCSS("opacity", "1");
      expect(await card.boundingBox()).toEqual(bounds);
      await box.hover();
      await card.getByRole("button", { name: "View image image.png" }).focus();
      await ada.keyboard.press("Tab");
      await expect(save).toBeFocused();
      await expect(actions).toHaveCSS("opacity", "1");
      await save.press("Enter");
      await expect(save).toHaveCount(0);
      await ada.getByRole("button", { name: "Send message", exact: true }).click();
      const access = ada.getByRole("dialog", { name: "Some people can't open these files" });
      await expect(access).toContainText("image.png");
      await access.getByRole("button", { name: "Cancel" }).click();
      await box.press("ControlOrMeta+z");
      await expect(queue).toHaveCount(0);
      await paste("sheet");
      await paste("sound");
      await expect(queue.locator(".ch-queue-item.ready")).toHaveCount(1);
      await ada.getByRole("button", { name: "Send message", exact: true }).click();
      await ada.getByRole("button", { name: "Share and send" }).click();
      await openConversation(grace, room.id);
      await expect(timeline(grace).locator("th")).toHaveText(header);
      await expect(timeline(grace).locator("td")).toHaveText(cells);
      const player = timeline(grace).locator("audio");
      await expect(player).toHaveAttribute("preload", "none");
      await player.evaluate((element) => (element as HTMLAudioElement).play());
      await grace.screenshot({ path: info.outputPath("sheet-and-audio.png"), animations: "disabled" });
      await expectNoHorizontalOverflow(grace, "table and audio");
    } finally {
      await ada.unroute(tracker);
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-AT-151: multi-file drag-and-drop queue, simulated failure with Retry & Remove, and clipboard image paste", async () => {
    test.setTimeout(180_000);
    const [, ada, grace] = accounts;
    const stamp = Date.now();
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: `Upload Queue ${stamp}`,
      people: [ids.grace],
    });
    const pngBytes = await createPngBytes(ada, 280, 180, "#0b57d0");
    const pastedBytes = await createPngBytes(ada, 220, 140, "#137333");
    const alphaName = `alpha-${stamp}.png`;
    const retryName = `retry-me-${stamp}.txt`;
    const removeName = `drop-failed-${stamp}.txt`;
    let retryAttempts = 0;

    const filesRoute = "**/workspace-api/uploads";
    try {
      await openConversation(ada, room.id);
      const box = ada.getByRole("textbox", { name: "Message", exact: true });
      const draftText = `Media drop bundle ${stamp}`;
      await box.fill(draftText);

      // Fail starting retryName once and removeName always, before either reaches the draft.
      await ada.route(filesRoute, async (route) => {
        if (route.request().method() === "POST") {
          const body = route.request().postDataJSON() as { name?: string } | null;
          if (body?.name === retryName && retryAttempts === 0) {
            retryAttempts += 1;
            await route.fulfill({
              status: 500,
              contentType: "application/json",
              body: JSON.stringify({ message: "Simulated transient upload error" }),
            });
            return;
          }
          if (body?.name === removeName) {
            await route.fulfill({
              status: 500,
              contentType: "application/json",
              body: JSON.stringify({ message: "Simulated permanent upload error" }),
            });
            return;
          }
        }
        await route.continue();
      });

      const droppedFiles = [
        { name: alphaName, type: "image/png", bytes: pngBytes },
        { name: retryName, type: "text/plain", bytes: [...Buffer.from("retry payload")] },
        { name: removeName, type: "text/plain", bytes: [...Buffer.from("remove payload")] },
      ];

      // Drag-over shows clear visual highlight without disturbing typed text.
      await dispatchComposerDrag(ada, droppedFiles, "over");
      await expect(ada.locator(".ch-composer")).toHaveAttribute("data-drag-over", "true");
      await expect(ada.locator(".ch-drop-banner")).toContainText("Drop files to attach");
      await expect(box).toHaveValue(draftText);

      // Drop queues all 3 files; alpha succeeds, retryName & removeName fail.
      await dispatchComposerDrag(ada, droppedFiles, "drop");
      await expect(ada.locator(".ch-composer")).not.toHaveAttribute("data-drag-over", "true");
      await expect(box).toHaveValue(draftText);

      const queue = ada.getByRole("list", { name: "Queued attachments" });
      const alphaItem = queue.locator(`[data-file-name="${alphaName}"]`);
      const retryItem = queue.locator(`[data-file-name="${retryName}"]`);
      const removeItem = queue.locator(`[data-file-name="${removeName}"]`);

      await expect(alphaItem).toHaveAttribute("data-upload-state", "ready", { timeout: 15_000 });
      await expect(alphaItem.locator(".ch-queue-thumb img")).toBeVisible();
      await expect(retryItem).toHaveAttribute("data-upload-state", "failed", { timeout: 15_000 });
      await expect(retryItem).toContainText("Simulated transient upload error");
      await expect(removeItem).toHaveAttribute("data-upload-state", "failed", { timeout: 15_000 });

      // Failed attachments block Send (both button and Enter key) and never send partial attachments.
      const sendButton = ada.getByRole("button", { name: "Send message", exact: true });
      await expect(sendButton).toBeDisabled();
      await box.press("Enter");
      await expect(
        ada
          .getByRole("alert")
          .filter({ hasText: "Wait for uploads to finish or remove failed attachments before sending." }),
      ).toBeVisible();
      await expect(message(timeline(ada), draftText)).toHaveCount(0);

      // Measure desktop composer queue geometry.
      const queueBox = await queue.boundingBox();
      console.log("[chat-media] composer queue (1440x900):", JSON.stringify(queueBox));
      expect(queueBox).not.toBeNull();
      await expectNoHorizontalOverflow(ada, "composer-queue-desktop");

      // Remove the permanently failed item; retry the transient failure.
      await removeItem.getByRole("button", { name: `Remove ${removeName}` }).click();
      await expect(removeItem).toHaveCount(0);
      await expect(sendButton).toBeDisabled();

      await retryItem.getByRole("button", { name: `Retry uploading ${retryName}` }).click();
      await expect(retryItem).toHaveAttribute("data-upload-state", "ready", { timeout: 15_000 });

      // Paste an image from the clipboard into the same composer queue.
      await pasteImage(box, pastedBytes);

      const pastedItem = queue.locator('[data-file-name^="Pasted image"]');
      await expect(pastedItem).toHaveAttribute("data-upload-state", "ready", { timeout: 15_000 });
      await expect(pastedItem.locator(".ch-queue-thumb img")).toBeVisible();
      await expect(sendButton).toBeEnabled();

      // Send triggers the normal Drive sharing check dialog (CHAT-041).
      await sendButton.click();
      const accessDialog = ada.getByRole("dialog", { name: "Some people can't open these files" });
      await expect(accessDialog).toBeVisible();
      await accessDialog.getByRole("radio", { name: /Share with this conversation/ }).check();
      await accessDialog.getByRole("button", { name: "Share and send" }).click();

      const sentRow = message(timeline(ada), draftText);
      await expect(sentRow).toBeVisible({ timeout: 15_000 });
      await expect(sentRow.getByRole("group", { name: `File: ${alphaName}` })).toBeVisible();
      await expect(sentRow.getByRole("link", { name: retryName, exact: true })).toBeVisible();
      await expect(sentRow.getByRole("group", { name: /File: Pasted image/ })).toBeVisible();
      await expect(sentRow).not.toContainText(removeName);

      // Verify uploaded files landed in the conversation's Drive upload folder.
      const { folder } = await call<{ folder: string }>(ada, "chat.upload.prepare", { conversation: room.id });
      const driveFiles = (await (await ada.request.get(api("files"))).json()) as {
        id: string;
        name: string;
        parentId: string | null;
      }[];
      const inFolder = driveFiles.filter((file) => file.parentId === folder).map((file) => file.name);
      expect(inFolder).toEqual(expect.arrayContaining([alphaName, retryName, expect.stringMatching(/^Pasted image/)]));
      expect(inFolder).not.toContain(removeName);

      // Grace sees all 3 attachments as authorized cards.
      await openConversation(grace, room.id);
      await expect(
        message(timeline(grace), draftText).getByRole("group", { name: `File: ${alphaName}` }),
      ).toBeVisible();
    } finally {
      await ada.unroute(filesRoute).catch(() => {});
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-AT-152: page through pictures in a draft and across messages, then copy the current full image", async () => {
    test.setTimeout(120_000);
    const [, ada, grace] = accounts;
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: `Gallery ${Date.now()}`,
      people: [ids.grace],
    });
    try {
      await openConversation(ada, room.id);
      const one = { name: "first.png", type: "image/png", bytes: await createPngBytes(ada, 640, 420) };
      const two = { name: "second.png", type: "image/png", bytes: await createPngBytes(ada, 820, 560, "#137333") };
      const notes = { name: "notes.txt", type: "text/plain", bytes: [...Buffer.from("Notes")] };
      const queue = ada.getByRole("list", { name: "Queued attachments" });
      await dispatchComposerDrag(ada, [one, notes, two], "drop");
      await expect(queue.locator(".ch-queue-item.ready")).toHaveCount(3, { timeout: 15_000 });
      await queue.getByRole("button", { name: "View image first.png" }).click();
      await ada.getByRole("button", { name: "Next image" }).click();
      await expect(ada.getByRole("dialog", { name: "Image viewer: second.png" })).toBeVisible();
      await ada.keyboard.press("Escape");
      await ada.getByRole("textbox", { name: "Message", exact: true }).fill("Two pictures");
      await ada.getByRole("button", { name: "Send message", exact: true }).click();
      const share = ada.getByRole("dialog", { name: "Some people can't open these files" });
      await share.getByRole("radio", { name: /Share with this conversation/ }).check();
      await share.getByRole("button", { name: "Share and send" }).click();
      await expect(message(timeline(ada), "Two pictures")).toBeVisible();
      const { messages } = await call<{ messages: ChatMessage[] }>(ada, "chat.message.list", { conversation: room.id });
      const first = messages
        .find((entry) => entry.text === "Two pictures")!
        .files.find((file) => file.name === one.name)!;
      await call(ada, "chat.message.send", { conversation: room.id, text: "Again", files: [first.id] });
      await call(ada, "chat.message.send", { conversation: room.id, text: "Same picture", files: [first.id] });

      await openConversation(grace, room.id);
      // Keep writes in this test page. Inspect the PNG a browser would put on the clipboard.
      await grace.evaluate(() => {
        Object.defineProperty(navigator, "clipboard", {
          configurable: true,
          value: {
            async write([item]: ClipboardItem[]) {
              const image = await createImageBitmap(await item.getType("image/png"));
              document.body.dataset.copiedImage = `${image.width}x${image.height}`;
              image.close();
            },
          },
        });
      });
      const opener = message(timeline(grace), "Two pictures").getByRole("button", { name: "View image first.png" });
      await opener.click();
      const viewer = grace.getByRole("dialog", { name: /^Image viewer:/ });
      const previous = viewer.getByRole("button", { name: "Previous image" });
      const next = viewer.getByRole("button", { name: "Next image" });
      await expect(previous).toBeDisabled();
      await expect(viewer).toContainText("1 / 4");
      await viewer.getByRole("button", { name: "Zoom in" }).click();
      await grace.keyboard.press("ArrowRight");
      await expect(viewer).toHaveAccessibleName("Image viewer: first.png");
      await next.click();
      await expect(viewer).toHaveAccessibleName("Image viewer: second.png");
      await expect(viewer.getByTestId("lightbox-zoom-level")).toHaveText("100%");
      await viewer.getByRole("button", { name: "Copy image" }).click();
      await expect(viewer.getByText("Image copied")).toBeVisible();
      await expect(grace.locator("body")).toHaveAttribute("data-copied-image", "820x560");
      await grace.keyboard.press("ArrowRight");
      await expect(viewer).toContainText("3 / 4");
      const copy = viewer.getByRole("button", { name: "Copy image" });
      await expect(copy).toBeEnabled();
      // The current image stays visible when its owner restricts copying. Keep the prior clipboard intact.
      await call(ada, "drive.access.settings.update", {
        id: first.id,
        key: "copy",
        value: "editor",
        expectedVersion: 0,
      });
      await copy.click();
      await expect(viewer.getByText("Couldn't copy the image.")).toBeVisible();
      await expect(grace.locator("body")).toHaveAttribute("data-copied-image", "820x560");
      await viewer.getByRole("button", { name: "Zoom in" }).click();
      await next.press("Enter");
      await expect(viewer).toContainText("4 / 4");
      await expect(viewer.getByTestId("lightbox-zoom-level")).toHaveText("100%");
      await expect(next).toBeDisabled();
      await grace.keyboard.press("Shift+Tab");
      await expect(previous).toBeFocused();
      await grace.keyboard.press("ArrowLeft");
      await expect(viewer).toContainText("3 / 4");
      await previous.click();
      await expect(viewer).toHaveAccessibleName("Image viewer: second.png");
      await copy.click();
      await expect(viewer.getByText("Image copied")).toBeVisible();
      await previous.click();
      await expect(previous).toBeDisabled();
      await grace.keyboard.press("Tab");
      await expect(viewer.locator(":focus")).toHaveCount(1);
      await grace.keyboard.press("Escape");
      await expect(opener).toBeFocused();

      // On narrow screens the arrows sit below the image. Pinching its center must not move it.
      await grace.setViewportSize({ width: 390, height: 844 });
      await opener.click();
      await expect(copy).toBeEnabled();
      const picture = viewer.locator(".ch-lightbox-image");
      const box = (await picture.boundingBox())!;
      await picture.dispatchEvent("wheel", {
        ctrlKey: true,
        deltaY: -100 * Math.log(2),
        clientX: Math.round(box.x + box.width / 2),
        clientY: Math.round(box.y + box.height / 2),
      });
      await expect(viewer.getByTestId("lightbox-zoom-level")).toHaveText("200%");
      const zoomed = (await picture.boundingBox())!;
      expect(Math.abs(zoomed.y + zoomed.height / 2 - (box.y + box.height / 2))).toBeLessThan(2);
      await grace.keyboard.press("Escape");
    } finally {
      await grace.setViewportSize({ width: 1440, height: 900 });
      await grace.evaluate(() => Reflect.deleteProperty(navigator, "clipboard"));
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-AT-152 (image & non-media): in-chat zoom/pan lightbox preserves route, focus & scroll; non-media opens in a new tab with a return link", async () => {
    test.setTimeout(180_000);
    const [, ada, grace] = accounts;
    const stamp = Date.now();
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: `Image Lightbox ${stamp}`,
      people: [ids.grace],
    });
    const imageName = `diagram-${stamp}.png`;
    const textName = `spec-${stamp}.txt`;
    const pngBytes = await createPngBytes(ada, 640, 420, "#0b57d0");

    try {
      // Seed filler messages above and below so the timeline has genuine scroll range.
      for (let index = 1; index <= 14; index += 1) {
        await call(ada, "chat.message.send", {
          conversation: room.id,
          text: `Earlier context message #${index} (${stamp})`,
        });
      }

      await openConversation(ada, room.id);
      await dispatchComposerDrag(
        ada,
        [
          { name: imageName, type: "image/png", bytes: pngBytes },
          { name: textName, type: "text/plain", bytes: [...Buffer.from(`Spec body ${stamp}`)] },
        ],
        "drop",
      );
      const queue = ada.getByRole("list", { name: "Queued attachments" });
      await expect(queue.locator(`[data-file-name="${imageName}"]`)).toHaveAttribute("data-upload-state", "ready", {
        timeout: 15_000,
      });
      await expect(queue.locator(`[data-file-name="${textName}"]`)).toHaveAttribute("data-upload-state", "ready", {
        timeout: 15_000,
      });

      // Editing the first image must not move it behind the other attachments.
      await queue.getByRole("button", { name: `View image ${imageName}` }).click();
      await ada
        .getByRole("dialog", { name: `Image viewer: ${imageName}` })
        .getByRole("button", { name: "Edit", exact: true })
        .click();
      await ada.getByTestId("image-annotator").getByRole("button", { name: "Done" }).click();
      await expect(queue.locator(".ch-queue-item.ready")).toHaveCount(2);
      await expect(queue.locator(".ch-queue-name")).toHaveText([imageName, textName]);

      const anchorText = `Review diagram ${stamp}`;
      await ada.getByRole("textbox", { name: "Message", exact: true }).fill(anchorText);
      await ada.getByRole("button", { name: "Send message", exact: true }).click();
      const accessDialog = ada.getByRole("dialog", { name: "Some people can't open these files" });
      await accessDialog.getByRole("radio", { name: /Share with this conversation/ }).check();
      await accessDialog.getByRole("button", { name: "Share and send" }).click();
      await expect(message(timeline(ada), anchorText)).toBeVisible({ timeout: 15_000 });

      for (let index = 1; index <= 14; index += 1) {
        await call(ada, "chat.message.send", {
          conversation: room.id,
          text: `Follow-up discussion #${index} (${stamp})`,
        });
      }

      // Open in Grace's desktop browser, scroll to the image message in the middle of the timeline.
      await grace.setViewportSize({ width: 1440, height: 900 });
      await openConversation(grace, room.id);
      const imageRow = message(timeline(grace), anchorText);
      await imageRow.scrollIntoViewIfNeeded();
      const imageTrigger = imageRow.getByRole("button", { name: `View image ${imageName}` });
      await expect(imageTrigger).toBeVisible();
      const imageCard = imageRow.getByRole("group", { name: `File: ${imageName}`, exact: true });
      await expect(imageCard.getByText(imageName, { exact: true })).toHaveCount(0);
      await expect(imageCard.getByText("Open", { exact: true })).toHaveCount(0);

      const scrollBefore = await timeline(grace).evaluate((el) => el.scrollTop);
      const maxScroll = await timeline(grace).evaluate((el) => el.scrollHeight - el.clientHeight);
      expect(maxScroll).toBeGreaterThan(100);
      expect(scrollBefore).toBeGreaterThan(0);
      const hashBefore = await grace.evaluate(() => location.hash);

      // Click image preview -> opens in-chat lightbox WITHOUT changing location.hash.
      await imageTrigger.click();
      const lightbox = grace.getByRole("dialog", { name: `Image viewer: ${imageName}` });
      await expect(lightbox).toBeVisible();
      await expect(lightbox).toHaveAttribute("aria-modal", "true");
      await expect(lightbox.getByRole("button", { name: "Next image" })).toHaveCount(0);
      await expect(lightbox.getByRole("button", { name: "Previous image" })).toHaveCount(0);
      expect(await grace.evaluate(() => location.hash)).toBe(hashBefore);

      const fullImg = lightbox.locator(".ch-lightbox-image");
      await expect(fullImg).toBeVisible();
      await expect(lightbox.getByTestId("lightbox-zoom-level")).toHaveText("100%");

      // Pixel scrolling pans in both axes. A trackpad pinch arrives as Ctrl+wheel in Chromium.
      const zoom = lightbox.getByTestId("lightbox-zoom-level");
      await fullImg.hover();
      await grace.mouse.wheel(0, 40);
      await expect(zoom).toHaveText("100%");
      const fitted = (await fullImg.boundingBox())!;
      await fullImg.dispatchEvent("wheel", {
        ctrlKey: true,
        deltaY: -100 * Math.log(2),
        clientX: Math.round(fitted.x + fitted.width / 2 + 40),
        clientY: Math.round(fitted.y + fitted.height / 2),
      });
      await expect(zoom).toHaveText("200%");
      await expect(fullImg).toHaveAttribute("data-pan-x", "-40");
      await grace.mouse.wheel(32, -28);
      await expect(fullImg).toHaveAttribute("data-pan-x", "-72");
      await expect(fullImg).toHaveAttribute("data-pan-y", "28");
      await expect(zoom).toHaveText("200%");
      await grace.mouse.wheel(0, -10000);
      await expect(fullImg).toHaveAttribute("data-pan-y", String(Math.round(fitted.height / 2)));
      await grace.keyboard.press("0");
      await expect(fullImg).toHaveAttribute("data-pan-y", "0");

      // Zoom in via button (+) and keyboard (+).
      await lightbox.getByRole("button", { name: "Zoom in" }).click();
      await expect(lightbox.getByTestId("lightbox-zoom-level")).toHaveText("150%");
      await grace.keyboard.press("+");
      await expect(lightbox.getByTestId("lightbox-zoom-level")).toHaveText("200%");

      // Pan by dragging the zoomed image with the mouse.
      const imgBox = (await fullImg.boundingBox())!;
      expect(imgBox).not.toBeNull();
      const cx = imgBox.x + imgBox.width / 2;
      const cy = imgBox.y + imgBox.height / 2;
      await grace.mouse.move(cx, cy);
      await grace.mouse.down();
      await grace.mouse.move(cx + 80, cy + 50, { steps: 5 });
      await grace.mouse.up();
      expect(Number(await fullImg.getAttribute("data-pan-x"))).toBeGreaterThan(20);
      expect(Number(await fullImg.getAttribute("data-pan-y"))).toBeGreaterThan(15);

      // Zoom out via button (-) and keyboard (-), then Reset via Reset button and '0' key.
      await lightbox.getByRole("button", { name: "Zoom out" }).click();
      await expect(lightbox.getByTestId("lightbox-zoom-level")).toHaveText("150%");
      await lightbox.getByRole("button", { name: "Reset" }).click();
      await expect(lightbox.getByTestId("lightbox-zoom-level")).toHaveText("100%");
      expect(await fullImg.getAttribute("data-pan-x")).toBe("0");
      expect(await fullImg.getAttribute("data-pan-y")).toBe("0");

      await grace.keyboard.press("=");
      await expect(lightbox.getByTestId("lightbox-zoom-level")).toHaveText("150%");
      await grace.keyboard.press("0");
      await expect(lightbox.getByTestId("lightbox-zoom-level")).toHaveText("100%");

      // Measure desktop lightbox bar & controls.
      const barBox = await lightbox.locator(".ch-lightbox-bar").boundingBox();
      console.log("[chat-media] lightbox bar (1440x900):", JSON.stringify(barBox));
      await expectNoHorizontalOverflow(grace, "lightbox-desktop");

      // Close via Escape -> restores focus to trigger AND preserves timeline scroll position.
      await grace.keyboard.press("Escape");
      await expect(lightbox).toHaveCount(0);
      expect(await grace.evaluate(() => location.hash)).toBe(hashBefore);
      await expect(imageTrigger).toBeFocused();
      const scrollAfter = await timeline(grace).evaluate((el) => el.scrollTop);
      console.log(`[chat-media] timeline scroll preservation: before=${scrollBefore}, after=${scrollAfter}`);
      expect(Math.abs(scrollAfter - scrollBefore)).toBeLessThanOrEqual(2);

      // Phone viewport (390×844): lightbox fits with zero overflow and >=44px touch targets.
      await grace.setViewportSize({ width: 390, height: 844 });
      await openConversation(grace, room.id);
      const mobileImageRow = message(timeline(grace), anchorText);
      await mobileImageRow.scrollIntoViewIfNeeded();
      await mobileImageRow.getByRole("button", { name: `View image ${imageName}` }).click();
      await expect(lightbox).toBeVisible();
      const mobileCloseBox = await lightbox.getByRole("button", { name: "Close image viewer" }).boundingBox();
      const mobileZoomInBox = await lightbox.getByRole("button", { name: "Zoom in" }).boundingBox();
      console.log(
        "[chat-media] lightbox buttons (390x844):",
        JSON.stringify({ close: mobileCloseBox, zoomIn: mobileZoomInBox }),
      );
      expect(mobileCloseBox!.width).toBeGreaterThanOrEqual(44);
      expect(mobileCloseBox!.height).toBeGreaterThanOrEqual(44);
      expect(mobileZoomInBox!.width).toBeGreaterThanOrEqual(44);
      expect(mobileZoomInBox!.height).toBeGreaterThanOrEqual(44);
      await expectNoHorizontalOverflow(grace, "lightbox-phone");
      await grace.keyboard.press("Escape");
      await expect(lightbox).toHaveCount(0);
      await grace.setViewportSize({ width: 1440, height: 900 });
      await openConversation(grace, room.id);

      // The text viewer opens separately and still links back to the original message.
      const returnRow = message(timeline(grace), anchorText);
      await returnRow.scrollIntoViewIfNeeded();
      const opening = grace.waitForEvent("popup");
      await returnRow.getByRole("link", { name: textName, exact: true }).click();
      const viewer = await opening;
      await expect(returnRow).toBeVisible();
      await expect(viewer.getByRole("heading", { name: textName })).toBeVisible({ timeout: 15_000 });
      await expect(viewer.getByText(`Spec body ${stamp}`)).toBeVisible();
      await viewer.getByRole("link", { name: "Back to conversation" }).click();
      await expect(message(timeline(viewer), anchorText)).toBeVisible({ timeout: 15_000 });
      await viewer.close();
    } finally {
      await grace.setViewportSize({ width: 1440, height: 900 }).catch(() => {});
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });

  test("CHAT-AT-152 (video & revoked cards): zero pre-play bytes, 206 Range seek inline, codec/non-range fallbacks, unmount cleanup & restricted card protection", async () => {
    test.setTimeout(180_000);
    const [, ada, grace] = accounts;
    const stamp = Date.now();
    const room = await call<ConversationView>(ada, "chat.conversation.create", {
      kind: "space",
      name: `Inline Video ${stamp}`,
      people: [ids.grace],
    });
    const fixture = buildSeekableVideoFixture();
    const videoName = `demo-${stamp}-${fixture.name}`;
    const nonRangeName = `nonrange-${stamp}-${fixture.name}`;
    const corruptName = `corrupt-${stamp}.mp4`;
    const secretImageName = `secret-image-${stamp}.png`;
    const secretImgBytes = await createPngBytes(ada, 240, 160, "#c5221f");

    try {
      // Upload valid seekable video, non-range test video, corrupt video, and image through the ordinary composer.
      await openConversation(ada, room.id);
      await dispatchComposerDrag(
        ada,
        [
          { name: videoName, type: fixture.mimeType, bytes: [...fixture.bytes] },
          { name: nonRangeName, type: fixture.mimeType, bytes: [...fixture.bytes] },
          { name: corruptName, type: "video/mp4", bytes: [...Buffer.from("not-a-valid-video-stream-at-all")] },
          { name: secretImageName, type: "image/png", bytes: secretImgBytes },
        ],
        "drop",
      );
      const queue = ada.getByRole("list", { name: "Queued attachments" });
      for (const name of [videoName, nonRangeName, corruptName, secretImageName]) {
        await expect(queue.locator(`[data-file-name="${name}"]`)).toHaveAttribute("data-upload-state", "ready", {
          timeout: 30_000,
        });
      }
      const draftVideo = queue.locator(`[data-file-name="${videoName}"]`);
      await expect(draftVideo.getByText(videoName, { exact: true })).toBeVisible();
      await draftVideo.getByRole("button", { name: `Play video ${videoName}` }).click();
      const preview = ada.getByRole("dialog", { name: videoName });
      await expect.poll(() => preview.locator("video").evaluate((video) => video.videoWidth)).toBeGreaterThan(0);
      await expect(preview.getByRole("button", { name: "Edit", exact: true })).toHaveCount(0);
      const player = await preview.locator("video").elementHandle();
      await preview.getByRole("button", { name: "Close video player" }).click();
      await expect
        .poll(() =>
          player.evaluate((video) => video instanceof HTMLVideoElement && video.paused && !video.hasAttribute("src")),
        )
        .toBe(true);
      await player.dispose();
      const msgText = `Video showcase ${stamp}`;
      await ada.getByRole("textbox", { name: "Message", exact: true }).fill(msgText);
      await ada.getByRole("button", { name: "Send message", exact: true }).click();
      const accessDialog = ada.getByRole("dialog", { name: "Some people can't open these files" });
      await accessDialog.getByRole("radio", { name: /Share with this conversation/ }).check();
      await accessDialog.getByRole("button", { name: "Share and send" }).click();
      await expect(message(timeline(ada), msgText)).toBeVisible({ timeout: 15_000 });

      // Look up Drive file ids from the sent message so we can track exact /content requests.
      const listed = await call<{
        messages: { id: string; text: string; files: { id: string; name?: string; preview?: string }[] }[];
      }>(ada, "chat.message.list", { conversation: room.id });
      const sent = listed.messages.find((entry) => entry.text === msgText)!;
      const videoId = sent.files.find((file) => file.name === videoName)!.id;
      const nonRangeId = sent.files.find((file) => file.name === nonRangeName)!.id;
      const imageId = sent.files.find((file) => file.name === secretImageName)!.id;

      // Track ALL requests & responses to the video's /content endpoint in Grace's browser.
      const videoRequests: { url: string; range: string | null }[] = [];
      const videoResponses: { status: number; contentRange: string | null; contentLength: number }[] = [];
      const onRequest = (req: Request) => {
        if (req.url().includes(`/workspace-api/files/${videoId}/content`)) {
          videoRequests.push({ url: req.url(), range: req.headers()["range"] ?? null });
        }
      };
      const onResponse = (res: Response) => {
        if (res.url().includes(`/workspace-api/files/${videoId}/content`)) {
          videoResponses.push({
            status: res.status(),
            contentRange: res.headers()["content-range"] ?? null,
            contentLength: Number(res.headers()["content-length"] ?? "0"),
          });
        }
      };
      grace.on("request", onRequest);
      grace.on("response", onResponse);

      try {
        await grace.setViewportSize({ width: 1440, height: 900 });
        await openConversation(grace, room.id);
        const graceRow = message(timeline(grace), msgText);
        const videoCard = graceRow.getByRole("group", { name: `File: ${videoName}` });
        await expect(videoCard).toBeVisible();
        await expect(videoCard.locator(".ch-video-card")).toHaveAttribute("data-video-state", "poster");
        await expect(videoCard.locator("video")).toHaveCount(0);
        await expect(videoCard.getByText(videoName, { exact: true })).toHaveCount(0);
        await expect(videoCard.getByText("Open", { exact: true })).toHaveCount(0);
        const surface = await videoCard.locator(".ch-video-poster").boundingBox();
        const play = await videoCard.locator(".ch-video-play").boundingBox();
        expect(Math.abs(play!.x + play!.width / 2 - surface!.x - surface!.width / 2)).toBeLessThan(1);
        expect(Math.abs(play!.y + play!.height / 2 - surface!.y - surface!.height / 2)).toBeLessThan(1);

        // CRITICAL: Zero requests to original video bytes before clicking Play!
        await grace.waitForTimeout(400);
        expect(videoRequests, "Original video /content must NOT be requested before Play").toHaveLength(0);

        const hashBefore = await grace.evaluate(() => location.hash);
        const posterBox = await videoCard.locator(".ch-video-poster").boundingBox();
        console.log("[chat-media] video poster (1440x900):", JSON.stringify(posterBox));

        // Click Play -> mounts native <video> inline inside the bubble without navigating away.
        await videoCard.getByRole("button", { name: `Play video ${videoName}` }).click();
        expect(await grace.evaluate(() => location.hash)).toBe(hashBefore);
        const videoEl = videoCard.locator("video.ch-video-player");
        await expect(videoCard.getByText(videoName, { exact: true })).toHaveCount(0);
        await expect(videoEl).toBeVisible();

        // Wait for metadata, then seek near the end to trigger HTTP 206 Partial Content byte range.
        const duration = await videoEl.evaluate(
          (el: HTMLVideoElement) =>
            new Promise<number>((resolve, reject) => {
              if (el.readyState >= 1 && Number.isFinite(el.duration) && el.duration > 0) {
                resolve(el.duration);
                return;
              }
              const timer = window.setTimeout(() => reject(new Error("Timed out waiting for video metadata")), 15_000);
              el.addEventListener(
                "loadedmetadata",
                () => {
                  window.clearTimeout(timer);
                  resolve(el.duration);
                },
                { once: true },
              );
              el.addEventListener(
                "error",
                () => {
                  window.clearTimeout(timer);
                  reject(new Error(`Video error: ${el.error?.code}`));
                },
                { once: true },
              );
            }),
        );
        expect(duration).toBeGreaterThan(2);

        const targetTime = Math.min(duration - 1, Math.max(2, duration * 0.85));
        const seekedTime = await videoEl.evaluate(
          (el: HTMLVideoElement, seekTo: number) =>
            new Promise<number>((resolve, reject) => {
              const timer = window.setTimeout(() => reject(new Error("Timed out waiting for video seek")), 15_000);
              el.addEventListener(
                "seeked",
                () => {
                  window.clearTimeout(timer);
                  resolve(el.currentTime);
                },
                { once: true },
              );
              el.currentTime = seekTo;
            }),
          targetTime,
        );
        expect(Math.abs(seekedTime - targetTime)).toBeLessThan(1.5);

        // Verify HTTP 206 Partial Content Range requests were issued by <video> and seek transferred < full size.
        await expect
          .poll(() =>
            videoResponses.some(
              (entry) => entry.status === 206 && Boolean(entry.contentRange) && entry.contentLength > 1,
            ),
          )
          .toBe(true);
        const media206s = videoResponses.filter((entry) => entry.status === 206 && entry.contentLength > 1);
        console.log(
          "[chat-media] video 206 responses:",
          JSON.stringify({ fullSize: fixture.bytes.byteLength, count: media206s.length, responses: videoResponses }),
        );
        expect(media206s.length).toBeGreaterThanOrEqual(1);
        if (fixture.large) {
          // Seeking issues a real non-zero-offset HTTP 206 Partial Content response with transferred bytes < full size.
          const seekRange = media206s.some((entry) => {
            const match = /^bytes (\d+)-(\d+)\/(\d+)$/.exec(entry.contentRange ?? "");
            return Boolean(match && Number(match[1]) > 0 && entry.contentLength < fixture.bytes.byteLength);
          });
          expect(seekRange).toBe(true);
        }

        // Measure inline video player on desktop and phone (390×844).
        const playerBox = await videoCard.locator(".ch-video-stage").boundingBox();
        console.log("[chat-media] video player (1440x900):", JSON.stringify(playerBox));
        await expectNoHorizontalOverflow(grace, "video-desktop");

        await grace.setViewportSize({ width: 390, height: 844 });
        const mobileCloseBox = await videoCard.getByRole("button", { name: "Close video player" }).boundingBox();
        console.log("[chat-media] video close button (390x844):", JSON.stringify(mobileCloseBox));
        expect(mobileCloseBox!.width).toBeGreaterThanOrEqual(44);
        expect(mobileCloseBox!.height).toBeGreaterThanOrEqual(44);
        await expectNoHorizontalOverflow(grace, "video-phone");
        await grace.setViewportSize({ width: 1440, height: 900 });

        // Close/collapse player releases <video> cleanly.
        await videoCard.getByRole("button", { name: "Close video player" }).click();
        await expect(videoCard.locator("video")).toHaveCount(0);
        await expect(videoCard.locator(".ch-video-card")).toHaveAttribute("data-video-state", "poster");

        // Codec / playback failure renders localized error and Drive / Download fallbacks.
        const corruptCard = graceRow.getByRole("group", { name: `File: ${corruptName}` });
        await corruptCard.getByRole("button", { name: `Play video ${corruptName}` }).click();
        const errorBox = corruptCard.locator(".ch-video-error");
        await expect(errorBox).toBeVisible({ timeout: 15_000 });
        await expect(errorBox).toContainText("This video can't be played in this browser.");
        await expect(errorBox.getByRole("link", { name: "Open in Drive" })).toBeVisible();
        await expect(errorBox.getByRole("link", { name: "Download" })).toBeVisible();

        // Non-range source fallback: intercept nonRangeId /content as 200 OK without Accept-Ranges.
        const nonRangePattern = `**/workspace-api/files/${nonRangeId}/content`;
        await grace.route(nonRangePattern, async (route) => {
          await route.fulfill({
            status: 200,
            headers: { "Content-Type": fixture.mimeType, "Cache-Control": "private, no-store" },
            body: fixture.bytes,
          });
        });
        try {
          const nonRangeCard = graceRow.getByRole("group", { name: `File: ${nonRangeName}` });
          await nonRangeCard.getByRole("button", { name: `Play video ${nonRangeName}` }).click();
          const notice = nonRangeCard.locator(".ch-video-notice");
          await expect(notice).toBeVisible({ timeout: 15_000 });
          await expect(notice).toContainText("Seeking is unavailable for this video source");
          await expect(notice.getByRole("link", { name: "Open in Drive" })).toBeVisible();
          await nonRangeCard.getByRole("button", { name: "Close video player" }).click();
        } finally {
          await grace.unroute(nonRangePattern).catch(() => {});
        }

        // Revoked / restricted image & video cards reveal NO preview, NO video player, and NO filename!
        await call(ada, "drive.access.revoke", { id: imageId, subject: { kind: "chat.conversation", id: room.id } });
        await call(ada, "drive.access.revoke", { id: videoId, subject: { kind: "chat.conversation", id: room.id } });

        const revokedRequests: string[] = [];
        const trackRevoked = (req: Request) => {
          if (
            req.url().includes(`/workspace-api/files/${imageId}/content`) ||
            req.url().includes(`/workspace-api/files/${videoId}/content`)
          ) {
            revokedRequests.push(req.url());
          }
        };
        grace.on("request", trackRevoked);
        try {
          await openConversation(grace, room.id);
          const afterRevokeRow = message(timeline(grace), msgText);
          await expect(afterRevokeRow).toBeVisible();
          await expect(afterRevokeRow.locator('[data-testid="resource-card"][data-state="restricted"]')).toHaveCount(2);
          await expect(afterRevokeRow.getByRole("group", { name: "You don't have access" })).toHaveCount(2);
          await expect(afterRevokeRow).not.toContainText(secretImageName);
          await expect(afterRevokeRow).not.toContainText(videoName);
          await expect(afterRevokeRow.locator(`img[alt="${secretImageName}"]`)).toHaveCount(0);
          await expect(afterRevokeRow.locator(`img[alt="${videoName}"]`)).toHaveCount(0);
          await expect(afterRevokeRow.getByRole("button", { name: `Play video ${videoName}` })).toHaveCount(0);
          await expect(afterRevokeRow.locator("video")).toHaveCount(0);
          expect(revokedRequests).toHaveLength(0);
        } finally {
          grace.off("request", trackRevoked);
        }
      } finally {
        grace.off("request", onRequest);
        grace.off("response", onResponse);
      }
    } finally {
      await grace.setViewportSize({ width: 1440, height: 900 }).catch(() => {});
      await call(ada, "chat.conversation.delete", { conversation: room.id }).catch(() => {});
    }
  });
});

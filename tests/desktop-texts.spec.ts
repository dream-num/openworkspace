import { expect, test } from "@playwright/test";
import { desktopLanguages } from "../scripts/desktop-texts.ts";

/*
 * The desktop client brings English and Chinese along. It asks the workspace for every other language, and by the mark
 * of what it has whether that is still the same.
 */

test("the workspace has the desktop client's texts in every language", async ({ request }) => {
  await Promise.all(
    desktopLanguages.map(async (tag) => {
      const answer = await request.get(`/desktop-texts/${tag}.json`);
      expect(answer.ok(), tag).toBe(true);
      const texts = (await answer.json()) as Record<string, [string, string]>;
      expect(Object.keys(texts).length, tag).toBeGreaterThan(5_000);
      expect(texts["ui.cancel"][0], tag).toBe("Cancel");
      expect(texts["ui.cancel"][1], tag).not.toBe("Cancel");
      // The names of everything a flow can do, which are read once somebody opens the flows.
      const others = await request.get(`/desktop-texts/${tag}.names.json`);
      expect(others.ok(), tag).toBe(true);
      const names = (await others.json()) as Record<string, [string, string]>;
      expect(Object.keys(names).length, tag).toBeGreaterThan(1_000);
      expect(Object.keys(names).filter((id) => id in texts)).toEqual([]);
    }),
  );
});

test("a language that did not change is not sent again", async ({ request }) => {
  const first = await request.get("/desktop-texts/ja-JP.json");
  const { etag } = first.headers();
  test.skip(!etag, "The preview of a build marks no file.");
  const again = await request.get("/desktop-texts/ja-JP.json", { headers: { "If-None-Match": etag } });
  expect(again.status()).toBe(304);
});

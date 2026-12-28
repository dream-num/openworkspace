import { readdirSync } from "node:fs";
import { expect, test } from "@playwright/test";

/*
 * The desktop client brings no pictures of the templates along. It asks the workspace where they are, so every one of
 * them has to be in that list and has to answer.
 */

const pictures = (folder: string, before = "") =>
  readdirSync(folder, { recursive: true, encoding: "utf8" })
    .filter((file) => file.endsWith(".webp"))
    .map((file) => before + file.replaceAll("\\", "/").slice(0, -".webp".length));

test("the workspace says where the picture of every template is", async ({ request }) => {
  const list = (await (await request.get("/starter-covers.json")).json()) as Record<string, string>;
  const wanted = [...pictures("modules/office/client/covers"), ...pictures("modules/sites/client/covers", "site/")];
  expect(Object.keys(list).sort()).toEqual(wanted.sort());
  const wrong: string[] = [];
  await Promise.all(
    Object.entries(list).map(async ([name, address]) => {
      const picture = await request.get(address);
      if (picture.headers()["content-type"] !== "image/webp") wrong.push(name);
    }),
  );
  expect(wrong).toEqual([]);
});

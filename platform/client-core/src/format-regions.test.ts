import assert from "node:assert/strict";
import { test } from "node:test";
import { interfaceLanguages } from "@open-workspace/core/localization";
import { formatRegionChoices } from "./format-regions.ts";

test("Simplified Chinese offers the four regional formats together (GLB-004)", () => {
  const choices = formatRegionChoices("zh-CN");
  assert.deepEqual(
    choices.filter(({ tag }) => tag.startsWith("zh-")),
    [
      { tag: "zh-CN", name: "中国大陆" },
      { tag: "zh-HK", name: "香港" },
      { tag: "zh-MO", name: "澳门" },
      { tag: "zh-TW", name: "台湾" },
    ],
  );
});

test("other interface languages keep their existing order and local region names", () => {
  const tags = [...interfaceLanguages.map(({ tag }) => tag), "en-GB"];
  for (const { tag: locale } of interfaceLanguages) {
    if (locale === "zh-CN") continue;
    const choices = formatRegionChoices(locale);
    assert.deepEqual(
      choices.map(({ tag }) => tag),
      tags,
      locale,
    );
    const names = new Intl.DisplayNames(locale, { type: "region" });
    for (const code of ["CN", "HK", "TW"]) {
      assert.equal(choices.find(({ tag }) => tag === `zh-${code}`)?.name, names.of(code), locale);
    }
  }
});

test("region names follow the interface language even when the device adds another format (GLB-004)", () => {
  const formats = (locale: string) =>
    Object.fromEntries(formatRegionChoices(locale, "en-HK", "en-CN", "zh-MO").map(({ tag, name }) => [tag, name]));
  const chinese = formats("zh-CN");
  assert.equal(chinese["zh-CN"], "中文（中国大陆）");
  assert.equal(chinese["en-CN"], "英语（中国大陆）");
  assert.equal(chinese["zh-HK"], "中文（香港）");
  assert.equal(chinese["en-HK"], "英语（香港）");
  assert.equal(chinese["zh-MO"], "澳门");
  assert.equal(chinese["zh-TW"], "台湾");
  assert.equal(formats("en-US")["zh-TW"], "Taiwan");
  assert.equal(formats("zh-TW")["zh-TW"], "台灣");
  assert.equal(formats("zh-HK")["zh-TW"], "台灣");
});

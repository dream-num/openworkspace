import assert from "node:assert/strict";
import { existsSync, globSync, readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { formatting } from "../modules/chat/client/shortcuts.ts";
import { mailKeys } from "../modules/mail/client/shortcuts.ts";
import {
  casesOf,
  closing,
  desktopLanguages,
  desktopParts,
  desktopTexts,
  FIRST_WINDOW,
  named,
  OWN,
  split,
  values,
} from "./desktop-texts.ts";

const texts = desktopTexts();
const read = (file) => (existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {});

/** The plurals and choices of a message, those inside of others included. */
function choices(text, out = []) {
  for (let at = text.indexOf("{"); at >= 0; at = text.indexOf("{", at)) {
    const end = closing(text, at);
    assert.ok(end > at, `a brace is not closed in ${text}`);
    const [name, kind, cases] = split(text.slice(at + 1, end));
    // `{percent, number}` has a form and no cases.
    if (cases && /^(plural|select|selectordinal)$/.test(kind)) {
      out.push({ name, kind, keys: casesOf(cases).map(([key]) => key) });
      for (const [, words] of casesOf(cases)) choices(words, out);
    }
    at = end + 1;
  }
  return out;
}

/** What is wrong with a translation, by what the client does with it. */
function wrong(tag, english, text) {
  if (!text?.trim()) return "is empty";
  if (values(text) !== values(english)) return `takes {${values(text)}}, not {${values(english)}}`;
  const plurals = new Set(new Intl.PluralRules(tag).resolvedOptions().pluralCategories);
  const asked = choices(english);
  for (const { name, kind, keys } of choices(text)) {
    if (!keys.includes("other")) return `has no "other" for ${name}`;
    const known =
      kind === "plural"
        ? (key) => key.startsWith("=") || plurals.has(key)
        : // Where the English has no choice, a language chooses by the word it is given, as for an article.
          (key) => {
            const same = asked.filter((one) => one.name === name && one.kind === kind);
            return !same.length || same.some((one) => one.keys.includes(key));
          };
    const odd = keys.find((key) => !known(key));
    if (odd) return `has a case "${odd}" for ${name}`;
  }
}

test("the client's own translations are of texts it has, and fit them", () => {
  const { english } = texts;
  for (const [folder, ids] of [
    [OWN, texts.own],
    [FIRST_WINDOW, texts.first],
  ]) {
    const tags = readdirSync(folder).map((file) => file.replace(".json", ""));
    const known = new Set(["en", "zh-CN", ...desktopLanguages]);
    assert.deepEqual(
      tags.filter((tag) => !known.has(tag)),
      [],
      `${folder} has a language the page has not`,
    );
    for (const tag of desktopLanguages) {
      const said = read(`${folder}/${tag}.json`);
      // A text that the page says too has its translation there, and one that was removed needs none.
      const needless = Object.keys(said).filter((id) => !ids.includes(id));
      assert.deepEqual(needless, [], `${folder}/${tag}.json: take these out`);
      const bad = Object.entries(said).flatMap(([id, text]) => {
        const problem = wrong(tag, english[id], text);
        return problem ? [`${id} ${problem}`] : [];
      });
      assert.deepEqual(bad, [], `${folder}/${tag}.json`);
    }
  }
});

test("the first window has every text in every language, for no workspace gives them", () => {
  for (const tag of desktopLanguages) {
    const said = read(`${FIRST_WINDOW}/${tag}.json`);
    const lacking = texts.first.filter((id) => !said[id]);
    assert.deepEqual(lacking, [], `${FIRST_WINDOW}/${tag}.json`);
  }
});

test("the menus and shortcut lists have labels in every interface language", () => {
  const menus = Object.keys(texts.english).filter((id) => id.startsWith("shell.menu."));
  const shortcuts = [
    ...Object.keys(texts.page.get("en-US")).filter((id) => id.startsWith("workspace.shortcuts.")),
    ...Object.keys(formatting).map((name) => `chat.${name}`),
    ...Object.keys(mailKeys).map((name) => `mail.web.${name}`),
  ];
  for (const [tag, page] of texts.page) {
    for (const id of shortcuts) assert.ok(page[id]?.trim(), `${tag} ${id}`);
    for (const id of menus) {
      const label = tag === "en-US" ? texts.english[id] : tag === "zh-CN" ? texts.chinese[id] : texts.text(tag, id);
      assert.ok(label?.trim(), `${tag} ${id}`);
    }
  }
});

test("a region and a language have the names of the page", () => {
  for (const id of Object.keys(texts.english)) {
    // The names of the client's own two languages stand in its catalogs.
    for (const [tag, catalog] of [
      ["en-US", texts.english],
      ["zh-CN", texts.chinese],
    ]) {
      const name = named(tag, id);
      if (name) assert.equal(catalog[id], name, tag + " " + id);
    }
  }
  assert.equal(named("fr-FR", "contacts.region.JP"), "Japon");
  assert.equal(named("de-DE", "shell.regionName.pt-BR"), "Brasilien");
  assert.equal(named("ja-JP", "todos.name"), undefined);
});

test("every language has what the client says, as the page says it where both say the same", () => {
  for (const tag of desktopLanguages) {
    const packs = desktopParts.map((part) => texts.pack(tag, part));
    const pack = Object.assign({}, ...packs);
    assert.equal(Object.keys(pack).length, packs[0] && packs.flatMap(Object.keys).length, "a text is in one file");
    const said = Object.keys(pack).length / Object.keys(texts.english).length;
    // A text that is new in the client may wait for its translation, and is shown in English until then.
    assert.ok(said > 0.95, `${tag} has ${Math.round(said * 100)} % of the client's texts`);
    for (const [id, [english, text]] of Object.entries(pack)) {
      assert.equal(english, texts.english[id], id);
      // What the server says in English has its Chinese to be held against.
      assert.equal(wrong(tag, english || texts.chinese[id], text), undefined, `${tag} ${id}`);
    }
  }
});

test("what the client takes from the page is there under its own ids", () => {
  const said = (id) => texts.pack("de-DE")[id] ?? texts.pack("de-DE", "names")[id];
  // The assistant's own, a family with other ids here, a single one, an app's name, a template, a kind in a sentence.
  for (const id of [
    "copilot.desk.ask",
    "agents.capability.drive.file.search",
    "shell.first.later",
    "flows.module.files",
    "office.doc.template.annualreport",
    "office.sheet.create",
  ])
    assert.ok(said(id)?.[1], id);
  assert.deepEqual(said("office.sheet.create"), ["Create new spreadsheet", "Neu erstellen: Tabelle"]);
  // Two texts of the page have this id, one in the module's server. The client shows the page's.
  assert.equal(said("copilot.device.offline")[0], "Offline");
  // The server says in English what a step asks for.
  const asked = Object.entries(texts.pack("de-DE", "names")).filter(([id]) => id.startsWith("flows.actionInput."));
  assert.ok(asked.length > 1000 && asked.every(([, [english]]) => english === ""));

  const ids = Object.keys(texts.english);
  for (const file of globSync("apps/desktop/{shell,apps/*}/page.json")) {
    const { kinds: _, ...parts } = JSON.parse(readFileSync(file, "utf8"));
    for (const { families = [] } of Object.values(parts))
      for (const [begins, own] of families)
        assert.ok(
          ids.some((id) => id.startsWith(own) && texts.same.get(id)?.startsWith(begins)),
          `${file}: the page has nothing under ${begins}`,
        );
  }
});

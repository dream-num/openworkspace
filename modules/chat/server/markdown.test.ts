import assert from "node:assert/strict";
import { test } from "node:test";
import { blocks } from "@open-workspace/chat-contracts/text";
import type { Block, Inline } from "@open-workspace/chat-contracts/text";
import { markdownToChat } from "./markdown.ts";

/** What a reader sees: `<b>` and the like around the words, one block a line. */
const read = (nodes: Inline[]): string =>
  nodes
    .map((node) =>
      "children" in node
        ? `<${node.type}>${read(node.children)}</${node.type}>`
        : node.type === "code"
          ? `<code>${node.text}</code>`
          : node.type === "link"
            ? `<link ${node.href}>${node.text}</link>`
            : node.text,
    )
    .join("");
const seen = (markdown: string) =>
  blocks(markdownToChat(markdown))
    .map((block: Block) =>
      block.type === "code"
        ? `<pre>${block.text}</pre>`
        : block.type === "list"
          ? block.items.map((item, at) => `${block.ordered ? `${at + 1}.` : "-"} ${read(item)}`).join("\n")
          : read(block.children),
    )
    .join("\n");

test("titles, bold, italic and struck words keep their look, whatever stands around them", () => {
  assert.equal(
    seen("### Cause\nEach line was **rounded**, *twice*. ~~Tax~~ is right."),
    "<bold>Cause</bold>\nEach line was <bold>rounded</bold>, <italic>twice</italic>. <strike>Tax</strike> is right.",
  );
  assert.equal(
    seen("## **\u6807\u9898**\n**\u539f\u56e0**\uff1a\u6bcf\u884c**\u5206\u522b**\u820d\u5165"),
    "<bold>\u6807\u9898</bold>\n<bold>\u539f\u56e0</bold>\uff1a\u6bcf\u884c<bold>\u5206\u522b</bold>\u820d\u5165",
  );
  assert.equal(
    seen("**Run `node --test` first**, then __push__"),
    "<bold>Run <code>node --test</code> first</bold>, then <bold>push</bold>",
  );
});

test("code ends where it ends, also before a stop of Chinese and with a backtick in it", () => {
  assert.equal(
    seen("\u63d0\u4ea4\u53f7\u4e3a `aa5a1aa`\uff0c\u5206\u652f\u4e3a `fix/lost-cent`\u3002"),
    "\u63d0\u4ea4\u53f7\u4e3a <code>aa5a1aa</code>\uff0c\u5206\u652f\u4e3a <code>fix/lost-cent</code>\u3002",
  );
  assert.equal(seen("**`x`** and `` a`b ``"), "<bold><code>x</code></bold> and <code>a`b</code>");
});

test("lists and blocks of code are Chat's own", () => {
  assert.equal(seen("* one\n+ **two**\n\n1. first\n2. second"), "- one\n- <bold>two</bold>\n\n1. first\n2. second");
  assert.equal(
    seen("Run:\n```bash\ngit log --format='**%h**'\n# all\n```\nDone"),
    "Run:\n<pre>git log --format='**%h**'\n# all</pre>\nDone",
  );
  assert.equal(seen("````\n```\ninside\n```\n````"), "<pre></pre>\ninside\n<pre></pre>");
  assert.equal(markdownToChat("```\ncut short"), "```\ncut short\n```");
});

test("an address keeps every letter, and words that name another one do not stand over it", () => {
  assert.equal(
    seen("[init](https://code.example.test/o/r/__init__.py) and https://code.example.test/a_b_c~~d~~"),
    "<link https://code.example.test/o/r/__init__.py>init</link> and <link https://code.example.test/a_b_c~~d~~>https://code.example.test/a_b_c~~d~~</link>",
  );
  assert.equal(
    seen("[https://bank.example/login](https://evil.example/x)"),
    "<link https://evil.example/x>https://evil.example/x</link>",
  );
  assert.equal(
    seen("[**bank.example**](https://evil.example/x)"),
    "<link https://evil.example/x>https://evil.example/x</link>",
  );
  assert.equal(
    seen("[www.code.example.test](https://code.example.test/x) [total.js](https://code.example.test/total.js)"),
    "<link https://code.example.test/x>www.code.example.test</link> <link https://code.example.test/total.js>https://code.example.test/total.js</link>",
  );
});

test("no answer keeps the server busy, however long or odd it is", () => {
  const odd = [
    "# a" + " ".repeat(90_000) + "x",
    "__a ".repeat(25_000),
    "~~a ".repeat(25_000),
    "**a ".repeat(25_000),
    "*a ".repeat(30_000),
    "`a ".repeat(30_000),
    "``a` ".repeat(20_000),
    "[a](b" + " ".repeat(90_000),
    "[".repeat(90_000),
    "[a](https://b(".repeat(7_000),
    "- ".repeat(45_000) + "x",
    "```\n" + "\n ".repeat(45_000),
    "https://a.b/".repeat(8_000),
    "# " + "#".repeat(90_000),
    "\n".repeat(90_000) + "x",
  ];
  for (const text of odd) {
    const from = performance.now();
    markdownToChat(text);
    assert.ok(
      performance.now() - from < 1_000,
      `${JSON.stringify(text.slice(0, 12))} took ${Math.round(performance.now() - from)} ms`,
    );
  }
});

test("words that a program put into a block to be passed on are a message", () => {
  assert.equal(
    seen("```text\nHello Ada, **three** commits.\n\nAll tests pass.\n```"),
    "Hello Ada, <bold>three</bold> commits.\n\nAll tests pass.",
  );
  assert.equal(seen("```\nHello Ada\n```\n"), "Hello Ada");
  assert.equal(seen("```js\nconst a = 1;\n```"), "<pre>const a = 1;</pre>");
  assert.equal(seen("```\nfirst\n```\nand\n```\nsecond\n```"), "<pre>first</pre>\nand\n<pre>second</pre>");
});

test("a link to the web stays and a path on the computer is only its name", () => {
  assert.equal(
    seen("See [the pull request](https://example.com/pull/7) and [total.js](/work/shop/src/total.js:8)"),
    "See <link https://example.com/pull/7>the pull request</link> and total.js",
  );
  assert.equal(
    seen("![](https://example.com/a.png)"),
    "<link https://example.com/a.png>https://example.com/a.png</link>",
  );
});

test("what is no Markdown stays as it is", () => {
  for (const text of [
    "2*3*4 = 24",
    "a file_name_here",
    "`**not bold**`",
    "5 * 3 and 4 * 2",
    "https://example.com/a_b_c",
    "- [ ] open",
  ])
    assert.equal(markdownToChat(text), text);
  assert.equal(markdownToChat("Before\n\n---\n\nAfter"), "Before\n\nAfter");
});

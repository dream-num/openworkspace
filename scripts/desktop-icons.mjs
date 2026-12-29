// Copies the icons the desktop client draws from Google Material Symbols into apps/desktop/ui/icons, by the names in
// names.txt there and in each app's apps/desktop/apps/<name>/icons.txt. The page's icons are scripts/icons.mjs. Run
// `node scripts/desktop-icons.mjs` after changing a list, or after the page's own artwork changed: the marks of the apps
// (`app-…`), of uploaded files (`file-…`), of other chats (`chat-…`) and of mail services (`mail-…`) are cut out of the
// page's sprites, so that both clients show the same.
import { copyFileSync, existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const folder = fileURLToPath(new URL("../apps/desktop/ui/icons", import.meta.url));
const symbols = join(
  dirname(createRequire(import.meta.url).resolve("@material-symbols/svg-400/package.json")),
  "outlined",
);
const apps = fileURLToPath(new URL("../apps/desktop/apps", import.meta.url));
const lists = [
  join(folder, "names.txt"),
  ...readdirSync(apps)
    .map((app) => join(apps, app, "icons.txt"))
    .filter(existsSync),
];
const read = (list) =>
  readFileSync(list, "utf8")
    .split("\n")
    .map((line) => line.replace(/#.*/, "").trim())
    .filter(Boolean);
const names = [...new Set(lists.flatMap(read))];
// The page draws a symbol in the form that is made for small sizes, with stronger lines, and one of more than 20 pixels
// in the form for those. The package has the latter alone, so what the page draws too is taken from the page. The large
// forms are the lines of large.txt, which `parts::large` draws.
const page = fileURLToPath(new URL("../platform/client-core/src/ui/icons", import.meta.url));
const large = new Map();
const small = new Map(
  readdirSync(page).flatMap((file) => {
    const code = readFileSync(join(page, file), "utf8");
    const [, name, paths] =
      code.match(/\/\*\* ([a-z0-9_]+) \*\/\nexport const \w+ = \/\*#__PURE__\*\/ symbol\((\{.*\})\);/) ?? [];
    if (!name) return [];
    const { d20, f20, d24, f24 } = JSON.parse(paths);
    if (d24 !== d20) large.set(name, d24);
    if (f24 && f24 !== f20) large.set(`${name}-fill`, f24);
    return [[name, d20], ...(f20 ? [[`${name}-fill`, f20]] : [])];
  }),
);
// A name that ends in `-mirrored` or `-upright` is the symbol before that, turned to the other side or by a quarter, as
// the page's style sheets turn it.
const turns = { mirrored: "matrix(-1 0 0 1 960 0)", upright: "rotate(-90 480 -480)" };
const turn = (name) => turns[name.split("-").at(-1)];
const drawn = (name) => (turn(name) ? name.slice(0, name.lastIndexOf("-")) : name);
const missing = names.filter((name) => !small.has(drawn(name)) && !existsSync(join(symbols, `${drawn(name)}.svg`)));
if (missing.length) {
  console.error(`Material Symbols has no ${missing.join(", ")}.`);
  process.exit(1);
}
const root = fileURLToPath(new URL("..", import.meta.url));
const text = (path) => readFileSync(join(root, path), "utf8");
const sprites = [
  "interfaces/google/product-marks.svg",
  "platform/client-core/src/attachment-marks.svg",
  "modules/identity/client/chat-platform-marks.svg",
  "modules/mail/client/provider-marks.svg",
  ...["forms", "office", "projects", "sites"].map(
    (module) => `modules/${module}/client/product-mark${module === "office" ? "s" : ""}.svg`,
  ),
];
// The client draws an app's mark in one color of its choice. What is white in it is therefore cut out.
const inked = (drawing) =>
  drawing.replace(
    /<g fill="currentColor">(.*?)<\/g>\s*<g fill="white">(.*?)<\/g>/s,
    (_, ink, white) =>
      `<mask id="cut"><path fill="white" d="M0 0h24v24H0z"/><g fill="black">${white.replaceAll('stroke="white"', 'stroke="black"')}</g></mask><g mask="url(#cut)">${ink}</g>`,
  );
const marks = new Map(
  sprites.flatMap((sprite) =>
    [
      ...text(sprite).matchAll(
        /<symbol id="((?:app|chat|file|mail)-[^"]+)" viewBox="([^"]+)"(?: fill="[^"]+")?>(.*?)<\/symbol>/gs,
      ),
    ].map(([, name, box, drawing]) => [
      name,
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${box}">${name.startsWith("app-") ? inked(drawing) : drawing}</svg>\n`,
    ]),
  ),
);
// The star of the agents, in its own colors and as a shape alone.
const star = text("platform/client-core/src/agent-entry.svg");
marks.set("app-agent-color", star);
marks.set(
  "app-agent",
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${star.match(/viewBox="([^"]+)"/)[1]}"><path d="${star.match(/<path d="([^"]+)"/)[1]}"/></svg>\n`,
);
const smartDoc = (form) =>
  text("modules/office/client/glyphs.ts").match(new RegExp(`name: "SmartDoc",.*?${form}: "([^"]+)"`, "s"))[1];
for (const [name, form] of [
  ["app-smartdoc", "f24"],
  ["app-smartdoc-line", "d24"],
])
  marks.set(
    name,
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960"><path d="${smartDoc(form)}"/></svg>\n`,
  );
for (const file of readdirSync(folder)) {
  const name = file.slice(0, -4);
  if (file.endsWith(".svg") && !names.includes(name) && !marks.has(name)) rmSync(join(folder, file));
}
for (const name of names) {
  const [path, to] = [small.get(drawn(name)), join(folder, `${name}.svg`)];
  const turned = turn(name) ? ` transform="${turn(name)}"` : "";
  if (path)
    writeFileSync(
      to,
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960"><path${turned} d="${path}"/></svg>\n`,
    );
  else copyFileSync(join(symbols, `${name}.svg`), to);
}
writeFileSync(
  join(folder, "large.txt"),
  names
    .filter((name) => large.has(name))
    .sort()
    .map((name) => `${name} ${large.get(name)}\n`)
    .join(""),
);
for (const [name, mark] of marks) writeFileSync(join(folder, `${name}.svg`), mark);
console.log(
  `${names.length} icons, ${names.filter((name) => small.has(drawn(name))).length} of them as the page draws them, ${marks.size} marks of the page`,
);

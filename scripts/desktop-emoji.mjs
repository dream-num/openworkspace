/*
 * What the desktop client draws in place of some emoji: the page's own drawings (modules/chat/client/AnimatedEmoji.tsx)
 * as SVG, and the motions of its styles (animated-emoji.css), each as the poses of one round. Run
 * `node scripts/desktop-emoji.mjs` after either changed; `pnpm check` compares.
 */
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const at = (path) => fileURLToPath(new URL(`../${path}`, import.meta.url));
const place = at("apps/desktop/apps/chat/moving-emoji.json");
const POSES = 30;
const fail = (what) => {
  throw new Error(`animated-emoji.css: ${what}. Teach scripts/desktop-emoji.mjs about it.`);
};
const short = (number) => +number.toFixed(4);

// The drawings are JSX. Written as text, each part that moves lies in a group of its own that names its motion.
function write(type, props, ...children) {
  const inner = children
    .flat(Infinity)
    .filter((child) => child != null && child !== false)
    .join("");
  if (type === write) return inner;
  if (typeof type === "function") return type({ ...props, children: inner });
  const { className, key: _key, ...rest } = props ?? {};
  const attributes = Object.entries(rest)
    .map(
      ([name, value]) =>
        ` ${name === "viewBox" ? name : name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}="${value}"`,
    )
    .join("");
  const element = `<${type}${attributes}>${inner}</${type}>`;
  return className ? `<g class="${className}">${element}</g>` : element;
}
const source = "modules/chat/client/AnimatedEmoji.tsx";
const { code } = await transformWithEsbuild(readFileSync(at(source), "utf8"), source, {
  jsx: "transform",
  jsxFactory: "write",
  jsxFragment: "write",
  format: "cjs",
  sourcemap: false,
  tsconfigRaw: {},
});
const module = { exports: {} };
// What it imports is for the pictures of the packs, which are files.
new Function("module", "exports", "require", "write", code)(
  module,
  module.exports,
  () => ({ imageEmojiUrl: () => undefined }),
  write,
);
const { animatedEmoji, EmojiGlyph } = module.exports;
const emoji = animatedEmoji.map((glyph) => {
  const drawing = EmojiGlyph({ value: glyph }).match(/<svg viewBox="0 0 48 48"[^>]*>(.*)<\/svg>/s)?.[1];
  if (!drawing) throw new Error(`${source}: ${glyph} has no drawing of 48 by 48.`);
  return [glyph, drawing];
});

const css = readFileSync(at("modules/chat/client/animated-emoji.css"), "utf8");
const declared = (block) =>
  Object.fromEntries([...block.matchAll(/([\w-]+):\s*([^;}]+)/g)].map(([, name, value]) => [name, value.trim()]));
const frames = new Map(
  [...css.matchAll(/@keyframes ([\w-]+) \{((?:[^{}]*\{[^{}]*\})*)\s*\}/g)].map(([, name, body]) => [
    name,
    [...body.matchAll(/([\d.%,\s]+)\{([^}]*)\}/g)].flatMap(([, times, block]) =>
      times.split(",").map((time) => [parseFloat(time) / 100, declared(block)]),
    ),
  ]),
);

// A transform as what can be told apart in it: where it moves, how far it turns and leans, and how large it makes.
const still = { x: 0, y: 0, turn: 0, lean: 0, wide: 1, high: 1 };
function parted(value) {
  const pose = { ...still };
  for (const [, name, given] of value.matchAll(/(\w+)\(([^)]*)\)/g)) {
    const [one, other] = given.split(",").map((part) => parseFloat(part) / (part.includes("%") ? 100 : 1));
    if (name === "translate") [pose.x, pose.y] = [one, other ?? 0];
    else if (name === "translateX") pose.x = one;
    else if (name === "translateY") pose.y = one;
    else if (name === "rotate") pose.turn = one;
    else if (name === "skewX") pose.lean = one;
    else if (name === "scale") [pose.wide, pose.high] = [one, other ?? one];
    else if (name === "scaleY") pose.high = one;
    else fail(`${name}() is new`);
  }
  return pose;
}
const read = {
  transform: parted,
  translate: (value) => {
    const [x, y] = value.split(/\s+/).map((part) => parseFloat(part) / 100);
    return { ...still, x, y: y ?? 0 };
  },
  opacity: (value) => ({ opacity: +value }),
  "stroke-dashoffset": (value) => ({ offset: +value }),
};
const rest = { transform: still, translate: still, opacity: { opacity: 1 }, "stroke-dashoffset": { offset: 0 } };

// `ease`, with which every style goes from one keyframe to the next unless it says otherwise.
function ease(way) {
  const curve = (t, one, other) => 3 * (1 - t) ** 2 * t * one + 3 * (1 - t) * t ** 2 * other + t ** 3;
  let [low, high] = [0, 1];
  for (let turn = 0; turn < 30; turn++) {
    const middle = (low + high) / 2;
    if (curve(middle, 0.25, 0.25) < way) low = middle;
    else high = middle;
  }
  return curve(low, 0.1, 1);
}
function during(steps, property, time) {
  const given = steps
    .filter(([, block]) => property in block)
    .map(([when, block]) => [when, read[property](block[property])]);
  if (!given.length) return;
  if (!given.some(([when]) => when === 0)) given.push([0, rest[property]]);
  if (!given.some(([when]) => when === 1)) given.push([1, rest[property]]);
  given.sort(([one], [other]) => one - other);
  const next = given.findIndex(([when]) => when > time);
  const [[from, one], [to, other]] = [given[next - 1], given[next]];
  const way = ease((time - from) / (to - from));
  return Object.fromEntries(Object.keys(one).map((name) => [name, one[name] + (other[name] - one[name]) * way]));
}

const all = declared(
  css.match(/\.ch-motion \[class\] \{([^}]*transform-origin[^}]*)\}/)?.[1] ?? fail("no motion has a duration"),
);
const sides = { left: 0, top: 0, center: 0.5, right: 1, bottom: 1 };
const motions = Object.fromEntries(
  [...css.matchAll(/^\s*\.ch-motion \.(\w+) \{([^}]*)\}/gm)].map(([, name, block]) => {
    const {
      "animation-name": animation,
      "transform-origin": origin = all["transform-origin"],
      "stroke-dasharray": dashes,
      ...more
    } = declared(block);
    const steps = frames.get(animation) ?? fail(`.${name} has no keyframes`);
    const unknown = [
      ...Object.keys(more),
      ...steps.flatMap(([, block]) => Object.keys(block).filter((property) => !(property in read))),
    ];
    if (unknown.length) fail(`.${name} uses ${unknown.join(", ")}`);
    const [across, down = "center"] = origin.split(/\s+/);
    const poses = Array.from({ length: POSES }, (_, pose) => {
      const time = pose / POSES;
      const { x, y, turn, lean, wide, high } =
        during(steps, "transform", time) ?? during(steps, "translate", time) ?? still;
      const [sin, cos, tan] = [
        Math.sin((turn * Math.PI) / 180),
        Math.cos((turn * Math.PI) / 180),
        Math.tan((lean * Math.PI) / 180),
      ];
      const matrix = [cos * wide, sin * wide, (cos * tan - sin) * high, (sin * tan + cos) * high, x, y].map(short);
      const { opacity } = during(steps, "opacity", time) ?? {};
      const { offset } = during(steps, "stroke-dashoffset", time) ?? {};
      return [
        matrix,
        [
          opacity !== undefined && ` opacity="${short(opacity)}"`,
          dashes && ` stroke-dasharray="${dashes}" stroke-dashoffset="${short(offset ?? 0)}"`,
        ]
          .filter(Boolean)
          .join(""),
      ];
    });
    return [name, { around: [sides[across], sides[down]], poses }];
  }),
);
for (const [glyph, drawing] of emoji) {
  for (const [, name] of drawing.matchAll(/class="([^"]*)"/g))
    if (!(name in motions)) fail(`${glyph} moves by .${name}, which is not there`);
}

const written = `{
  "round": ${parseFloat(all["animation-duration"]) * 1000},
  "rounds": ${all["animation-iteration-count"]},
  "motions": {
${Object.entries(motions)
  .map(([name, motion]) => `    ${JSON.stringify(name)}: ${JSON.stringify(motion)}`)
  .join(",\n")}
  },
  "emoji": [
${emoji.map((one) => `    ${JSON.stringify(one)}`).join(",\n")}
  ]
}
`;
if (process.argv.includes("--check")) {
  if (readFileSync(place, "utf8") !== written) {
    console.error("The desktop client's moving emoji are older than the page's: run node scripts/desktop-emoji.mjs");
    process.exit(1);
  }
} else {
  writeFileSync(place, written);
  console.log(`${emoji.length} emoji, ${Object.keys(motions).length} motions, ${written.length} bytes`);
}

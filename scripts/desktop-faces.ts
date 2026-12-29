/*
 * The agents' faces for the desktop client (decision 0061). The page draws and moves them with Open Bot Avatar. The
 * client has the package's motion in Rust (apps/desktop/ui/src/face) and takes the shapes from here: the package works
 * the volume of each out of its outline once, and what it finds, the cross sections, the place of the eyes and the
 * room around the body, is written to `faces.bin`. `films.json` holds frames of the package, which the client's tests
 * hold its own to. Run `node scripts/desktop-faces.ts` after the package or a shape changed; `pnpm check` compares.
 */
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { agentShapes } from "../modules/copilot/contracts/agent.ts";
import { shapeDefinition } from "../modules/copilot/contracts/shapes.ts";

const at = (path: string) => fileURLToPath(new URL(`../${path}`, import.meta.url));
// The package gives out pictures, and this needs what they are made of: its own modules, at the version that is pinned.
const inside = (path: string) =>
  import(new URL(`../node_modules/open-bot-avatar/dist/${path}.js`, import.meta.url).href);
const { liveFrame, preparedVolume, ribbonRims } = await inside("render");
const { analyzeBody, eyeCenters, gazeRange } = await inside("validate");
const { hashString, noise } = await inside("motion");
const { createAnimator } = await inside("animator");
const { framePlacement } = await inside("dom/paint");

type Op = [kind: number, ...points: number[]];
const [MOVE, LINE, QUADRATIC, CUBIC, CLOSE, SMOOTH] = [0, 1, 2, 3, 4, 5];
const TAKES: Record<string, number> = { M: 2, L: 2, H: 1, V: 1, Q: 4, T: 2, C: 6, S: 4, A: 7, Z: 0 };

/** An arc as cubic curves, by the SVG specification (appendix B.2.4). */
function arc(x1: number, y1: number, [wide, high, turn, large, sweep, x2, y2]: number[]): Op[] {
  if (!wide || !high) return [[LINE, x2, y2]];
  const [cos, sin] = [Math.cos((turn * Math.PI) / 180), Math.sin((turn * Math.PI) / 180)];
  const [dx, dy] = [(x1 - x2) / 2, (y1 - y2) / 2];
  const [px, py] = [cos * dx + sin * dy, -sin * dx + cos * dy];
  const grow = Math.sqrt(Math.max(1, (px / wide) ** 2 + (py / high) ** 2));
  const [rx, ry] = [Math.abs(wide) * grow, Math.abs(high) * grow];
  const off = (rx * py) ** 2 + (ry * px) ** 2;
  const share = (large === sweep ? -1 : 1) * Math.sqrt(Math.max(0, ((rx * ry) ** 2 - off) / off));
  const [qx, qy] = [(share * rx * py) / ry, (-share * ry * px) / rx];
  const [ox, oy] = [cos * qx - sin * qy + (x1 + x2) / 2, sin * qx + cos * qy + (y1 + y2) / 2];
  const from = Math.atan2((py - qy) / ry, (px - qx) / rx);
  let span = Math.atan2((-py - qy) / ry, (-px - qx) / rx) - from;
  if (sweep && span < 0) span += 2 * Math.PI;
  else if (!sweep && span > 0) span -= 2 * Math.PI;
  const pieces = Math.max(1, Math.ceil(Math.abs(span) / (Math.PI / 2) - 1e-6));
  const step = span / pieces;
  const pull = (4 / 3) * Math.tan(step / 4);
  const on = (u: number, v: number) => [cos * rx * u - sin * ry * v + ox, sin * rx * u + cos * ry * v + oy];
  return Array.from({ length: pieces }, (_, piece) => {
    const [a, b] = [from + piece * step, from + (piece + 1) * step];
    return [
      CUBIC,
      ...on(Math.cos(a) - pull * Math.sin(a), Math.sin(a) + pull * Math.cos(a)),
      ...on(Math.cos(b) + pull * Math.sin(b), Math.sin(b) - pull * Math.cos(b)),
      ...on(Math.cos(b), Math.sin(b)),
    ];
  });
}

/** An outline in absolute moves, lines, curves and closings. A quadratic that goes on smoothly names only its end. */
function read(d: string): Op[] {
  const ops: Op[] = [];
  let [x, y, startX, startY, pullX, pullY, before] = [0, 0, 0, 0, 0, 0, ""];
  for (const [, letter, rest] of d.matchAll(/([a-z])([^a-z]*)/gi)) {
    const kind = letter.toUpperCase();
    const takes = TAKES[kind];
    if (takes === undefined) throw new Error(`An outline has the command ${letter}, which this does not read.`);
    if (kind === "Z") {
      ops.push([CLOSE]);
      [x, y, before] = [startX, startY, ""];
      continue;
    }
    const numbers = (rest.match(/[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?/gi) ?? []).map(Number);
    if (!numbers.length || numbers.length % takes) throw new Error(`Cannot read ${letter}${rest} of an outline.`);
    for (let from = 0; from < numbers.length; from += takes) {
      let given = numbers.slice(from, from + takes);
      if (letter !== kind) {
        if (kind === "A") given = [...given.slice(0, 5), given[5] + x, given[6] + y];
        else if (kind === "V") given = [given[0] + y];
        else given = given.map((number, index) => number + (index % 2 ? y : x));
      }
      if (kind === "H") given = [given[0], y];
      if (kind === "V") given = [x, given[0]];
      const mirrored = [2 * x - pullX, 2 * y - pullY];
      const smooth = kind === "T";
      if (smooth) given = [...(before === "Q" ? mirrored : [x, y]), ...given];
      if (kind === "S") given = [...(before === "C" ? mirrored : [x, y]), ...given];
      const curve = kind === "Q" || kind === "T" ? "Q" : kind === "C" || kind === "S" ? "C" : "";
      if (curve) [pullX, pullY] = given.slice(-4, -2);
      if (kind === "A") ops.push(...arc(x, y, given));
      else if (smooth && before === "Q") ops.push([SMOOTH, ...given.slice(-2)]);
      else if (curve) ops.push([curve === "Q" ? QUADRATIC : CUBIC, ...given]);
      else ops.push([kind === "M" && from === 0 ? MOVE : LINE, ...given]);
      [x, y] = given.slice(-2);
      if (kind === "M" && from === 0) [startX, startY] = [x, y];
      before = curve;
    }
  }
  return ops;
}

/** Numbers one after the other, as `apps/desktop/ui/src/face/shapes.rs` reads them. */
class Writer {
  #bytes: number[] = [];
  byte(value: number) {
    if (value !== (value & 255)) throw new Error(`${value} is no byte.`);
    this.#bytes.push(value);
  }
  float(value: number) {
    this.#bytes.push(...new Uint8Array(new Float32Array([value]).buffer));
  }
  /** A whole number of any size, small ones in one byte. */
  whole(value: number) {
    let left = value;
    while (left >= 128) {
      this.#bytes.push((left % 128) | 128);
      left = Math.floor(left / 128);
    }
    this.byte(left);
  }
  signed(value: number) {
    this.whole(value < 0 ? -2 * value - 1 : 2 * value);
  }
  text(value: string) {
    const bytes = new TextEncoder().encode(value);
    this.byte(bytes.length);
    this.#bytes.push(...bytes);
  }
  all(bytes: Buffer) {
    for (const byte of bytes) this.#bytes.push(byte);
  }
  get bytes() {
    return Buffer.from(this.#bytes);
  }
}

/** How each of the three hoops of a shape is rolled, as `hoopRolls` of the package has it, which it keeps to itself. */
const rolls = (seed: number) =>
  [0, 1, 2].map((hoop) => 0.157 + (hoop * Math.PI) / 3 + (noise(seed, 450 + hoop) - 0.5) * 0.24);

interface Slice {
  axis: "z" | "x";
  at: number;
  inset: number;
  d: string;
  evenOdd: boolean;
}

function bake(): Buffer {
  // First how long each shape is, so that the client reads only the ones that somebody looks at.
  const file = new Writer();
  const bodies: Buffer[] = [];
  file.byte(agentShapes.length);
  for (const shape of agentShapes) {
    const out = new Writer();
    const { def, vol } = preparedVolume(shapeDefinition(shape));
    const body = analyzeBody(def.body.path);
    const range = gazeRange(body.polys, { ...def.eyes, scale: vol.eyeScale });
    const seed = hashString(def.id);
    const rims = ribbonRims(body.polys, vol.bounds);
    const hoops = rolls(seed);
    const reach = Math.max(...hoops.map((roll) => rims.cage.at(roll)));
    out.whole(seed);
    const { minX, minY, maxX, maxY } = vol.bounds;
    for (const number of [
      minX,
      minY,
      maxX,
      maxY,
      vol.eyeScale,
      range.left,
      range.right,
      range.up,
      range.down,
      ...eyeCenters(def.eyes).flat(),
      ...vol.eyePlanes.flatMap((plane: Record<string, number>) => [plane.x, plane.y, plane.z, plane.dzdx, plane.dzdy]),
      rims.work.cx,
      rims.work.cy,
      rims.work.at(hoops[0]),
      reach,
    ])
      out.float(number);
    const parts: { zSlices: Slice[]; xSlices: Slice[] }[] = vol.parts;
    const slices = parts.flatMap((part) => [...part.zSlices, ...part.xSlices]);
    const outlines = new Map<string, boolean>(slices.map((slice) => [slice.d, slice.evenOdd]));
    const order = [...outlines.keys()];
    out.whole(order.length);
    for (const d of order) {
      const ops = read(d);
      out.byte(outlines.get(d) ? 1 : 0);
      // Of one kind there are many in a row.
      const runs: [kind: number, count: number][] = [];
      for (const [kind] of ops) {
        const run = runs.at(-1);
        if (run?.[0] === kind) run[1] += 1;
        else runs.push([kind, 1]);
      }
      out.whole(runs.length);
      for (const [kind, count] of runs) {
        out.byte(kind);
        out.whole(count);
      }
      // Hundredths, each from the point before it: what the package rounds to, in one or two bytes.
      const last = [0, 0];
      for (const [, ...points] of ops)
        points.forEach((point, index) => {
          const hundredths = Math.round(point * 100);
          out.signed(hundredths - last[index % 2]);
          last[index % 2] = hundredths;
        });
    }
    out.byte(parts.length);
    for (const part of parts)
      for (const stack of [part.zSlices, part.xSlices]) {
        out.byte(stack.length);
        for (const slice of stack) {
          out.float(slice.at);
          out.float(slice.inset);
          out.whole(order.indexOf(slice.d));
        }
      }
    file.text(shape);
    file.whole(out.bytes.length);
    bodies.push(out.bytes);
  }
  for (const body of bodies) file.all(body);
  return file.bytes;
}

const short = (number: number) => +number.toFixed(3);

interface Turn {
  /** From which frame on. */
  from: number;
  state: string;
  mood?: string;
  /** Where the pointer is, as the look toward it. */
  look?: [number, number];
}
interface Film {
  shape: (typeof agentShapes)[number];
  color: string;
  size: number;
  /** Milliseconds from one frame to the next. */
  step: number;
  frames: number;
  still?: boolean;
  turns: Turn[];
}

/** Every shape in each state, every change of a state while the one before it is under way, and every kind of color. */
const films: Film[] = [
  ...agentShapes.map((shape, index): Film => {
    const states = ["idle", "working", "done", "waiting", "thinking", "blocked"];
    const state = states[index % states.length];
    const look: [number, number] = [0.8, -0.4];
    return {
      shape,
      color: "#1f7cf2",
      size: [20, 32, 96][index % 3],
      step: 570,
      frames: 6,
      turns: [
        { from: 0, state },
        { from: 4, state: "idle", look },
      ],
    };
  }),
  ...["#ff6a1a", "#ffffff", "#000000", "#f8a01c", "#808080"].map((color, index): Film => {
    const shape = agentShapes[(index * 7) % agentShapes.length];
    return {
      shape,
      color,
      size: 32,
      step: 900,
      frames: 3,
      turns: [
        { from: 0, state: "idle" },
        { from: 1, state: "done" },
      ],
    };
  }),
  {
    shape: "mug",
    color: "#1f7cf2",
    size: 48,
    step: 90,
    frames: 60,
    turns: [
      { from: 0, state: "idle" },
      { from: 3, state: "thinking" },
      { from: 9, state: "working" },
      { from: 11, state: "waiting" },
      { from: 14, state: "blocked" },
      { from: 17, state: "done" },
      { from: 38, state: "idle", mood: "happy" },
      { from: 45, state: "waiting", mood: "happy" },
      { from: 50, state: "idle", look: [-1, 0.6] },
      { from: 55, state: "idle" },
    ],
  },
  {
    shape: "cat",
    color: "#8b5cf6",
    size: 112,
    step: 240,
    frames: 14,
    turns: [
      { from: 0, state: "working", look: [0.2, 0.9] },
      { from: 9, state: "working", mood: "happy" },
    ],
  },
  ...["idle", "thinking", "working", "waiting", "blocked", "done"].map((state): Film => ({
    shape: "rocket",
    color: "#ec4899",
    size: 40,
    step: 200,
    frames: 2,
    still: true,
    turns: [{ from: 0, state }],
  })),
];

/** What a film shows, small enough to keep: the eyes and the ribbons whole, and of the many cross sections their sums. */
function shoot(film: Film) {
  const definition = shapeDefinition(film.shape);
  const animator = createAnimator();
  const shown = [];
  for (let frame = 0; frame < film.frames; frame++) {
    const turn = film.turns.findLast((one) => one.from <= frame) as Turn;
    const now = frame * film.step;
    const [state, mood] = [turn.state, turn.mood ?? "neutral"];
    const target = turn.look ? { x: turn.look[0], y: turn.look[1] } : null;
    const reducedMotion = Boolean(film.still);
    const step = animator.step({ now, state, mood, target, reducedMotion });
    const { gaze, stateAge, motionBlend } = step;
    const time = 40 + now / 1000;
    const drawn = liveFrame(definition, {
      state,
      mood,
      size: film.size,
      time,
      gaze,
      stateAge,
      motionBlend,
      color: film.color,
      reducedMotion,
    });
    const { matrices } = framePlacement(drawn);
    const sums = [0, 0, 0, 0, 0, 0];
    let slices = 0;
    const others: unknown[] = [];
    drawn.shapes.forEach((shape: any, index: number) => {
      const matrix: number[] = matrices[index];
      if (shape.kind === "slice" && !shape.key.startsWith("mark-")) {
        slices += 1;
        matrix.forEach((value, part) => (sums[part] += value * (slices % 7)));
      } else if (shape.kind === "slice") {
        const { box } = drawn.paths.find((path: { id: string }) => path.id === shape.path);
        others.push(["mark", ...[box.w, box.h].map(short), ...matrix.map(short)]);
      } else if (shape.kind === "eye") {
        const { mark } = shape;
        const form =
          mark.shape === "pill"
            ? [mark.x, mark.y, mark.width, mark.height, mark.radius]
            : mark.d.match(/-?[\d.]+/g).map(Number);
        const kept = mark.shape === "path" ? form.slice(0, 12) : form;
        others.push([
          "eye",
          mark.shape,
          slices,
          ...(mark.shape === "arc" ? [short(mark.strokeWidth)] : []),
          ...kept.map(short),
          ...matrix.map(short),
        ]);
      } else {
        const points: number[] = shape.d.match(/-?[\d.]+/g).map(Number);
        const { x1, y1, x2, y2, stops } = shape.gradient;
        others.push([
          "ribbon",
          slices,
          points.length / 2,
          ...points.slice(0, 2),
          ...points.slice(-2),
          ...[x1, y1, x2, y2].map(short),
          ...stops,
        ]);
      }
    });
    shown.push([slices, ...sums.map(short), ...others]);
  }
  return { ...film, shown };
}

const wanted: [string, Buffer][] = [
  ["apps/desktop/ui/src/face/faces.bin", bake()],
  ["apps/desktop/ui/src/face/films.json", Buffer.from(`${JSON.stringify(films.map(shoot))}\n`)],
];
const checks = process.argv.includes("--check");
for (const [path, content] of wanted) {
  if (!checks) {
    writeFileSync(at(path), content);
    console.log(`${path}: ${(content.length / 1024).toFixed(0)} KB`);
  } else if (!readFileSync(at(path)).equals(content)) {
    console.error(`${path} is not what the page's faces are made of. Run \`node scripts/desktop-faces.ts\`.`);
    process.exitCode = 1;
  }
}

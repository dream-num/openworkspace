import type { TrackSource } from "@open-workspace/core/call";
import type { RecordingQuality } from "@open-workspace/core/call-artifacts";

type Tile = { left: number; top: number; width: number; height: number };
type Source = { trackId: string; source?: TrackSource; aspect?: number; startMs: number; endMs: number };
type Placement = Tile & { input: number; startMs: number; endMs: number };

// Chroma samples in the exported 4:2:0 picture cover 2 × 2 pixels.
const even = (n: number) => Math.floor(n / 2) * 2;

function grid(area: Tile, count: number, columns: number, gap: number) {
  const rows = Math.ceil(count / columns);
  const width = even((area.width - (columns - 1) * gap) / columns);
  const available = area.height - (rows - 1) * gap;
  const step = (row: number) => even((available * row) / rows) + gap * row;
  return Array.from({ length: count }, (_, i) => {
    const row = Math.floor(i / columns);
    const length = Math.min(columns, count - row * columns);
    const inset = even((area.width - length * width - (length - 1) * gap) / 2);
    return {
      left: area.left + inset + (i % columns) * (width + gap),
      top: area.top + step(row),
      width,
      height: step(row + 1) - step(row) - gap,
    };
  });
}

// Match the desktop stage (apps/desktop/apps/meet/src/call/{tiles,stage}.rs)
// in logical 1280 × 720 units. Higher resolutions scale the same composition.
function gallery(frame: Tile, count: number, gap: number) {
  let largest = 0;
  let columns = 1;
  for (let n = 1; n <= count; n++) {
    const rows = Math.ceil(count / n);
    const width = (frame.width - gap * (n - 1)) / n;
    const height = (frame.height - gap * (rows - 1)) / rows;
    const visible = Math.min(width, (height * 16) / 9);
    if (visible > largest) {
      largest = visible;
      columns = n;
    }
  }
  const rows = Math.ceil(count / columns);
  const w = even(largest);
  const h = even(Math.min(w, (frame.height - gap * (rows - 1)) / rows));
  const width = columns * w + (columns - 1) * gap;
  const height = rows * h + (rows - 1) * gap;
  return grid(
    { left: even((frame.width - width) / 2), top: even((frame.height - height) / 2), width, height },
    count,
    columns,
    gap,
  );
}

function tiles(frame: Tile, screens: number, cameras: number, aspect = 16 / 9) {
  const { width, height } = frame;
  const scale = width / 1280;
  const gap = 8 * scale;
  const count = screens + cameras;
  if (count === 1) return [frame];
  if (!screens && cameras === 2) {
    // A shared replay has no local self-view. Give the first published camera the stage.
    const w = even(234 * scale),
      h = even(132 * scale);
    return [frame, { left: width - w - 12 * scale, top: height - h - 12 * scale, width: w, height: h }];
  }
  if (!screens || !cameras) return gallery(frame, count, gap);

  // The desktop filmstrip fits below an ultrawide presentation without shrinking it.
  if (screens === 1 && aspect >= 2.1 && cameras <= 6) {
    const h = Math.max(2, even(width / aspect));
    const side = even(Math.min(height - gap - h, 120 * scale));
    const span = even((side * 4) / 3) * cameras + (cameras - 1) * gap;
    const top = even((height - h - gap - side) / 2);
    return [
      { left: 0, top, width, height: h },
      ...grid({ left: even((width - span) / 2), top: top + h + gap, width: span, height: side }, cameras, cameras, gap),
    ];
  }

  // Centre the pair when sharing a portrait window. Keep the camera column
  // at a quarter of the canvas even when the presentation is narrower.
  const strip = width / 4;
  const ratio = screens === 1 ? aspect : 16 / 9;
  const main = Math.max(2, Math.min(width - strip - gap, even(height * ratio)));
  const left = even((width - strip - gap - main) / 2);
  const h = Math.max(2, even(Math.min(height, main / ratio)));
  const columns = Math.ceil(Math.sqrt(cameras / 4));
  const side = cameras < 3 ? Math.min(h, even((strip * 9) / 16) * cameras + gap * (cameras - 1)) : h;
  return [
    ...grid({ left, top: even((height - h) / 2), width: main, height: h }, screens, Math.ceil(Math.sqrt(screens)), gap),
    ...grid(
      { left: left + main + gap, top: even((height - side) / 2), width: strip, height: side },
      cameras,
      columns,
      gap,
    ),
  ];
}

/** Sources are ordered presentations first. A placement only owns its pixels while its file is on the clock. */
export function meetingLayout(video: Source[], quality: RecordingQuality) {
  const canvasWidth = quality === "standard" ? 1280 : 1920;
  const frame = { left: 0, top: 0, width: canvasWidth, height: (canvasWidth * 9) / 16 };
  const placements: Placement[] = [];
  const last = new Map<number, Placement>();
  const cuts = [...new Set(video.flatMap((item) => [item.startMs, item.endMs]))].toSorted((a, b) => a - b);
  // Cameras negotiated together can start a few hundred milliseconds apart. Reserve their
  // places together, but never show a frame outside the original interval.
  const starts = new Map<number, number>();
  const ends = new Map<number, number>();
  for (let i = 0; i < cuts.length;) {
    let j = i;
    while (j + 1 < cuts.length && cuts[j + 1] - cuts[i] <= 400) j++;
    for (let k = i; k <= j; k++) {
      starts.set(cuts[k], cuts[i]);
      ends.set(cuts[k], cuts[j]);
    }
    i = j + 1;
  }
  const sources = video.map((item, input) => ({ ...item, input }));
  const boundaries = [...new Set([...starts.values(), ...ends.values()])].toSorted((a, b) => a - b);
  for (let i = 1; i < boundaries.length; i++) {
    const from = boundaries[i - 1],
      to = boundaries[i];
    const active = sources.filter((v) => starts.get(v.startMs)! < to && ends.get(v.endMs)! > from);
    if (!active.length) continue;
    const screens = active.filter((v) => v.source === "screen").length;
    const positions = tiles(frame, screens, active.length - screens, active[0].aspect);
    for (const [index, v] of active.entries()) {
      const startMs = Math.max(from, v.startMs),
        endMs = Math.min(to, v.endMs);
      if (endMs <= startMs) continue;
      const tile = positions[index],
        previous = last.get(v.input);
      if (
        previous &&
        previous.endMs === startMs &&
        previous.left === tile.left &&
        previous.top === tile.top &&
        previous.width === tile.width &&
        previous.height === tile.height
      ) {
        previous.endMs = endMs;
        continue;
      }
      const placement = { ...tile, input: v.input, startMs, endMs };
      placements.push(placement);
      last.set(v.input, placement);
    }
    // Bound the filter graph when many devices churn. Keep one stable slot per
    // publisher in this case, still respecting the exact timing of each part.
    if (placements.length > 64) {
      const ids = [...new Set(video.map((v) => v.trackId))];
      const count = new Set(video.filter((v) => v.source === "screen").map((v) => v.trackId)).size;
      const fixed = tiles(frame, count, ids.length - count, video[0].aspect);
      const slots = new Map(ids.map((id, index) => [id, fixed[index]]));
      const fallback = sources.map(({ trackId, input, startMs, endMs }) => {
        const { left, top, width, height } = slots.get(trackId)!;
        return { left, top, width, height, input, startMs, endMs };
      });
      return { frame, placements: fallback };
    }
  }
  return { frame, placements };
}

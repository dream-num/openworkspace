import type { ReactNode } from "react";

/**
 * Univer Pro's default chart theme palette (`@univerjs-pro/engine-chart` default theme).
 * Used as a fallback when `ChartThemeService` is unavailable; at runtime `SheetChartDialog`
 * passes `ChartThemeService.getColors()` so thumbnails follow the active Univer theme and dark mode.
 */
export const UNIVER_DEFAULT_CHART_COLORS: readonly string[] = [
  "#2c53f1",
  "#16bdca",
  "#e74694",
  "#fdba8c",
  "#ac94fa",
  "#76a9fa",
  "#31c48d",
  "#d99531",
];

const GRID = "var(--ow-color-outline-variant)";
const AXIS = "var(--ow-color-outline)";
const SURFACE = "var(--ow-color-surface)";
const INK = "var(--ow-color-on-surface)";

function colorAt(colors: readonly string[], index: number): string {
  const list = colors.length ? colors : UNIVER_DEFAULT_CHART_COLORS;
  return list[index % list.length];
}

function Grid2D({ vertical = false }: { vertical?: boolean }) {
  return (
    <g stroke={GRID} strokeWidth={0.75} opacity={0.75}>
      {vertical ? (
        <>
          <line x1={26} y1={8} x2={26} y2={46} />
          <line x1={42} y1={8} x2={42} y2={46} />
          <line x1={58} y1={8} x2={58} y2={46} />
          <line x1={72} y1={8} x2={72} y2={46} />
          <line x1={10} y1={8} x2={10} y2={46} stroke={AXIS} strokeWidth={1} opacity={0.85} />
        </>
      ) : (
        <>
          <line x1={10} y1={12} x2={72} y2={12} />
          <line x1={10} y1={23} x2={72} y2={23} />
          <line x1={10} y1={34} x2={72} y2={34} />
          <line x1={10} y1={45} x2={72} y2={45} stroke={AXIS} strokeWidth={1} opacity={0.85} />
        </>
      )}
    </g>
  );
}

function Grid3D({ vertical = false }: { vertical?: boolean }) {
  return (
    <g>
      <polygon
        points="14,8 73,8 73,41 14,41"
        fill={GRID}
        fillOpacity={0.14}
        stroke={GRID}
        strokeWidth={0.65}
        strokeOpacity={0.55}
      />
      <polygon
        points="14,41 73,41 68,46 9,46"
        fill={GRID}
        fillOpacity={0.28}
        stroke={AXIS}
        strokeWidth={0.65}
        strokeOpacity={0.55}
      />
      <polygon
        points="9,13 14,8 14,41 9,46"
        fill={GRID}
        fillOpacity={0.22}
        stroke={AXIS}
        strokeWidth={0.65}
        strokeOpacity={0.5}
      />
      {vertical ? (
        <g stroke={GRID} strokeWidth={0.65} strokeOpacity={0.6}>
          <line x1={32} y1={8} x2={32} y2={41} />
          <line x1={52} y1={8} x2={52} y2={41} />
        </g>
      ) : (
        <g stroke={GRID} strokeWidth={0.65} strokeOpacity={0.6}>
          <line x1={14} y1={19} x2={73} y2={19} />
          <line x1={14} y1={30} x2={73} y2={30} />
        </g>
      )}
    </g>
  );
}

/** Isometric 3D prism with lit top face and shaded right side face. */
function Prism3D({
  x,
  y,
  w,
  h,
  color,
  dx = 3.5,
  dy = 2.6,
  top = true,
}: {
  x: number;
  y: number;
  w: number;
  h: number;
  color: string;
  dx?: number;
  dy?: number;
  top?: boolean;
}) {
  return (
    <g>
      <rect x={x} y={y} width={w} height={h} fill={color} />
      {top && (
        <>
          <polygon points={`${x},${y} ${x + dx},${y - dy} ${x + w + dx},${y - dy} ${x + w},${y}`} fill={color} />
          <polygon
            points={`${x},${y} ${x + dx},${y - dy} ${x + w + dx},${y - dy} ${x + w},${y}`}
            fill="white"
            fillOpacity={0.3}
          />
        </>
      )}
      <polygon
        points={`${x + w},${y} ${x + w + dx},${y - dy} ${x + w + dx},${y + h - dy} ${x + w},${y + h}`}
        fill={color}
      />
      <polygon
        points={`${x + w},${y} ${x + w + dx},${y - dy} ${x + w + dx},${y + h - dy} ${x + w},${y + h}`}
        fill="black"
        fillOpacity={0.22}
      />
    </g>
  );
}

/** Stacked isometric 3D vertical column. */
function StackedPrismColumn({
  x,
  w,
  bottomY,
  segments,
  dx = 3.5,
  dy = 2.6,
}: {
  x: number;
  w: number;
  bottomY: number;
  segments: readonly { h: number; color: string }[];
  dx?: number;
  dy?: number;
}) {
  const offsets: number[] = [];
  let cursor = bottomY;
  for (const seg of segments) {
    cursor -= seg.h;
    offsets.push(cursor);
  }
  return (
    <g>
      {segments.map((seg, i) => {
        const y = offsets[i];
        return (
          <Prism3D
            key={i}
            x={x}
            y={y}
            w={w}
            h={seg.h}
            color={seg.color}
            dx={dx}
            dy={dy}
            top={i === segments.length - 1}
          />
        );
      })}
    </g>
  );
}

/** Stacked isometric 3D horizontal bar. */
function StackedPrismBar({
  startX,
  y,
  h,
  segments,
  dx = 3,
  dy = 2.2,
}: {
  startX: number;
  y: number;
  h: number;
  segments: readonly { w: number; color: string }[];
  dx?: number;
  dy?: number;
}) {
  const offsets: number[] = [];
  let cursor = startX;
  for (const seg of segments) {
    offsets.push(cursor);
    cursor += seg.w;
  }
  return (
    <g>
      {segments.map((seg, i) => {
        const x = offsets[i];
        const isLast = i === segments.length - 1;
        return (
          <g key={i}>
            <rect x={x} y={y} width={seg.w} height={h} fill={seg.color} />
            <polygon
              points={`${x},${y} ${x + dx},${y - dy} ${x + seg.w + dx},${y - dy} ${x + seg.w},${y}`}
              fill={seg.color}
            />
            <polygon
              points={`${x},${y} ${x + dx},${y - dy} ${x + seg.w + dx},${y - dy} ${x + seg.w},${y}`}
              fill="white"
              fillOpacity={0.28}
            />
            {isLast && (
              <>
                <polygon
                  points={`${x + seg.w},${y} ${x + seg.w + dx},${y - dy} ${x + seg.w + dx},${y + h - dy} ${x + seg.w},${y + h}`}
                  fill={seg.color}
                />
                <polygon
                  points={`${x + seg.w},${y} ${x + seg.w + dx},${y - dy} ${x + seg.w + dx},${y + h - dy} ${x + seg.w},${y + h}`}
                  fill="black"
                  fillOpacity={0.22}
                />
              </>
            )}
          </g>
        );
      })}
    </g>
  );
}

function polar(cx: number, cy: number, r: number, deg: number): [number, number] {
  const rad = ((deg - 90) * Math.PI) / 180;
  return [cx + r * Math.cos(rad), cy + r * Math.sin(rad)];
}

function pieSlice(cx: number, cy: number, r: number, startDeg: number, endDeg: number): string {
  const [x1, y1] = polar(cx, cy, r, startDeg);
  const [x2, y2] = polar(cx, cy, r, endDeg);
  const large = endDeg - startDeg > 180 ? 1 : 0;
  return `M ${cx} ${cy} L ${x1.toFixed(2)} ${y1.toFixed(2)} A ${r} ${r} 0 ${large} 1 ${x2.toFixed(2)} ${y2.toFixed(2)} Z`;
}

function ringArc(cx: number, cy: number, rOuter: number, rInner: number, startDeg: number, endDeg: number): string {
  const [ox1, oy1] = polar(cx, cy, rOuter, startDeg);
  const [ox2, oy2] = polar(cx, cy, rOuter, endDeg);
  const [ix1, iy1] = polar(cx, cy, rInner, endDeg);
  const [ix2, iy2] = polar(cx, cy, rInner, startDeg);
  const large = endDeg - startDeg > 180 ? 1 : 0;
  return [
    `M ${ox1.toFixed(2)} ${oy1.toFixed(2)}`,
    `A ${rOuter} ${rOuter} 0 ${large} 1 ${ox2.toFixed(2)} ${oy2.toFixed(2)}`,
    `L ${ix1.toFixed(2)} ${iy1.toFixed(2)}`,
    `A ${rInner} ${rInner} 0 ${large} 0 ${ix2.toFixed(2)} ${iy2.toFixed(2)}`,
    "Z",
  ].join(" ");
}

function ellipsePoint(cx: number, cy: number, rx: number, ry: number, deg: number): [number, number] {
  const rad = ((deg - 90) * Math.PI) / 180;
  return [cx + rx * Math.cos(rad), cy + ry * Math.sin(rad)];
}

function ellipseSlice(cx: number, cy: number, rx: number, ry: number, startDeg: number, endDeg: number): string {
  const [x1, y1] = ellipsePoint(cx, cy, rx, ry, startDeg);
  const [x2, y2] = ellipsePoint(cx, cy, rx, ry, endDeg);
  const large = endDeg - startDeg > 180 ? 1 : 0;
  return `M ${cx} ${cy} L ${x1.toFixed(2)} ${y1.toFixed(2)} A ${rx} ${ry} 0 ${large} 1 ${x2.toFixed(2)} ${y2.toFixed(2)} Z`;
}

function ellipseWall(
  cx: number,
  cy: number,
  rx: number,
  ry: number,
  depth: number,
  startDeg: number,
  endDeg: number,
): string {
  const [x1, y1] = ellipsePoint(cx, cy, rx, ry, startDeg);
  const [x2, y2] = ellipsePoint(cx, cy, rx, ry, endDeg);
  const large = endDeg - startDeg > 180 ? 1 : 0;
  return [
    `M ${x1.toFixed(2)} ${y1.toFixed(2)}`,
    `A ${rx} ${ry} 0 ${large} 1 ${x2.toFixed(2)} ${y2.toFixed(2)}`,
    `L ${x2.toFixed(2)} ${(y2 + depth).toFixed(2)}`,
    `A ${rx} ${ry} 0 ${large} 0 ${x1.toFixed(2)} ${(y1 + depth).toFixed(2)}`,
    "Z",
  ].join(" ");
}

function renderArtwork(labelId: string, colors: readonly string[]): ReactNode {
  const c0 = colorAt(colors, 0);
  const c1 = colorAt(colors, 1);
  const c2 = colorAt(colors, 2);
  const c3 = colorAt(colors, 3);
  const c4 = colorAt(colors, 4);
  const c5 = colorAt(colors, 5);
  const c6 = colorAt(colors, 6);
  const c7 = colorAt(colors, 7);

  switch (labelId) {
    // --- Column (6) ---
    case "column":
      return (
        <>
          <Grid2D />
          <g>
            <rect x={14} y={24} width={5} height={21} rx={1} fill={c0} />
            <rect x={20} y={17} width={5} height={28} rx={1} fill={c1} />
            <rect x={26} y={29} width={5} height={16} rx={1} fill={c2} />
            <rect x={36} y={13} width={5} height={32} rx={1} fill={c0} />
            <rect x={42} y={22} width={5} height={23} rx={1} fill={c1} />
            <rect x={48} y={18} width={5} height={27} rx={1} fill={c2} />
            <rect x={58} y={20} width={5} height={25} rx={1} fill={c0} />
            <rect x={64} y={11} width={5} height={34} rx={1} fill={c1} />
          </g>
        </>
      );

    case "columnStacked":
      return (
        <>
          <Grid2D />
          {[
            { x: 15, segs: [10, 8, 6] },
            { x: 29, segs: [13, 11, 9] },
            { x: 43, segs: [8, 7, 5] },
            { x: 57, segs: [12, 9, 8] },
          ].map(({ x, segs }) => {
            const y0 = 45 - segs[0];
            const y1 = y0 - segs[1];
            const y2 = y1 - segs[2];
            return (
              <g key={x}>
                <rect x={x} y={y0} width={9.5} height={segs[0]} fill={c0} />
                <rect x={x} y={y1} width={9.5} height={segs[1]} fill={c1} />
                <rect x={x} y={y2} width={9.5} height={segs[2]} rx={1} fill={c2} />
              </g>
            );
          })}
        </>
      );

    case "columnPercentStacked":
      return (
        <>
          <Grid2D />
          <line x1={10} y1={11} x2={72} y2={11} stroke={AXIS} strokeWidth={0.85} strokeDasharray="2 2" opacity={0.7} />
          {[
            { x: 15, segs: [14, 11, 9] },
            { x: 29, segs: [9, 14, 11] },
            { x: 43, segs: [17, 9, 8] },
            { x: 57, segs: [11, 10, 13] },
          ].map(({ x, segs }) => {
            const y0 = 45 - segs[0];
            const y1 = y0 - segs[1];
            const y2 = y1 - segs[2];
            return (
              <g key={x}>
                <rect x={x} y={y0} width={9.5} height={segs[0]} fill={c0} />
                <rect x={x} y={y1} width={9.5} height={segs[1]} fill={c1} />
                <rect x={x} y={y2} width={9.5} height={segs[2]} fill={c2} />
              </g>
            );
          })}
        </>
      );

    case "column3D":
      return (
        <>
          <Grid3D />
          <Prism3D x={15} y={24} w={8.5} h={20} color={c0} />
          <Prism3D x={29} y={14} w={8.5} h={30} color={c1} />
          <Prism3D x={43} y={20} w={8.5} h={24} color={c2} />
          <Prism3D x={57} y={12} w={8.5} h={32} color={c5} />
        </>
      );

    case "columnStacked3D":
      return (
        <>
          <Grid3D />
          <StackedPrismColumn
            x={15}
            w={8.5}
            bottomY={44}
            segments={[
              { h: 9, color: c0 },
              { h: 7, color: c1 },
              { h: 6, color: c2 },
            ]}
          />
          <StackedPrismColumn
            x={29}
            w={8.5}
            bottomY={44}
            segments={[
              { h: 12, color: c0 },
              { h: 10, color: c1 },
              { h: 8, color: c2 },
            ]}
          />
          <StackedPrismColumn
            x={43}
            w={8.5}
            bottomY={44}
            segments={[
              { h: 7, color: c0 },
              { h: 6, color: c1 },
              { h: 5, color: c2 },
            ]}
          />
          <StackedPrismColumn
            x={57}
            w={8.5}
            bottomY={44}
            segments={[
              { h: 11, color: c0 },
              { h: 8, color: c1 },
              { h: 7, color: c2 },
            ]}
          />
        </>
      );

    case "columnPercentStacked3D":
      return (
        <>
          <Grid3D />
          <StackedPrismColumn
            x={15}
            w={8.5}
            bottomY={44}
            segments={[
              { h: 13, color: c0 },
              { h: 10, color: c1 },
              { h: 8, color: c2 },
            ]}
          />
          <StackedPrismColumn
            x={29}
            w={8.5}
            bottomY={44}
            segments={[
              { h: 8, color: c0 },
              { h: 13, color: c1 },
              { h: 10, color: c2 },
            ]}
          />
          <StackedPrismColumn
            x={43}
            w={8.5}
            bottomY={44}
            segments={[
              { h: 15, color: c0 },
              { h: 8, color: c1 },
              { h: 8, color: c2 },
            ]}
          />
          <StackedPrismColumn
            x={57}
            w={8.5}
            bottomY={44}
            segments={[
              { h: 10, color: c0 },
              { h: 9, color: c1 },
              { h: 12, color: c2 },
            ]}
          />
        </>
      );

    // --- Bar (6) ---
    case "bar":
      return (
        <>
          <Grid2D vertical />
          <g>
            <rect x={10} y={10} width={44} height={4.4} rx={1} fill={c0} />
            <rect x={10} y={15.2} width={56} height={4.4} rx={1} fill={c1} />
            <rect x={10} y={20.4} width={32} height={4.4} rx={1} fill={c2} />
            <rect x={10} y={29} width={52} height={4.4} rx={1} fill={c0} />
            <rect x={10} y={34.2} width={38} height={4.4} rx={1} fill={c1} />
            <rect x={10} y={39.4} width={46} height={4.4} rx={1} fill={c2} />
          </g>
        </>
      );

    case "barStacked":
      return (
        <>
          <Grid2D vertical />
          {[
            { y: 10, segs: [18, 14, 11] },
            { y: 19.5, segs: [24, 18, 14] },
            { y: 29, segs: [14, 12, 9] },
            { y: 38.5, segs: [20, 15, 13] },
          ].map(({ y, segs }) => (
            <g key={y}>
              <rect x={10} y={y} width={segs[0]} height={6.5} fill={c0} />
              <rect x={10 + segs[0]} y={y} width={segs[1]} height={6.5} fill={c1} />
              <rect x={10 + segs[0] + segs[1]} y={y} width={segs[2]} height={6.5} rx={1} fill={c2} />
            </g>
          ))}
        </>
      );

    case "barPercentStacked":
      return (
        <>
          <Grid2D vertical />
          <line x1={71} y1={8} x2={71} y2={46} stroke={AXIS} strokeWidth={0.85} strokeDasharray="2 2" opacity={0.7} />
          {[
            { y: 10, segs: [24, 20, 17] },
            { y: 19.5, segs: [16, 26, 19] },
            { y: 29, segs: [30, 16, 15] },
            { y: 38.5, segs: [20, 19, 22] },
          ].map(({ y, segs }) => (
            <g key={y}>
              <rect x={10} y={y} width={segs[0]} height={6.5} fill={c0} />
              <rect x={10 + segs[0]} y={y} width={segs[1]} height={6.5} fill={c1} />
              <rect x={10 + segs[0] + segs[1]} y={y} width={segs[2]} height={6.5} fill={c2} />
            </g>
          ))}
        </>
      );

    case "bar3D":
      return (
        <>
          <Grid3D vertical />
          <Prism3D x={12} y={12} w={36} h={5.5} color={c0} dx={3} dy={2.2} />
          <Prism3D x={12} y={20.5} w={50} h={5.5} color={c1} dx={3} dy={2.2} />
          <Prism3D x={12} y={29} w={28} h={5.5} color={c2} dx={3} dy={2.2} />
          <Prism3D x={12} y={37.5} w={44} h={5.5} color={c5} dx={3} dy={2.2} />
        </>
      );

    case "barStacked3D":
      return (
        <>
          <Grid3D vertical />
          <StackedPrismBar
            startX={12}
            y={12}
            h={5.5}
            segments={[
              { w: 16, color: c0 },
              { w: 12, color: c1 },
              { w: 10, color: c2 },
            ]}
          />
          <StackedPrismBar
            startX={12}
            y={20.5}
            h={5.5}
            segments={[
              { w: 22, color: c0 },
              { w: 16, color: c1 },
              { w: 13, color: c2 },
            ]}
          />
          <StackedPrismBar
            startX={12}
            y={29}
            h={5.5}
            segments={[
              { w: 12, color: c0 },
              { w: 11, color: c1 },
              { w: 8, color: c2 },
            ]}
          />
          <StackedPrismBar
            startX={12}
            y={37.5}
            h={5.5}
            segments={[
              { w: 18, color: c0 },
              { w: 14, color: c1 },
              { w: 11, color: c2 },
            ]}
          />
        </>
      );

    case "barPercentStacked3D":
      return (
        <>
          <Grid3D vertical />
          <StackedPrismBar
            startX={12}
            y={12}
            h={5.5}
            segments={[
              { w: 22, color: c0 },
              { w: 18, color: c1 },
              { w: 15, color: c2 },
            ]}
          />
          <StackedPrismBar
            startX={12}
            y={20.5}
            h={5.5}
            segments={[
              { w: 15, color: c0 },
              { w: 23, color: c1 },
              { w: 17, color: c2 },
            ]}
          />
          <StackedPrismBar
            startX={12}
            y={29}
            h={5.5}
            segments={[
              { w: 27, color: c0 },
              { w: 14, color: c1 },
              { w: 14, color: c2 },
            ]}
          />
          <StackedPrismBar
            startX={12}
            y={37.5}
            h={5.5}
            segments={[
              { w: 18, color: c0 },
              { w: 17, color: c1 },
              { w: 20, color: c2 },
            ]}
          />
        </>
      );

    // --- Line (4) ---
    case "line": {
      const s0: [number, number][] = [
        [13, 36],
        [27, 22],
        [41, 28],
        [55, 14],
        [69, 19],
      ];
      const s1: [number, number][] = [
        [13, 25],
        [27, 33],
        [41, 18],
        [55, 26],
        [69, 12],
      ];
      const s2: [number, number][] = [
        [13, 40],
        [27, 37],
        [41, 32],
        [55, 35],
        [69, 28],
      ];
      return (
        <>
          <Grid2D />
          {[
            { pts: s2, color: c2 },
            { pts: s1, color: c1 },
            { pts: s0, color: c0 },
          ].map(({ pts, color }, idx) => (
            <g key={idx}>
              <polyline
                fill="none"
                stroke={color}
                strokeWidth={2}
                strokeLinecap="round"
                strokeLinejoin="round"
                points={pts.map((p) => p.join(",")).join(" ")}
              />
              {pts.map(([x, y], j) => (
                <circle key={j} cx={x} cy={y} r={2} fill={SURFACE} stroke={color} strokeWidth={1.5} />
              ))}
            </g>
          ))}
        </>
      );
    }

    case "lineStacked": {
      const s0: [number, number][] = [
        [13, 40],
        [27, 36],
        [41, 38],
        [55, 34],
        [69, 36],
      ];
      const s1: [number, number][] = [
        [13, 31],
        [27, 25],
        [41, 28],
        [55, 23],
        [69, 25],
      ];
      const s2: [number, number][] = [
        [13, 21],
        [27, 13],
        [41, 17],
        [55, 11],
        [69, 14],
      ];
      return (
        <>
          <Grid2D />
          {[
            { pts: s0, color: c0 },
            { pts: s1, color: c1 },
            { pts: s2, color: c2 },
          ].map(({ pts, color }, idx) => (
            <g key={idx}>
              <polyline
                fill="none"
                stroke={color}
                strokeWidth={2}
                strokeLinecap="round"
                strokeLinejoin="round"
                points={pts.map((p) => p.join(",")).join(" ")}
              />
              {pts.map(([x, y], j) => (
                <circle key={j} cx={x} cy={y} r={1.8} fill={color} />
              ))}
            </g>
          ))}
        </>
      );
    }

    case "linePercentStacked": {
      const s0: [number, number][] = [
        [13, 34],
        [27, 30],
        [41, 35],
        [55, 29],
        [69, 32],
      ];
      const s1: [number, number][] = [
        [13, 22],
        [27, 18],
        [41, 24],
        [55, 19],
        [69, 21],
      ];
      const s2: [number, number][] = [
        [13, 11],
        [27, 11],
        [41, 11],
        [55, 11],
        [69, 11],
      ];
      return (
        <>
          <Grid2D />
          {[
            { pts: s0, color: c0 },
            { pts: s1, color: c1 },
            { pts: s2, color: c2 },
          ].map(({ pts, color }, idx) => (
            <g key={idx}>
              <polyline
                fill="none"
                stroke={color}
                strokeWidth={2}
                strokeLinecap="round"
                strokeLinejoin="round"
                points={pts.map((p) => p.join(",")).join(" ")}
              />
              {pts.map(([x, y], j) => (
                <circle key={j} cx={x} cy={y} r={1.8} fill={SURFACE} stroke={color} strokeWidth={1.4} />
              ))}
            </g>
          ))}
        </>
      );
    }

    case "line3D": {
      const ribbon = (pts: [number, number][], color: string) => {
        const dx = 4.5;
        const dy = -3.2;
        const upper = pts.map(([x, y]) => `${x + dx},${y + dy}`).join(" ");
        const lower = [...pts]
          .reverse()
          .map(([x, y]) => `${x},${y}`)
          .join(" ");
        return (
          <g>
            <polygon points={`${upper} ${lower}`} fill={color} fillOpacity={0.88} />
            <polyline
              fill="none"
              stroke="white"
              strokeOpacity={0.45}
              strokeWidth={1}
              points={pts.map(([x, y]) => `${x + dx},${y + dy}`).join(" ")}
            />
            <polyline fill="none" stroke={color} strokeWidth={1.4} points={pts.map((p) => p.join(",")).join(" ")} />
          </g>
        );
      };
      return (
        <>
          <Grid3D />
          {ribbon(
            [
              [16, 22],
              [32, 15],
              [48, 19],
              [64, 12],
            ],
            c2,
          )}
          {ribbon(
            [
              [14, 31],
              [30, 24],
              [46, 28],
              [62, 20],
            ],
            c1,
          )}
          {ribbon(
            [
              [12, 40],
              [28, 33],
              [44, 37],
              [60, 29],
            ],
            c0,
          )}
        </>
      );
    }

    // --- Area (6) ---
    case "area":
      return (
        <>
          <Grid2D />
          <path d="M12,45 L12,30 L27,18 L42,24 L57,13 L70,19 L70,45 Z" fill={c0} fillOpacity={0.28} />
          <path d="M12,45 L12,36 L27,28 L42,16 L57,25 L70,16 L70,45 Z" fill={c1} fillOpacity={0.32} />
          <polyline fill="none" stroke={c0} strokeWidth={1.8} points="12,30 27,18 42,24 57,13 70,19" />
          <polyline fill="none" stroke={c1} strokeWidth={1.8} points="12,36 27,28 42,16 57,25 70,16" />
        </>
      );

    case "areaStacked":
      return (
        <>
          <Grid2D />
          <path d="M12,45 L12,36 L27,33 L42,35 L57,31 L70,34 L70,45 Z" fill={c0} fillOpacity={0.85} />
          <path
            d="M12,36 L27,33 L42,35 L57,31 L70,34 L70,24 L57,20 L42,25 L27,21 L12,26 Z"
            fill={c1}
            fillOpacity={0.85}
          />
          <path
            d="M12,26 L27,21 L42,25 L57,20 L70,24 L70,14 L57,11 L42,16 L27,12 L12,18 Z"
            fill={c2}
            fillOpacity={0.85}
          />
        </>
      );

    case "areaPercentStacked":
      return (
        <>
          <Grid2D />
          <path d="M12,45 L12,33 L27,30 L42,35 L57,28 L70,31 L70,45 Z" fill={c0} fillOpacity={0.88} />
          <path
            d="M12,33 L27,30 L42,35 L57,28 L70,31 L70,19 L57,17 L42,22 L27,18 L12,21 Z"
            fill={c1}
            fillOpacity={0.88}
          />
          <path d="M12,21 L27,18 L42,22 L57,17 L70,19 L70,10 L12,10 Z" fill={c2} fillOpacity={0.88} />
        </>
      );

    case "area3D":
      return (
        <>
          <Grid3D />
          <path
            d="M17,41 L17,22 L33,14 L49,20 L67,12 L67,41 Z"
            fill={c2}
            fillOpacity={0.55}
            stroke={c2}
            strokeWidth={1.2}
          />
          <path
            d="M14,43 L14,28 L30,22 L46,16 L64,22 L64,43 Z"
            fill={c1}
            fillOpacity={0.68}
            stroke={c1}
            strokeWidth={1.2}
          />
          <path
            d="M11,45 L11,35 L27,27 L43,31 L61,23 L61,45 Z"
            fill={c0}
            fillOpacity={0.82}
            stroke={c0}
            strokeWidth={1.2}
          />
        </>
      );

    case "areaStacked3D":
      return (
        <>
          <Grid3D />
          {/* 3D top & right faces of stacked mountain */}
          <polygon points="12,22 16,19 31,13 46,17 65,11 61,14 42,20 27,16" fill={c2} />
          <polygon points="12,22 16,19 31,13 46,17 65,11 61,14 42,20 27,16" fill="white" fillOpacity={0.3} />
          <polygon points="61,14 65,11 65,22 61,25" fill={c2} />
          <polygon points="61,14 65,11 65,22 61,25" fill="black" fillOpacity={0.22} />
          <polygon points="61,25 65,22 65,32 61,35" fill={c1} />
          <polygon points="61,25 65,22 65,32 61,35" fill="black" fillOpacity={0.22} />
          <polygon points="61,35 65,32 65,42 61,45" fill={c0} />
          <polygon points="61,35 65,32 65,42 61,45" fill="black" fillOpacity={0.22} />
          {/* Front stacked layers */}
          <path d="M12,45 L12,37 L27,34 L42,36 L61,35 L61,45 Z" fill={c0} />
          <path d="M12,37 L27,34 L42,36 L61,35 L61,25 L42,28 L27,25 L12,29 Z" fill={c1} />
          <path d="M12,29 L27,25 L42,28 L61,25 L61,14 L42,20 L27,16 L12,22 Z" fill={c2} />
        </>
      );

    case "areaPercentStacked3D":
      return (
        <>
          <Grid3D />
          {/* Top 100% 3D cap */}
          <polygon points="12,13 16,10 66,10 62,13" fill={c2} />
          <polygon points="12,13 16,10 66,10 62,13" fill="white" fillOpacity={0.3} />
          {/* Shaded right depth wall */}
          <polygon points="62,13 66,10 66,21 62,24" fill={c2} />
          <polygon points="62,13 66,10 66,21 62,24" fill="black" fillOpacity={0.22} />
          <polygon points="62,24 66,21 66,31 62,34" fill={c1} />
          <polygon points="62,24 66,21 66,31 62,34" fill="black" fillOpacity={0.22} />
          <polygon points="62,34 66,31 66,42 62,45" fill={c0} />
          <polygon points="62,34 66,31 66,42 62,45" fill="black" fillOpacity={0.22} />
          {/* Front 100% strata */}
          <path d="M12,45 L12,34 L28,31 L45,36 L62,34 L62,45 Z" fill={c0} />
          <path d="M12,34 L28,31 L45,36 L62,34 L62,24 L45,25 L28,21 L12,23 Z" fill={c1} />
          <path d="M12,23 L28,21 L45,25 L62,24 L62,13 L12,13 Z" fill={c2} />
        </>
      );

    // --- Pie (5) ---
    case "pie":
      return (
        <g stroke={SURFACE} strokeWidth={1.2}>
          <path d={pieSlice(40, 27, 19, 0, 145)} fill={c0} />
          <path d={pieSlice(40, 27, 19, 145, 240)} fill={c1} />
          <path d={pieSlice(40, 27, 19, 240, 310)} fill={c2} />
          <path d={pieSlice(40, 27, 19, 310, 360)} fill={c3} />
        </g>
      );

    case "donut":
      return (
        <g stroke={SURFACE} strokeWidth={1.2}>
          <path d={ringArc(40, 27, 19, 10, 0, 145)} fill={c0} />
          <path d={ringArc(40, 27, 19, 10, 145, 240)} fill={c1} />
          <path d={ringArc(40, 27, 19, 10, 240, 310)} fill={c2} />
          <path d={ringArc(40, 27, 19, 10, 310, 360)} fill={c3} />
        </g>
      );

    case "pieOfPie":
      return (
        <g>
          <g stroke={AXIS} strokeWidth={0.85} opacity={0.65}>
            <line x1={32} y1={14} x2={59} y2={18} />
            <line x1={32} y1={40} x2={59} y2={36} />
          </g>
          <g stroke={SURFACE} strokeWidth={1}>
            <path d={pieSlice(25, 27, 15, 115, 280)} fill={c0} />
            <path d={pieSlice(25, 27, 15, 280, 360)} fill={c1} />
            <path d={pieSlice(25, 27, 15, 0, 65)} fill={c1} />
            <path d={pieSlice(25, 27, 15, 65, 115)} fill={c4} />
            <path d={pieSlice(60, 27, 9.5, 0, 140)} fill={c2} />
            <path d={pieSlice(60, 27, 9.5, 140, 260)} fill={c3} />
            <path d={pieSlice(60, 27, 9.5, 260, 360)} fill={c4} />
          </g>
        </g>
      );

    case "barOfPie":
      return (
        <g>
          <g stroke={AXIS} strokeWidth={0.85} opacity={0.65}>
            <line x1={32} y1={14} x2={54} y2={12} />
            <line x1={32} y1={40} x2={54} y2={42} />
          </g>
          <g stroke={SURFACE} strokeWidth={1}>
            <path d={pieSlice(25, 27, 15, 115, 280)} fill={c0} />
            <path d={pieSlice(25, 27, 15, 280, 360)} fill={c1} />
            <path d={pieSlice(25, 27, 15, 0, 65)} fill={c1} />
            <path d={pieSlice(25, 27, 15, 65, 115)} fill={c4} />
            <rect x={54} y={12} width={11} height={11} fill={c2} />
            <rect x={54} y={23} width={11} height={10} fill={c3} />
            <rect x={54} y={33} width={11} height={9} fill={c4} />
          </g>
        </g>
      );

    case "pie3D":
      return (
        <g>
          {/* Extruded 3D side rim along front half (90°..270°) */}
          <path d={ellipseWall(40, 24, 22, 13, 6.5, 90, 155)} fill={c0} />
          <path d={ellipseWall(40, 24, 22, 13, 6.5, 90, 155)} fill="black" fillOpacity={0.24} />
          <path d={ellipseWall(40, 24, 22, 13, 6.5, 155, 245)} fill={c1} />
          <path d={ellipseWall(40, 24, 22, 13, 6.5, 155, 245)} fill="black" fillOpacity={0.24} />
          <path d={ellipseWall(40, 24, 22, 13, 6.5, 245, 270)} fill={c2} />
          <path d={ellipseWall(40, 24, 22, 13, 6.5, 245, 270)} fill="black" fillOpacity={0.24} />
          {/* Tilted elliptical top slices */}
          <g stroke={SURFACE} strokeWidth={1}>
            <path d={ellipseSlice(40, 24, 22, 13, 0, 155)} fill={c0} />
            <path d={ellipseSlice(40, 24, 22, 13, 155, 245)} fill={c1} />
            <path d={ellipseSlice(40, 24, 22, 13, 245, 315)} fill={c2} />
            <path d={ellipseSlice(40, 24, 22, 13, 315, 360)} fill={c3} />
          </g>
        </g>
      );

    // --- Scatter / Bubble / Radar / Combination (4) ---
    case "scatter":
      return (
        <>
          <Grid2D />
          <g>
            {[
              [18, 37],
              [25, 31],
              [34, 29],
              [44, 22],
              [53, 19],
              [64, 13],
            ].map(([x, y], i) => (
              <circle key={`a-${i}`} cx={x} cy={y} r={2.4} fill={c0} />
            ))}
            {[
              [20, 28],
              [30, 35],
              [40, 25],
              [49, 30],
              [58, 22],
              [67, 17],
            ].map(([x, y], i) => (
              <circle key={`b-${i}`} cx={x} cy={y} r={2.4} fill={c1} />
            ))}
            {[
              [23, 20],
              [36, 17],
              [47, 14],
              [61, 29],
            ].map(([x, y], i) => (
              <circle key={`c-${i}`} cx={x} cy={y} r={2.4} fill={c2} />
            ))}
          </g>
        </>
      );

    case "bubble":
      return (
        <>
          <Grid2D />
          <g strokeWidth={1.2}>
            <circle cx={23} cy={33} r={5.5} fill={c0} fillOpacity={0.48} stroke={c0} />
            <circle cx={38} cy={22} r={7.5} fill={c1} fillOpacity={0.48} stroke={c1} />
            <circle cx={56} cy={28} r={6.2} fill={c2} fillOpacity={0.48} stroke={c2} />
            <circle cx={63} cy={15} r={4.2} fill={c4} fillOpacity={0.55} stroke={c4} />
            <circle cx={28} cy={18} r={3.5} fill={c3} fillOpacity={0.62} stroke={c7} />
            <circle cx={47} cy={36} r={3.8} fill={c0} fillOpacity={0.55} stroke={c0} />
          </g>
        </>
      );

    case "radar": {
      const cx = 40;
      const cy = 28;
      const angles = [0, 72, 144, 216, 288];
      const poly = (radii: number[]) =>
        radii
          .map((r, i) =>
            polar(cx, cy, r, angles[i])
              .map((v) => v.toFixed(1))
              .join(","),
          )
          .join(" ");
      return (
        <g>
          {[7, 13, 19].map((r) => (
            <polygon key={r} points={poly([r, r, r, r, r])} fill="none" stroke={GRID} strokeWidth={0.75} />
          ))}
          {angles.map((a) => {
            const [x, y] = polar(cx, cy, 19, a);
            return <line key={a} x1={cx} y1={cy} x2={x} y2={y} stroke={GRID} strokeWidth={0.75} />;
          })}
          <polygon points={poly([17, 13, 15, 11, 16])} fill={c0} fillOpacity={0.28} stroke={c0} strokeWidth={1.6} />
          <polygon points={poly([11, 18, 10, 16, 12])} fill={c1} fillOpacity={0.28} stroke={c1} strokeWidth={1.6} />
        </g>
      );
    }

    case "combination": {
      const linePts: [number, number][] = [
        [19, 32],
        [33, 21],
        [47, 25],
        [61, 12],
      ];
      return (
        <>
          <Grid2D />
          <rect x={15} y={28} width={8} height={17} rx={1} fill={c0} fillOpacity={0.85} />
          <rect x={29} y={20} width={8} height={25} rx={1} fill={c0} fillOpacity={0.85} />
          <rect x={43} y={25} width={8} height={20} rx={1} fill={c0} fillOpacity={0.85} />
          <rect x={57} y={16} width={8} height={29} rx={1} fill={c0} fillOpacity={0.85} />
          <polyline
            fill="none"
            stroke={c2}
            strokeWidth={2}
            strokeLinecap="round"
            strokeLinejoin="round"
            points={linePts.map((p) => p.join(",")).join(" ")}
          />
          {linePts.map(([x, y], i) => (
            <circle key={i} cx={x} cy={y} r={2.2} fill={SURFACE} stroke={c2} strokeWidth={1.5} />
          ))}
        </>
      );
    }

    // --- Advanced / Statistical / Relational (14) ---
    case "funnel":
      return (
        <g stroke={SURFACE} strokeWidth={1}>
          <polygon points="14,9 66,9 60,17.5 20,17.5" fill={c0} />
          <polygon points="20,18.5 60,18.5 54,27 26,27" fill={c1} />
          <polygon points="26,28 54,28 48.5,36.5 31.5,36.5" fill={c4} />
          <polygon points="31.5,37.5 48.5,37.5 44,46 36,46" fill={c2} />
        </g>
      );

    case "waterfall":
      return (
        <>
          <Grid2D />
          <g stroke={AXIS} strokeWidth={0.75} strokeDasharray="2 1.5" opacity={0.7}>
            <line x1={21} y1={27} x2={26} y2={27} />
            <line x1={34} y1={17} x2={39} y2={17} />
            <line x1={47} y1={24} x2={52} y2={24} />
            <line x1={60} y1={14} x2={64} y2={14} />
          </g>
          <rect x={13} y={27} width={8} height={18} rx={1} fill={c0} />
          <rect x={26} y={17} width={8} height={10} rx={1} fill={c6} />
          <rect x={39} y={17} width={8} height={7} rx={1} fill={c2} />
          <rect x={52} y={14} width={8} height={10} rx={1} fill={c6} />
          <rect x={64} y={14} width={7} height={31} rx={1} fill={c0} />
        </>
      );

    case "pareto": {
      const curve: [number, number][] = [
        [17, 26],
        [28, 17],
        [39, 13],
        [50, 11],
        [61, 10],
      ];
      return (
        <>
          <Grid2D />
          <rect x={13} y={17} width={8} height={28} rx={1} fill={c0} />
          <rect x={24} y={25} width={8} height={20} rx={1} fill={c0} />
          <rect x={35} y={32} width={8} height={13} rx={1} fill={c0} />
          <rect x={46} y={37} width={8} height={8} rx={1} fill={c0} />
          <rect x={57} y={40} width={8} height={5} rx={1} fill={c0} />
          <polyline
            fill="none"
            stroke={c2}
            strokeWidth={1.8}
            strokeLinecap="round"
            strokeLinejoin="round"
            points={curve.map((p) => p.join(",")).join(" ")}
          />
          {curve.map(([x, y], i) => (
            <circle key={i} cx={x} cy={y} r={1.8} fill={SURFACE} stroke={c2} strokeWidth={1.4} />
          ))}
        </>
      );
    }

    case "histogram":
      return (
        <>
          <Grid2D />
          <g stroke={SURFACE} strokeWidth={0.9}>
            <rect x={13} y={37} width={9.5} height={8} fill={c5} />
            <rect x={22.5} y={28} width={9.5} height={17} fill={c0} fillOpacity={0.82} />
            <rect x={32} y={14} width={9.5} height={31} fill={c0} />
            <rect x={41.5} y={19} width={9.5} height={26} fill={c0} fillOpacity={0.9} />
            <rect x={51} y={30} width={9.5} height={15} fill={c0} fillOpacity={0.78} />
            <rect x={60.5} y={39} width={9.5} height={6} fill={c5} />
          </g>
        </>
      );

    case "boxplot":
      return (
        <>
          <Grid2D />
          {[
            { cx: 22, top: 14, q3: 20, med: 27, q1: 35, bot: 41, color: c0 },
            { cx: 41, top: 10, q3: 16, med: 22, q1: 30, bot: 37, color: c1 },
            { cx: 60, top: 16, q3: 22, med: 29, q1: 36, bot: 42, color: c4 },
          ].map(({ cx, top, q3, med, q1, bot, color }) => (
            <g key={cx} stroke={color} strokeWidth={1.4}>
              <line x1={cx} y1={top} x2={cx} y2={q3} />
              <line x1={cx} y1={q1} x2={cx} y2={bot} />
              <line x1={cx - 4} y1={top} x2={cx + 4} y2={top} />
              <line x1={cx - 4} y1={bot} x2={cx + 4} y2={bot} />
              <rect x={cx - 6} y={q3} width={12} height={q1 - q3} rx={1} fill={color} fillOpacity={0.28} />
              <line x1={cx - 6} y1={med} x2={cx + 6} y2={med} strokeWidth={2} />
            </g>
          ))}
        </>
      );

    case "candlestick":
      return (
        <>
          <Grid2D />
          {[
            { cx: 17, hi: 19, top: 24, bot: 34, lo: 40, up: true },
            { cx: 29, hi: 15, top: 20, bot: 30, lo: 36, up: false },
            { cx: 41, hi: 13, top: 18, bot: 27, lo: 33, up: true },
            { cx: 53, hi: 18, top: 23, bot: 33, lo: 39, up: false },
            { cx: 65, hi: 11, top: 15, bot: 24, lo: 29, up: true },
          ].map(({ cx, hi, top, bot, lo, up }) => {
            const color = up ? c6 : c2;
            return (
              <g key={cx}>
                <line x1={cx} y1={hi} x2={cx} y2={lo} stroke={color} strokeWidth={1.4} />
                <rect x={cx - 3.5} y={top} width={7} height={bot - top} rx={0.8} fill={color} />
              </g>
            );
          })}
        </>
      );

    case "heatmap": {
      const levels = [
        [0.18, 0.42, 0.72, 0.92, 0.55],
        [0.35, 0.85, 1.0, 0.65, 0.3],
        [0.62, 0.95, 0.52, 0.25, 0.16],
        [0.24, 0.46, 0.32, 0.76, 0.88],
      ];
      return (
        <g>
          {levels.map((row, r) =>
            row.map((op, c) => (
              <rect
                key={`${r}-${c}`}
                x={12 + c * 11.5}
                y={9 + r * 9.5}
                width={10}
                height={8}
                rx={1.5}
                fill={op > 0.82 ? c2 : op > 0.5 ? c0 : c1}
                fillOpacity={0.2 + op * 0.78}
              />
            )),
          )}
        </g>
      );
    }

    case "treemap":
      return (
        <g stroke={SURFACE} strokeWidth={1.4}>
          <rect x={11} y={9} width={30} height={24} rx={2} fill={c0} />
          <rect x={11} y={33} width={18} height={13} rx={2} fill={c5} />
          <rect x={29} y={33} width={12} height={13} rx={2} fill={c4} />
          <rect x={41} y={9} width={28} height={15} rx={2} fill={c1} />
          <rect x={41} y={24} width={16} height={22} rx={2} fill={c2} />
          <rect x={57} y={24} width={12} height={12} rx={2} fill={c3} />
          <rect x={57} y={36} width={12} height={10} rx={2} fill={c6} />
        </g>
      );

    case "sunburst":
      return (
        <g stroke={SURFACE} strokeWidth={0.9}>
          {/* Inner parent ring */}
          <path d={ringArc(40, 27, 12.5, 5.5, 0, 140)} fill={c0} />
          <path d={ringArc(40, 27, 12.5, 5.5, 140, 255)} fill={c1} />
          <path d={ringArc(40, 27, 12.5, 5.5, 255, 360)} fill={c2} />
          {/* Outer child ring */}
          <path d={ringArc(40, 27, 19.5, 12.5, 0, 62)} fill={c0} fillOpacity={0.78} />
          <path d={ringArc(40, 27, 19.5, 12.5, 62, 115)} fill={c5} />
          <path d={ringArc(40, 27, 19.5, 12.5, 115, 140)} fill={c4} />
          <path d={ringArc(40, 27, 19.5, 12.5, 140, 200)} fill={c1} fillOpacity={0.78} />
          <path d={ringArc(40, 27, 19.5, 12.5, 200, 255)} fill={c6} />
          <path d={ringArc(40, 27, 19.5, 12.5, 255, 312)} fill={c2} fillOpacity={0.78} />
          <path d={ringArc(40, 27, 19.5, 12.5, 312, 360)} fill={c3} />
        </g>
      );

    case "sankey":
      return (
        <g>
          {/* Flow ribbons */}
          <path d="M16,13 C28,13 28,15 39,15 L39,23 C28,23 28,21 16,21 Z" fill={c0} fillOpacity={0.34} />
          <path d="M16,21 C28,21 28,31 39,31 L39,36 C28,36 28,25 16,25 Z" fill={c0} fillOpacity={0.26} />
          <path d="M16,32 C28,32 28,36 39,36 L39,43 C28,43 28,41 16,41 Z" fill={c1} fillOpacity={0.36} />
          <path d="M43,15 C54,15 54,11 64,11 L64,19 C54,19 54,23 43,23 Z" fill={c4} fillOpacity={0.36} />
          <path d="M43,31 C54,31 54,24 64,24 L64,32 C54,32 54,37 43,37 Z" fill={c2} fillOpacity={0.34} />
          <path d="M43,37 C54,37 54,37 64,37 L64,44 C54,44 54,43 43,43 Z" fill={c1} fillOpacity={0.34} />
          {/* Nodes */}
          <rect x={12} y={12} width={4} height={14} rx={1} fill={c0} />
          <rect x={12} y={31} width={4} height={11} rx={1} fill={c1} />
          <rect x={39} y={14} width={4} height={10} rx={1} fill={c4} />
          <rect x={39} y={30} width={4} height={14} rx={1} fill={c2} />
          <rect x={64} y={10} width={4} height={10} rx={1} fill={c0} />
          <rect x={64} y={23} width={4} height={10} rx={1} fill={c2} />
          <rect x={64} y={36} width={4} height={9} rx={1} fill={c6} />
        </g>
      );

    case "relation":
      return (
        <g>
          <g stroke={AXIS} strokeWidth={1.1} opacity={0.6}>
            <line x1={40} y1={27} x2={20} y2={16} />
            <line x1={40} y1={27} x2={22} y2={38} />
            <line x1={40} y1={27} x2={60} y2={15} />
            <line x1={40} y1={27} x2={62} y2={36} />
            <line x1={40} y1={27} x2={44} y2={12} />
            <line x1={20} y1={16} x2={44} y2={12} />
            <line x1={60} y1={15} x2={62} y2={36} />
          </g>
          <circle cx={40} cy={27} r={5.5} fill={c0} stroke={SURFACE} strokeWidth={1.2} />
          <circle cx={20} cy={16} r={4} fill={c1} stroke={SURFACE} strokeWidth={1.2} />
          <circle cx={22} cy={38} r={3.6} fill={c2} stroke={SURFACE} strokeWidth={1.2} />
          <circle cx={44} cy={12} r={3.2} fill={c4} stroke={SURFACE} strokeWidth={1.2} />
          <circle cx={60} cy={15} r={4.2} fill={c6} stroke={SURFACE} strokeWidth={1.2} />
          <circle cx={62} cy={36} r={3.8} fill={c3} stroke={SURFACE} strokeWidth={1.2} />
        </g>
      );

    case "chord": {
      const cx = 40;
      const cy = 27;
      const rIn = 15.5;
      const ribbonPath = (a1: number, a2: number, b1: number, b2: number) => {
        const [x1, y1] = polar(cx, cy, rIn, a1);
        const [x2, y2] = polar(cx, cy, rIn, a2);
        const [x3, y3] = polar(cx, cy, rIn, b1);
        const [x4, y4] = polar(cx, cy, rIn, b2);
        return `M ${x1.toFixed(1)} ${y1.toFixed(1)} Q ${cx} ${cy} ${x3.toFixed(1)} ${y3.toFixed(1)} L ${x4.toFixed(1)} ${y4.toFixed(1)} Q ${cx} ${cy} ${x2.toFixed(1)} ${y2.toFixed(1)} Z`;
      };
      return (
        <g>
          <path d={ribbonPath(18, 52, 170, 210)} fill={c0} fillOpacity={0.34} />
          <path d={ribbonPath(95, 130, 275, 315)} fill={c1} fillOpacity={0.34} />
          <path d={ribbonPath(212, 240, 322, 348)} fill={c2} fillOpacity={0.34} />
          <path d={ringArc(cx, cy, 19.5, 15.5, 5, 82)} fill={c0} />
          <path d={ringArc(cx, cy, 19.5, 15.5, 88, 162)} fill={c1} />
          <path d={ringArc(cx, cy, 19.5, 15.5, 168, 255)} fill={c2} />
          <path d={ringArc(cx, cy, 19.5, 15.5, 261, 355)} fill={c4} />
        </g>
      );
    }

    case "gauge":
      return (
        <g>
          <path d={ringArc(40, 39, 23, 16, 270, 330)} fill={c6} />
          <path d={ringArc(40, 39, 23, 16, 330, 390)} fill={c7} />
          <path d={ringArc(40, 39, 23, 16, 390, 450)} fill={c2} />
          <line x1={40} y1={39} x2={52.5} y2={24} stroke={INK} strokeWidth={2.2} strokeLinecap="round" />
          <circle cx={40} cy={39} r={3.5} fill={c0} stroke={SURFACE} strokeWidth={1.2} />
        </g>
      );

    case "wordCloud":
      return (
        <g>
          <rect x={23} y={22} width={34} height={9} rx={4.5} fill={c0} />
          <rect x={14} y={13} width={22} height={6} rx={3} fill={c1} />
          <rect x={41} y={12} width={25} height={6.5} rx={3.25} fill={c2} />
          <rect x={13} y={33.5} width={25} height={6} rx={3} fill={c4} />
          <rect x={42} y={33.5} width={24} height={6} rx={3} fill={c6} />
          <rect x={26} y={42} width={16} height={4.5} rx={2.25} fill={c7} />
          <rect x={45} y={42} width={12} height={4.5} rx={2.25} fill={c5} />
          <rect x={10} y={24} width={10} height={5} rx={2.5} fill={c3} />
          <rect x={60} y={24} width={10} height={5} rx={2.5} fill={c1} />
        </g>
      );

    default:
      return null;
  }
}

/** Every chart `labelId` in `@univerjs-pro/chart-ui`'s `CHART_TYPE_CATALOG` that has a dedicated miniature artwork. */
export const SUPPORTED_CHART_THUMBNAILS: ReadonlySet<string> = new Set([
  "column",
  "columnStacked",
  "columnPercentStacked",
  "column3D",
  "columnStacked3D",
  "columnPercentStacked3D",
  "bar",
  "barStacked",
  "barPercentStacked",
  "bar3D",
  "barStacked3D",
  "barPercentStacked3D",
  "line",
  "lineStacked",
  "linePercentStacked",
  "line3D",
  "area",
  "areaStacked",
  "areaPercentStacked",
  "area3D",
  "areaStacked3D",
  "areaPercentStacked3D",
  "pie",
  "donut",
  "pieOfPie",
  "barOfPie",
  "pie3D",
  "scatter",
  "bubble",
  "radar",
  "combination",
  "funnel",
  "waterfall",
  "pareto",
  "histogram",
  "boxplot",
  "candlestick",
  "heatmap",
  "treemap",
  "sunburst",
  "sankey",
  "relation",
  "chord",
  "gauge",
  "wordCloud",
]);

export function hasChartThumbnail(labelId: string): boolean {
  return SUPPORTED_CHART_THUMBNAILS.has(labelId);
}

/**
 * Renders a distinct, Univer-themed multi-color miniature chart preview for every entry in
 * `@univerjs-pro/chart-ui`'s `CHART_TYPE_CATALOG` (all 45 chart types & subtypes).
 */
export function ChartThumbnail({ labelId, colors }: { labelId: string; colors?: readonly string[] }) {
  const artwork = renderArtwork(labelId, colors ?? UNIVER_DEFAULT_CHART_COLORS);
  if (!artwork) return null;
  return (
    <svg className="office-chart-svg" viewBox="0 0 80 54" width={80} height={54} aria-hidden="true">
      {artwork}
    </svg>
  );
}

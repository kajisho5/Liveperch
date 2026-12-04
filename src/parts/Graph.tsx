// The graph of the last 10 minutes: bitrate above, cache below, one time axis
// (docs/design.ja.md chapter 10.2). Drawn with our own SVG, no chart library (issue #12).
// The core cut the readings into unbroken runs: a time not read stays empty, never joined.
import { useLayoutEffect, useRef, useState } from "react";
import type { Graph as GraphState, GraphMark, GraphPoint } from "../types";
import { clockMinutes } from "../text";
import { GraphMarkShape, toneColour } from "./Marks";

// Heights, measured on the approved mock-ups (P1-Calm.png), from the top of the time labels.
const LABEL_Y = 14;
const BIT_TOP = 28;
const BIT_ZERO = 160;
const MARK_Y = 178;
const CACHE_TOP = 196;
const CACHE_ZERO = 320;
const HEIGHT = 330;
/** Room on the right for the scale's labels. */
const RIGHT = 54;

/** A round top for the bitrate scale, in bits per second. */
function bitrateTop(graph: GraphState): number {
  let max = 0;
  for (const run of graph.runs) for (const p of run) max = Math.max(max, p.bitrate);
  // Nothing read: the scale of the mock-ups.
  if (max === 0) return 8_000_000;
  const steps = [2, 4, 8, 12, 16, 20, 30, 40, 50, 60, 80, 100, 150, 200].map((m) => m * 1_000_000);
  return steps.find((s) => s >= max * 1.05) ?? Math.ceil((max * 1.05) / 50_000_000) * 50_000_000;
}

/** Every even minute on this PC's clock between `from` and `to`. */
function ticks(from: number, to: number): number[] {
  const d = new Date(from);
  d.setSeconds(0, 0);
  if (d.getTime() < from) d.setMinutes(d.getMinutes() + 1);
  if (d.getMinutes() % 2 === 1) d.setMinutes(d.getMinutes() + 1);
  const out: number[] = [];
  for (let t = d.getTime(); t <= to; t += 120_000) out.push(t);
  return out;
}

interface Props {
  graph: GraphState;
  notRead: string;
}

export function Graph({ graph, notRead }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(976);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const x0 = 0.5;
  const x1 = Math.max(x0 + 1, width - RIGHT) - 0.5;
  const span = Math.max(1, graph.to - graph.from);
  const xOf = (t: number) => x0 + ((t - graph.from) / span) * (x1 - x0);
  const top = bitrateTop(graph);
  const bitY = (b: number) => BIT_ZERO - (Math.min(b, top) / top) * (BIT_ZERO - BIT_TOP);
  const cacheY = (c: number) => CACHE_ZERO - (Math.min(c, 100) / 100) * (CACHE_ZERO - CACHE_TOP);

  // The empty stretches: before the first run, between runs, after the last.
  const empty: [number, number][] = [];
  let at = graph.from;
  for (const run of graph.runs) {
    empty.push([at, run[0].t]);
    at = run[run.length - 1].t;
  }
  empty.push([at, graph.to]);

  return (
    <div ref={box} className="relative w-full" style={{ height: HEIGHT }}>
      <svg width={width} height={HEIGHT} className="absolute inset-0 overflow-visible" role="img" aria-label="Bitrate and cache, last 10 minutes">
        {ticks(graph.from, graph.to).map((t) => (
          <g key={t}>
            <line x1={xOf(t)} y1={BIT_TOP} x2={xOf(t)} y2={CACHE_ZERO} stroke="var(--color-edge)" />
            <text x={xOf(t)} y={LABEL_Y} fill="var(--color-mute)" fontSize={13} textAnchor="middle">
              {clockMinutes(t)}
            </text>
          </g>
        ))}
        <line x1={x0} y1={BIT_TOP} x2={x0} y2={CACHE_ZERO} stroke="var(--color-edge)" />
        <line x1={x1} y1={BIT_TOP} x2={x1} y2={CACHE_ZERO} stroke="var(--color-edge)" />
        <line x1={x0} y1={BIT_ZERO} x2={x1} y2={BIT_ZERO} stroke="var(--color-edge)" />
        <line x1={x0} y1={CACHE_TOP} x2={x1} y2={CACHE_TOP} stroke="var(--color-edge)" />
        <line x1={x0} y1={CACHE_ZERO} x2={x1} y2={CACHE_ZERO} stroke="var(--color-edge)" />

        {empty
          .filter(([a, b]) => xOf(b) - xOf(a) >= 90)
          .map(([a, b]) => (
            <g key={`gap-${a}`} fill="var(--color-mute)" fontSize={13} textAnchor="middle">
              <text x={(xOf(a) + xOf(b)) / 2} y={(BIT_TOP + BIT_ZERO) / 2 + 5}>
                {notRead}
              </text>
              <text x={(xOf(a) + xOf(b)) / 2} y={(CACHE_TOP + CACHE_ZERO) / 2 + 5}>
                {notRead}
              </text>
            </g>
          ))}

        {graph.runs.map((run) => (
          <Run key={run[0].t} run={run} xOf={xOf} bitY={bitY} cacheY={cacheY} />
        ))}

        {spread(graph.marks.map((m) => ({ ...m, x: xOf(m.t) }))).map((m) => (
          <GraphMarkShape key={m.t} level={m.level} cx={m.x} cy={MARK_Y} />
        ))}

        <g fill="var(--color-mute)" fontSize={12}>
          <text x={x1 + 10} y={BIT_TOP + 4}>
            {`${top / 1_000_000} Mbps`}
          </text>
          <text x={x1 + 10} y={BIT_ZERO + 4}>
            0
          </text>
          <text x={x1 + 10} y={CACHE_TOP + 4}>
            100 %
          </text>
          <text x={x1 + 10} y={CACHE_ZERO + 4}>
            0
          </text>
        </g>
      </svg>
    </div>
  );
}

function Run({
  run,
  xOf,
  bitY,
  cacheY,
}: {
  run: GraphPoint[];
  xOf: (t: number) => number;
  bitY: (b: number) => number;
  cacheY: (c: number) => number;
}) {
  const bitrate = run.map((p) => `${xOf(p.t).toFixed(1)},${bitY(p.bitrate).toFixed(1)}`).join(" ");
  // The cache, a segment at a time: each takes the colour of the road at its later reading.
  const segments: { a: GraphPoint; b: GraphPoint }[] = [];
  for (let i = 1; i < run.length; i++) {
    if (run[i - 1].cache !== null && run[i].cache !== null) segments.push({ a: run[i - 1], b: run[i] });
  }
  const lone = run.length === 1 && run[0].cache !== null ? run[0] : null;
  return (
    <g>
      {areas(segments).map((area) => (
        <polygon
          key={`f${area.points[0].t}`}
          points={[
            ...area.points.map((p) => `${xOf(p.t)},${cacheY(p.cache!)}`),
            `${xOf(area.points[area.points.length - 1].t)},${cacheY(0)}`,
            `${xOf(area.points[0].t)},${cacheY(0)}`,
          ].join(" ")}
          fill={toneColour[area.tone]}
          fillOpacity={0.35}
        />
      ))}
      {segments.map(({ a, b }) => (
        <line
          key={`c${b.t}`}
          x1={xOf(a.t)}
          y1={cacheY(a.cache!)}
          x2={xOf(b.t)}
          y2={cacheY(b.cache!)}
          stroke={toneColour[b.tone]}
          strokeWidth={2}
          strokeLinecap="round"
        />
      ))}
      {lone && <circle cx={xOf(lone.t)} cy={cacheY(lone.cache!)} r={1.5} fill={toneColour[lone.tone]} />}
      {run.length > 1 ? (
        <polyline points={bitrate} fill="none" stroke="var(--color-ink)" strokeWidth={2} strokeLinejoin="round" />
      ) : (
        <circle cx={xOf(run[0].t)} cy={bitY(run[0].bitrate)} r={1.5} fill="var(--color-ink)" />
      )}
    </g>
  );
}

/** Neighbouring segments of one colour, as one area under the cache line (no seams between). */
function areas(segments: { a: GraphPoint; b: GraphPoint }[]): { tone: GraphPoint["tone"]; points: GraphPoint[] }[] {
  const out: { tone: GraphPoint["tone"]; points: GraphPoint[] }[] = [];
  for (const { a, b } of segments) {
    if (b.tone === "plain") continue;
    const last = out[out.length - 1];
    if (last && last.tone === b.tone && last.points[last.points.length - 1] === a) last.points.push(b);
    else out.push({ tone: b.tone, points: [a, b] });
  }
  return out;
}

/** Marks closer than a mark's width would overlap: the higher one stands for both. */
export function spread<T extends { x: number; level: GraphMark["level"] }>(marks: T[], gap = 18): T[] {
  const out: T[] = [];
  for (const m of marks) {
    const last = out[out.length - 1];
    if (last && m.x - last.x < gap) {
      if (m.level === "right_now" && last.level !== "right_now") out[out.length - 1] = m;
    } else out.push(m);
  }
  return out;
}

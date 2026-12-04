// The five marks of DESIGN.md chapter 6, 26 px across, and the small marks on the graph.
// Shape first, then colour: each mark can be told apart without its colour.
import type { Level, Line, Mark } from "../types";

const INK = "var(--color-ink)";
const AMBER = "var(--color-amber)";
const ON_AMBER = "var(--color-on-amber)";
const RED = "var(--color-red)";
const ON_RED = "var(--color-on-red)";
const FAINT = "var(--color-faint)";
const MUTE = "var(--color-mute)";

/** A mark centred on (cx, cy), drawn inside an SVG. */
export function MarkShape({ mark, cx, cy, r = 12 }: { mark: Mark; cx: number; cy: number; r?: number }) {
  switch (mark) {
    case "normal":
      return (
        <g>
          <circle cx={cx} cy={cy} r={r - 1} fill="none" stroke={INK} strokeWidth={2} />
          <path
            d={`M${cx - 5 * (r / 12)} ${cy} L${cx - 1.5 * (r / 12)} ${cy + 3.5 * (r / 12)} L${cx + 5.5 * (r / 12)} ${cy - 4 * (r / 12)}`}
            fill="none"
            stroke={INK}
            strokeWidth={2}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </g>
      );
    case "look_at_this":
      return <Bang cx={cx} cy={cy} r={r} />;
    case "stopped":
      return <Cross cx={cx} cy={cy} r={r} />;
    case "reconnecting":
      return (
        <g>
          <circle cx={cx} cy={cy} r={r} fill={AMBER} />
          {/* Two arrows chasing each other round. */}
          <path d={`M${cx + 5} ${cy - 2} A5.5 5.5 0 0 0 ${cx - 4.5} ${cy - 3}`} fill="none" stroke={ON_AMBER} strokeWidth={2} strokeLinecap="round" />
          <path d={`M${cx + 6.5} ${cy - 6} L${cx + 5.5} ${cy - 1.5} L${cx + 1.5} ${cy - 3}`} fill="none" stroke={ON_AMBER} strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" />
          <path d={`M${cx - 5} ${cy + 2} A5.5 5.5 0 0 0 ${cx + 4.5} ${cy + 3}`} fill="none" stroke={ON_AMBER} strokeWidth={2} strokeLinecap="round" />
          <path d={`M${cx - 6.5} ${cy + 6} L${cx - 5.5} ${cy + 1.5} L${cx - 1.5} ${cy + 3}`} fill="none" stroke={ON_AMBER} strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" />
        </g>
      );
    case "not_yet":
      return <circle cx={cx} cy={cy} r={r - 1} fill="none" stroke={FAINT} strokeWidth={2} strokeDasharray="4 3" />;
  }
}

function Bang({ cx, cy, r }: { cx: number; cy: number; r: number }) {
  const s = r / 12;
  return (
    <g>
      <circle cx={cx} cy={cy} r={r} fill={AMBER} />
      <line x1={cx} y1={cy - 6 * s} x2={cx} y2={cy + 1.5 * s} stroke={ON_AMBER} strokeWidth={2.6 * s} strokeLinecap="round" />
      <circle cx={cx} cy={cy + 5.5 * s} r={1.5 * s} fill={ON_AMBER} />
    </g>
  );
}

function Cross({ cx, cy, r }: { cx: number; cy: number; r: number }) {
  const d = 4.5 * (r / 12);
  return (
    <g>
      <circle cx={cx} cy={cy} r={r} fill={RED} />
      <path d={`M${cx - d} ${cy - d} L${cx + d} ${cy + d} M${cx + d} ${cy - d} L${cx - d} ${cy + d}`} stroke={ON_RED} strokeWidth={2.4 * (r / 12)} strokeLinecap="round" />
    </g>
  );
}

/** The mark on the graph where a notice was raised. */
export function GraphMarkShape({ level, cx, cy }: { level: Level; cx: number; cy: number }) {
  return level === "right_now" ? <Cross cx={cx} cy={cy} r={8} /> : <Bang cx={cx} cy={cy} r={8} />;
}

/** A road line from (x1, y) to (x2, y), as DESIGN.md chapter 5 draws it. */
export function RoadLine({ line, x1, x2, y }: { line: Line; x1: number; x2: number; y: number }) {
  if (x2 <= x1) return null;
  switch (line) {
    case "white_solid":
      return <line x1={x1} y1={y} x2={x2} y2={y} stroke={INK} strokeWidth={3} />;
    case "amber_dashed":
      return <line x1={x1} y1={y} x2={x2} y2={y} stroke={AMBER} strokeWidth={3} strokeDasharray="6 4" />;
    case "red_dashed":
      return <line x1={x1} y1={y} x2={x2} y2={y} stroke={RED} strokeWidth={3} strokeDasharray="6 4" />;
    case "dotted":
      return <line x1={x1} y1={y} x2={x2} y2={y} stroke={FAINT} strokeWidth={2} strokeDasharray="2 5" strokeLinecap="round" />;
  }
}

export const toneColour = { plain: INK, amber: AMBER, red: RED } as const;
export const muteColour = MUTE;

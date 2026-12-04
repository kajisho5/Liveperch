// The record screen (issue #15; approved mock-up docs/design/screens/P6-Record.png): the
// stream going on, or the last one, from its start to its last line. Everything shown comes
// from the core (crates/core/src/history.rs). Where the unit was not read, nothing is drawn.
//
// "Save as CSV" and "Save a report" (issue #16) open the system's "Save" window from the app
// (src-tauri/src/main.rs): the person picks the place, and the window itself is given no
// permission for files. The CSV and the report are made by the core (crates/core/src/export.rs).
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { MarkShape, RoadLine, toneColour } from "./parts/Marks";
import { happened, recordRefused, recordWords } from "./recordText";
import { clock, clockMinutes, type Lang } from "./text";
import type { History, HistoryPoint, Mark, Refused } from "./types";

// Heights from the top of this screen (just under the header), measured on P6-Record.png.
const LABEL_Y = 49;
const GRID_TOP = 58;
const STATE_Y = 95;
const CACHE_LABEL_Y = 161;
const CACHE_TOP = 131;
const CACHE_ZERO = 185;
const GRID_BOTTOM = 201;
/** Where the time axis starts, from the left of the screen. */
const AXIS_LEFT = 162;
/** Room right of the time axis. */
const RIGHT = 54;
/** How often the record is read again while the screen is open. */
const REREAD_MS = 5000;

/** Round steps for the time axis, in minutes: the smallest that puts 5 or fewer in the record. */
const STEPS = [1, 2, 3, 5, 10, 15, 20, 30, 60, 120, 180, 240, 360, 720];

/** The whole record on one axis, with ticks at round times on this PC's clock inside it. */
function axis(from: number, to: number): { from: number; to: number; ticks: number[] } {
  const end = Math.max(to, from + 60_000);
  const minutes = (end - from) / 60_000;
  const step = (STEPS.find((s) => minutes / s <= 5) ?? 720) * 60_000;
  const day = new Date(from);
  day.setHours(0, 0, 0, 0);
  const ticks: number[] = [];
  for (let t = day.getTime() + Math.ceil((from - day.getTime()) / step) * step; t <= end; t += step) ticks.push(t);
  return { from, to: end, ticks };
}

const WEIGHT: { [m in Mark]: number } = { not_yet: 0, normal: 1, reconnecting: 2, look_at_this: 2, stopped: 3 };

/** Marks closer than a mark's width would overlap: the most urgent one stands for them. */
function spread(marks: { x: number; mark: Mark }[], gap = 18): { x: number; mark: Mark }[] {
  const out: { x: number; mark: Mark }[] = [];
  for (const m of marks) {
    const last = out[out.length - 1];
    if (last && m.x - last.x < gap) {
      if (WEIGHT[m.mark] > WEIGHT[last.mark]) last.mark = m.mark;
    } else out.push({ ...m });
  }
  return out;
}

function colourOf(mark: Mark | null): string {
  if (mark === "look_at_this" || mark === "reconnecting") return "var(--color-amber)";
  if (mark === "stopped") return "var(--color-red)";
  return "var(--color-ink)";
}

/** `now`: the unit's state now, as the main window's top right shows it (not from the record). */
export function Record({ lang, unitId, now, onBack }: { lang: Lang; unitId: number; now: ReactNode; onBack: () => void }) {
  const w = recordWords(lang);
  const [history, setHistory] = useState<History | null>(null);
  const [problem, setProblem] = useState<{ text: string; calm: boolean } | null>(null);
  const [saved, setSaved] = useState<{ text: string; bad: boolean } | null>(null);

  const read = useCallback(() => {
    invoke<History>("record_view", { id: unitId })
      .then((h) => {
        setHistory(h);
        setProblem(null);
      })
      // "No record yet" is not a problem: it is said in grey.
      .catch((e: Refused) => setProblem({ text: recordRefused(lang, e), calm: e.kind === "no_record" }));
  }, [lang, unitId]);
  useEffect(() => {
    read();
    const timer = setInterval(read, REREAD_MS);
    return () => clearInterval(timer);
  }, [read]);

  const save = async (command: "save_csv" | "save_report") => {
    try {
      const path = await invoke<string | null>(command, { id: unitId, lang, offsetMinutes: -new Date().getTimezoneOffset() });
      if (path !== null) setSaved({ text: w.saved(path), bad: false });
    } catch (e) {
      setSaved({ text: recordRefused(lang, e as Refused), bad: true });
    }
  };

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <div className="absolute top-[-44px] right-0 flex h-[44px] items-center gap-[18px]">
        {now}
        {history && (
          <>
            <button
              type="button"
              className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised"
              onClick={() => void save("save_csv")}
            >
              {w.saveCsv}
            </button>
            <button
              type="button"
              className="h-[44px] rounded-full bg-ink px-[18px] text-[14px] font-semibold text-panel hover:opacity-90"
              onClick={() => void save("save_report")}
            >
              {w.saveReport}
            </button>
          </>
        )}
        <button
          type="button"
          className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised"
          onClick={onBack}
        >
          {w.back}
        </button>
      </div>

      {problem && <p className={`m-0 mt-[34px] text-[14px] ${problem.calm ? "text-mute" : "text-amber"}`}>{problem.text}</p>}
      {history && <Graphs history={history} lang={lang} />}
      {history && (
        <>
          <div className="mt-[27px] flex items-baseline justify-between">
            <h2 className="m-0 text-[14px] leading-[20px] font-semibold">{w.happened}</h2>
            {saved && <p className={`m-0 ml-6 truncate text-[13px] ${saved.bad ? "text-amber" : "text-mute"}`}>{saved.text}</p>}
          </div>
          <ol className="m-0 mt-[16px] min-h-0 flex-1 list-none overflow-y-auto p-0">
            {history.happened.map((h, i) => (
              <li key={`${h.t}-${i}`} className="flex h-[50px] items-center border-t border-edge">
                <svg width={20} height={20} className="ml-[0px] shrink-0" aria-hidden>
                  {h.mark && <MarkShape mark={h.mark} cx={10} cy={10} r={10} />}
                </svg>
                <span className="ml-[18px] w-[102px] shrink-0 text-[15px] text-mute tabular-nums">{clock(h.t)}</span>
                <span className="w-[138px] shrink-0 truncate text-[15px] font-semibold">{history.unit_name}</span>
                <span className="min-w-0 truncate text-[15px]" style={{ color: colourOf(h.mark) }}>
                  {happened(lang, h)}
                </span>
              </li>
            ))}
          </ol>
          {history.cut_short && <p className="m-0 mt-[8px] text-[13px] text-mute">{w.cutShort}</p>}
        </>
      )}
      <p className="m-0 mt-auto pt-[12px] text-[13px] leading-[20px] text-mute">{w.note}</p>
    </div>
  );
}

function Graphs({ history, lang }: { history: History; lang: Lang }) {
  const w = recordWords(lang);
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(1144);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  const a = axis(history.from, history.to);
  const x0 = AXIS_LEFT;
  // Room on the right, as on P6: the last reading does not touch the edge.
  const x1 = Math.max(x0 + 1, width - RIGHT);
  const xOf = (t: number) => x0 + ((t - a.from) / Math.max(1, a.to - a.from)) * (x1 - x0);
  const cacheY = (c: number) => CACHE_ZERO - (Math.min(c, 100) / 100) * (CACHE_ZERO - CACHE_TOP);

  return (
    <div ref={box} className="relative w-full" style={{ height: GRID_BOTTOM }}>
      <svg width={width} height={GRID_BOTTOM} className="absolute inset-0 overflow-visible" role="img" aria-label={`${w.state}, ${w.cache}`}>
        {a.ticks.map((t) => (
          <g key={t}>
            <line x1={xOf(t)} y1={GRID_TOP} x2={xOf(t)} y2={GRID_BOTTOM} stroke="var(--color-edge)" />
            <text x={xOf(t)} y={LABEL_Y} fill="var(--color-mute)" fontSize={13} textAnchor="middle">
              {clockMinutes(t)}
            </text>
          </g>
        ))}
        <text x={0} y={STATE_Y + 5} fill="var(--color-ink)" fontSize={15} fontWeight={600}>
          {w.state}
        </text>
        <text x={0} y={CACHE_LABEL_Y + 5} fill="var(--color-ink)" fontSize={15} fontWeight={600}>
          {w.cache}
        </text>
        {history.runs.map((run) => (
          <Run key={run[0].t} run={run} xOf={xOf} cacheY={cacheY} />
        ))}
        {spread(history.marks.map((m) => ({ x: xOf(m.t), mark: m.mark }))).map((m) => (
          <MarkShape key={m.x} mark={m.mark} cx={m.x} cy={STATE_Y} r={8} />
        ))}
      </svg>
    </div>
  );
}

/** One unbroken run: the state line, then the cache, as on the main window's graph. */
function Run({ run, xOf, cacheY }: { run: HistoryPoint[]; xOf: (t: number) => number; cacheY: (c: number) => number }) {
  // Neighbouring seconds of one look, as one stretch of the state line.
  const stretches: { line: HistoryPoint["line"]; from: number; to: number }[] = [];
  for (let i = 1; i < run.length; i++) {
    const last = stretches[stretches.length - 1];
    if (last && last.line === run[i].line && last.to === run[i - 1].t) last.to = run[i].t;
    else stretches.push({ line: run[i].line, from: run[i - 1].t, to: run[i].t });
  }
  // The cache, in stretches of one colour: each segment takes the colour of its later reading.
  const parts: { tone: HistoryPoint["tone"]; points: HistoryPoint[] }[] = [];
  for (let i = 1; i < run.length; i++) {
    const a = run[i - 1];
    const b = run[i];
    if (a.cache === null || b.cache === null) continue;
    const last = parts[parts.length - 1];
    if (last && last.tone === b.tone && last.points[last.points.length - 1] === a) last.points.push(b);
    else parts.push({ tone: b.tone, points: [a, b] });
  }
  const at = (p: HistoryPoint) => `${xOf(p.t).toFixed(1)},${cacheY(p.cache!).toFixed(1)}`;
  return (
    <g>
      {stretches.map((s) => (
        <RoadLine key={`s${s.from}`} line={s.line} x1={xOf(s.from)} x2={xOf(s.to)} y={STATE_Y} />
      ))}
      {parts.map((p) => (
        <g key={`c${p.points[0].t}`}>
          {p.tone !== "plain" && (
            <polygon
              points={[...p.points.map(at), `${xOf(p.points[p.points.length - 1].t)},${cacheY(0)}`, `${xOf(p.points[0].t)},${cacheY(0)}`].join(" ")}
              fill={toneColour[p.tone]}
              fillOpacity={0.35}
            />
          )}
          <polyline points={p.points.map(at).join(" ")} fill="none" stroke={toneColour[p.tone]} strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" />
        </g>
      ))}
    </g>
  );
}

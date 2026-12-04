// The main window (issue #12; approved mock-ups docs/design/screens/P1-P4, and the "not read"
// screens approved on 2026-12-04). It gets everything from the app and decides nothing: the
// road, the top sentence's subject and every number come from the core (crates/core/src/screen.rs).
//
// The Units button opens the units screen (issue #13, Units.tsx).
// Not here yet: "I have seen this" (issue #14) and the Record button (issue #15).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import symbol from "../assets/logo/symbol-white.svg";
import { Graph } from "./parts/Graph";
import { toneColour } from "./parts/Marks";
import { Road } from "./parts/Road";
import { hms, langOfThisPc, top, who, words, type Lang } from "./text";
import type { Snapshot, UnitShown, UnitsShown, UnitUpdate } from "./types";
import { Units, type Tested } from "./Units";
import { unitsWords } from "./unitsText";

const lang: Lang = langOfThisPc();
document.documentElement.lang = lang;

/** The units as registered, the latest update of each, and what went wrong at start. */
function useUnits() {
  const [units, setUnits] = useState<UnitShown[] | null>(null);
  const [problems, setProblems] = useState<string[]>([]);
  const [latest, setLatest] = useState<Map<number, UnitUpdate>>(new Map());
  const reload = useCallback(() => {
    invoke<UnitsShown>("units").then((s) => setUnits(s.units));
  }, []);
  useEffect(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    listen<UnitUpdate>("unit-update", (event) => {
      setLatest((m) => new Map(m).set(event.payload.id, event.payload));
    }).then((unlisten) => (gone ? unlisten() : (stop = unlisten)));
    reload();
    invoke<string[]>("start_problems").then(setProblems);
    return () => {
      gone = true;
      stop?.();
    };
  }, [reload]);
  return { units, problems, latest, reload };
}

export function App() {
  const { units, problems, latest, reload } = useUnits();
  const [view, setView] = useState<"main" | "units">("main");
  const [tested, setTested] = useState<Map<number, Tested>>(new Map());
  const w = words(lang);
  // Only one unit is shown: there is no approved screen for several (issue #12).
  const unit = units?.[0];
  const update = unit ? latest.get(unit.id) : undefined;
  return (
    <main className="flex h-full min-h-[700px] min-w-[1100px] flex-col px-7 pt-[18px] pb-[24px]">
      <header className="flex h-[44px] items-center justify-between">
        <div className="flex items-center gap-3">
          <img src={symbol} alt="" width={26} height={26} />
          <h1 className="m-0 text-[15px] font-semibold leading-none">Liveperch</h1>
        </div>
        {view === "main" && update && <Clock snap={update.snapshot} />}
      </header>
      {view === "units" ? (
        <Units
          lang={lang}
          tested={tested}
          setTested={setTested}
          problems={problems}
          onBack={() => {
            reload();
            setView("main");
          }}
        />
      ) : (
        <>
          {units === null ? null : unit && update ? (
            <Watching unit={unit} snap={update.snapshot} recordProblem={update.record_problem} />
          ) : (
            <Empty problems={problems} registered={units.length > 0} />
          )}
          <footer className="mt-auto flex h-[44px] items-center justify-between">
            <p className="m-0 text-[14px] text-mute">{w.onlyReads}</p>
            <button
              type="button"
              className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised"
              onClick={() => setView("units")}
            >
              {unitsWords(lang).units}
            </button>
          </footer>
        </>
      )}
    </main>
  );
}

/** Top right: the unit's word and how long it has streamed, or how long it has not been read. */
function Clock({ snap }: { snap: Snapshot }) {
  const w = words(lang);
  const s = snap.situation;
  let label: string;
  let big: string | null = null;
  if (s.kind === "never_read") label = w.notRead;
  else if (s.kind === "not_read") {
    label = w.notReadFor;
    big = hms(s.for_ms / 1000);
  } else {
    label = snap.status ?? "";
    big = snap.numbers?.duration != null ? hms(snap.numbers.duration) : null;
  }
  return (
    <div className="flex items-baseline gap-[10px]">
      <span className="text-[14px] text-mute">{label}</span>
      {big && <span className="font-numbers text-[34px] leading-none font-semibold tabular-nums">{big}</span>}
    </div>
  );
}

function Watching({ unit, snap, recordProblem }: { unit: UnitShown; snap: Snapshot; recordProblem: string | null }) {
  const w = words(lang);
  const t = top(lang, snap);
  const read = snap.numbers !== null;
  const cache = snap.numbers?.cache ?? null;
  const cacheColour = snap.road.tone === "plain" ? "var(--color-ink)" : toneColour[snap.road.tone];
  return (
    <>
      <section className="mt-[28px]">
        <h2 className="m-0 truncate text-[28px] font-semibold leading-[36px]" style={{ color: t.tone === "ink" ? "var(--color-ink)" : toneColour[t.tone] }}>
          {t.head}
        </h2>
        <p className="m-0 mt-[4px] truncate text-[14px] leading-[20px] text-mute">{t.sub}</p>
        {recordProblem && <p className="m-0 mt-[2px] truncate text-[14px] leading-[20px] text-amber">{w.recordProblem + recordProblem}</p>}
      </section>
      <div className="mt-[17px]">
        <Road
          road={snap.road}
          product={snap.product_name ?? w.noProduct}
          who={who(lang, unit.name, unit.address)}
          cacheLabel={w.cache}
          cache={cache}
          destination={unit.destination_note || w.noNote}
          destinationSub={t.dest}
        />
      </div>
      <section className="mt-[35px] flex">
        <div className="relative w-[168px] shrink-0">
          <Number label={w.bitrate} sub={read ? w.bitrateSub : w.notRead} value={read ? Math.round(snap.numbers!.bitrate / 1000).toLocaleString("en-US") : null} unit="kbps" top={58} colour="var(--color-ink)" />
          <Number
            label={w.cache}
            sub={!read ? w.notRead : cache === null ? w.notReturned : w.cacheSub}
            value={cache === null ? null : String(cache)}
            unit="%"
            top={218}
            colour={cacheColour}
          />
        </div>
        <div className="min-w-0 flex-1">
          <Graph graph={snap.graph} notRead={w.notRead} />
        </div>
      </section>
      <p className="m-0 mt-[12px] ml-[168px] whitespace-pre-line text-[13px] leading-[20px] text-mute">{w.note}</p>
    </>
  );
}

function Number({ label, sub, value, unit, top, colour }: { label: string; sub: string; value: string | null; unit: string; top: number; colour: string }) {
  return (
    <div className="absolute left-0" style={{ top }}>
      <p className="m-0 text-[14px] leading-[20px] font-semibold">{label}</p>
      <p className="m-0 mt-[2px] flex items-baseline gap-[6px] leading-[38px]">
        <span className="font-numbers text-[30px] font-medium tabular-nums" style={{ color: value === null ? "var(--color-faint)" : colour }}>
          {value ?? "—"}
        </span>
        {value !== null && <span className="text-[13px] text-mute">{unit}</span>}
      </p>
      <p className="m-0 text-[13px] leading-[18px] text-mute">{sub}</p>
    </div>
  );
}

/** No unit to show yet. Units are registered on the units screen (Units.tsx). */
function Empty({ problems, registered }: { problems: string[]; registered: boolean }) {
  const w = words(lang);
  return (
    <section className="mt-[28px]">
      {!registered && <h2 className="m-0 text-[28px] font-semibold leading-[36px]">{w.noUnits}</h2>}
      {problems.map((p) => (
        <p key={p} className="m-0 mt-[4px] text-[14px] leading-[20px] text-amber">
          {p}
        </p>
      ))}
    </section>
  );
}

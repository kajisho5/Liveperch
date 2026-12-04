// The main window (issue #12; approved mock-ups docs/design/screens/P1-P4, and the "not read"
// screens approved on 2026-12-04). It gets everything from the app and decides nothing: the
// road, the top sentence's subject and every number come from the core (crates/core/src/screen.rs).
//
// The Units button opens the units screen (issue #13, Units.tsx), the Notices button the notices
// screen (issue #14, Notices.tsx). "I have seen this" (issue #14) tells the core; when to play a
// sound is the core's, sent as the event "chime" only while the person has the sound on.
// The Record button opens the record screen (issue #15, Record.tsx), the About button the
// "About" screen with the licences (issue #18, About.tsx), the Self-check button the self-check
// screen (issue #19, Check.tsx). Liveperch's notice about itself sits in the top bar, only while
// no unit is streaming or unread (docs/design.ja.md 14.9).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import symbol from "../assets/logo/symbol-white.svg";
import { About } from "./About";
import { aboutWords } from "./aboutText";
import { Check, missingFaces } from "./Check";
import { Update } from "./Update";
import { updateWords } from "./updateText";
import { checkWords, when } from "./checkText";
import { Graph } from "./parts/Graph";
import { MarkShape, toneColour } from "./parts/Marks";
import { Road } from "./parts/Road";
import { hms, langOfThisPc, top, who, words, type Lang } from "./text";
import { Notices } from "./Notices";
import { Record } from "./Record";
import { recordWords } from "./recordText";
import { noticesWords } from "./noticesText";
import { chime, wakeSoundOnClick } from "./sound";
import type { CheckShown, Level, Snapshot, UnitShown, UnitsShown, UnitUpdate, UpdateShown } from "./types";
import { Units, type Tested } from "./Units";
import { unitsWords } from "./unitsText";

const lang: Lang = langOfThisPc();
document.documentElement.lang = lang;
wakeSoundOnClick();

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

/** The self-check made at the start, and the typefaces the window could not load. */
function useSelfCheck() {
  const [shown, setShown] = useState<CheckShown | null>(null);
  const [faces, setFaces] = useState<string[]>([]);
  const reload = useCallback(() => {
    invoke<CheckShown>("self_check")
      .then(setShown)
      .catch(() => setShown(null));
  }, []);
  useEffect(() => {
    reload();
    void missingFaces().then(setFaces);
  }, [reload]);
  return { shown, faces, reload };
}

/** What Liveperch knows about new versions (issue #19), as the app sends it. */
function useUpdates() {
  const [shown, setShown] = useState<UpdateShown | null>(null);
  useEffect(() => {
    const load = () => {
      invoke<UpdateShown>("update_shown")
        .then(setShown)
        .catch(() => setShown(null));
    };
    load();
    const off = listen("update-changed", load);
    return () => {
      void off.then((f) => f());
    };
  }, []);
  return { shown, setShown };
}

/** Plays what the app sends. True while a sound could not play because the system held it back. */
function useChime() {
  const [held, setHeld] = useState(false);
  useEffect(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    listen<Level>("chime", (event) => setHeld(!chime(event.payload))).then((unlisten) => (gone ? unlisten() : (stop = unlisten)));
    // A click lets the sound go (sound.ts), so the next one plays.
    const clicked = () => setHeld(false);
    window.addEventListener("pointerdown", clicked);
    return () => {
      gone = true;
      stop?.();
      window.removeEventListener("pointerdown", clicked);
    };
  }, []);
  return held;
}

export function App() {
  const { units, problems, latest, reload } = useUnits();
  const soundHeld = useChime();
  const self = useSelfCheck();
  const updates = useUpdates();
  const [view, setView] = useState<"main" | "units" | "notices" | "record" | "about" | "check" | "update">("main");
  const [tested, setTested] = useState<Map<number, Tested>>(new Map());
  const w = words(lang);
  // Only one unit is shown: there is no approved screen for several (issue #12).
  const unit = units?.[0];
  const update = unit ? latest.get(unit.id) : undefined;
  // Liveperch's notice about itself waits while any unit is streaming or not read (14.3).
  const quiet = units !== null && units.every((u) => latest.get(u.id)?.snapshot.read_idle === true);
  // One line beside the name at most: Liveperch's notice about itself first, then new versions.
  const own = self.shown && ownNoticeText(self.shown, self.faces);
  return (
    <main className="flex h-full min-h-[700px] min-w-[1100px] flex-col px-7 pt-[18px] pb-[24px]">
      <header className="flex h-[44px] items-center justify-between">
        <div className="flex items-center gap-3">
          <img src={symbol} alt="" width={26} height={26} />
          <h1 className="m-0 text-[15px] font-semibold leading-none">Liveperch</h1>
          {view === "main" && quiet && own && <OwnNotice text={own} onOpen={() => setView("check")} />}
          {view === "main" && quiet && !own && updates.shown && <UpdateLine shown={updates.shown} onOpen={() => setView("update")} />}
        </div>
        {view === "main" && update && (
          <div className="flex items-center gap-[18px]">
            <Clock snap={update.snapshot} />
            {update.snapshot.unacknowledged && (
              <button
                type="button"
                className="h-[44px] rounded-full bg-ink px-[18px] text-[14px] font-semibold text-panel hover:bg-mute"
                onClick={() => void invoke("acknowledge", { id: update.id })}
              >
                {noticesWords(lang).seen}
              </button>
            )}
          </div>
        )}
      </header>
      {view === "record" && unit ? (
        <Record lang={lang} unitId={unit.id} now={update && <Clock snap={update.snapshot} />} onBack={() => setView("main")} />
      ) : view === "about" ? (
        <About lang={lang} onUpdates={() => setView("update")} onBack={() => setView("main")} />
      ) : view === "update" && updates.shown ? (
        <Update lang={lang} shown={updates.shown} onShown={updates.setShown} onBack={() => setView("main")} />
      ) : view === "check" && self.shown ? (
        <Check
          lang={lang}
          shown={self.shown}
          faces={self.faces}
          onBack={() => {
            self.reload();
            setView("main");
          }}
        />
      ) : view === "notices" ? (
        <Notices lang={lang} onBack={() => setView("main")} />
      ) : view === "units" ? (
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
            <Watching unit={unit} snap={update.snapshot} recordProblem={update.record_problem} soundHeld={soundHeld} />
          ) : (
            <Empty problems={problems} registered={units.length > 0} />
          )}
          <footer className="mt-auto flex h-[44px] items-center justify-between">
            <p className="m-0 text-[14px] text-mute">{w.onlyReads}</p>
            <div className="flex gap-[10px]">
              <button
                type="button"
                className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised"
                onClick={() => setView("units")}
              >
                {unitsWords(lang).units}
              </button>
              {unit && (
                <button
                  type="button"
                  className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised"
                  onClick={() => setView("record")}
                >
                  {recordWords(lang).record}
                </button>
              )}
              <button
                type="button"
                className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised"
                onClick={() => setView("notices")}
              >
                {noticesWords(lang).notices}
              </button>
              <button
                type="button"
                className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink enabled:hover:bg-raised disabled:text-faint"
                disabled={self.shown === null}
                onClick={() => setView("check")}
              >
                {checkWords(lang).open}
              </button>
              <button
                type="button"
                className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised"
                onClick={() => setView("about")}
              >
                {aboutWords(lang).about}
              </button>
            </div>
          </footer>
        </>
      )}
    </main>
  );
}

/** Liveperch's notice about itself, beside the name: it stopped unexpectedly since the person
 * last looked, or the self-check found something. Amber "look at this" only, never red: red is
 * kept for the stream. */
function ownNoticeText(shown: CheckShown, faces: string[]): string | null {
  const w = checkWords(lang);
  const troubles = shown.check_troubles + (faces.length > 0 ? 1 : 0);
  const newest = shown.crashes.records[0];
  return shown.crashes.unseen > 0 && newest ? w.lastTime(when(newest.at, lang)) : troubles > 0 ? w.look(troubles) : null;
}

function OwnNotice({ text, onOpen }: { text: string; onOpen: () => void }) {
  const w = checkWords(lang);
  return (
    <div className="ml-[22px] flex items-center gap-[10px]">
      <svg width={20} height={20} className="shrink-0" aria-hidden>
        <MarkShape mark="look_at_this" cx={10} cy={10} r={10} />
      </svg>
      <p className="m-0 text-[14px] leading-[20px]">{text}</p>
      <button type="button" className="ml-[4px] h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised" onClick={onOpen}>
        {w.open}
      </button>
    </div>
  );
}

/** New versions, beside the name (issue #19; 14.11): a newer version, or the person has not
 * chosen yet whether Liveperch may ask. No colour and no mark: a new version is not a fault. */
function UpdateLine({ shown, onOpen }: { shown: UpdateShown; onOpen: () => void }) {
  const w = updateWords(lang);
  const o = shown.outcome;
  const text = o.kind === "newer" ? w.lineNewer(o.release.version) : shown.consent === "not_asked" ? w.lineAsk : null;
  if (text === null) return null;
  return (
    <div className="ml-[22px] flex items-center gap-[10px]">
      <p className="m-0 text-[14px] leading-[20px]">{text}</p>
      <button type="button" className="ml-[4px] h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised" onClick={onOpen}>
        {o.kind === "newer" ? w.see : w.open}
      </button>
    </div>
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

function Watching({ unit, snap, recordProblem, soundHeld }: { unit: UnitShown; snap: Snapshot; recordProblem: string | null; soundHeld: boolean }) {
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
        {soundHeld && <p className="m-0 mt-[2px] truncate text-[14px] leading-[20px] text-amber">{noticesWords(lang).heldOnMain}</p>}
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

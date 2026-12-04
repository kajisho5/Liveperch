// The units screen (issue #13; approved mock-up docs/design/screens/P5-Units.png): register up
// to the core's limit of units by IP address, and "Test" whether each can be read.
//
// Every judgement comes from the app: whether an address is accepted (core unit.rs), whether
// another unit fits, and how far a test got (core trial.rs). The screen keeps only what is being
// typed. The name and the note save as they are typed; the address saves when Enter is pressed
// or its box is left, so a half-typed address is never read.
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { MarkShape } from "./parts/Marks";
import type { Lang } from "./text";
import type { Refused, Trial, UnitShown, UnitsShown } from "./types";
import { listLine, refusedText, steps, stillReading, testedAgo, unitsWords } from "./unitsText";

export interface Tested {
  trial: Trial;
  /** When the test ended, on this PC's clock. */
  at: number;
}

/** What the boxes hold for the unit on the right. */
interface Typed {
  name: string;
  address: string;
  note: string;
}

const NEW = "new" as const;
type Selected = number | typeof NEW;

export function Units({
  lang,
  tested,
  setTested,
  problems,
  onBack,
}: {
  lang: Lang;
  tested: Map<number, Tested>;
  setTested: (f: (m: Map<number, Tested>) => Map<number, Tested>) => void;
  problems: string[];
  onBack: () => void;
}) {
  const w = unitsWords(lang);
  const [shown, setShown] = useState<UnitsShown | null>(null);
  const [selected, setSelected] = useState<Selected>(NEW);
  const [typed, setTyped] = useState<Typed>({ name: "", address: "", note: "" });
  const [refused, setRefused] = useState<{ refused: Refused; typed: string } | null>(null);
  const [testing, setTesting] = useState<number | null>(null);
  const [now, setNow] = useState(() => Date.now());

  const reload = useCallback(async () => {
    const s = await invoke<UnitsShown>("units");
    setShown(s);
    return s;
  }, []);

  const select = useCallback((id: Selected, list: UnitShown[]) => {
    const unit = list.find((u) => u.id === id);
    setSelected(unit ? unit.id : NEW);
    setTyped(unit ? { name: unit.name, address: unit.address, note: unit.destination_note } : { name: "", address: "", note: "" });
    setRefused(null);
  }, []);

  useEffect(() => {
    reload().then((s) => select(s.units[0]?.id ?? NEW, s.units));
  }, [reload, select]);

  // "Tested 12 seconds ago" moves on by itself.
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);

  const test = useCallback(
    async (id: number) => {
      setTesting(id);
      try {
        const trial = await invoke<Trial>("test_unit", { id });
        setTested((m) => new Map(m).set(id, { trial, at: Date.now() }));
      } catch (e) {
        setRefused({ refused: e as Refused, typed: "" });
      } finally {
        setTesting(null);
      }
    },
    [setTested],
  );

  if (shown === null) return null;
  const unit = shown.units.find((u) => u.id === selected) ?? null;
  const locked = !shown.can_change;

  /** Saves the name and the note of a saved unit as they are typed. */
  const saveText = async (next: Typed) => {
    setTyped(next);
    if (unit === null) return;
    try {
      await invoke("change_unit", { id: unit.id, name: next.name, addressText: unit.address, destinationNote: next.note });
      await reload();
    } catch (e) {
      setRefused({ refused: e as Refused, typed: next.address });
    }
  };

  /** Saves the address: registers a new unit, or changes a saved one, then tests it. */
  const saveAddress = async () => {
    if (locked) return;
    if (unit !== null && typed.address.trim() === unit.address) {
      setRefused(null);
      return;
    }
    // Nothing typed yet in a new unit: nothing to save, and nothing to refuse yet.
    if (unit === null && typed.address.trim() === "") return;
    try {
      let id: number;
      if (unit === null) {
        id = await invoke<number>("add_unit", { name: typed.name, addressText: typed.address, destinationNote: typed.note });
      } else {
        await invoke("change_unit", { id: unit.id, name: typed.name, addressText: typed.address, destinationNote: typed.note });
        id = unit.id;
        setTested((m) => {
          const next = new Map(m);
          next.delete(id);
          return next;
        });
      }
      const s = await reload();
      select(id, s.units);
      await test(id);
    } catch (e) {
      setRefused({ refused: e as Refused, typed: typed.address });
    }
  };

  const remove = async () => {
    if (unit === null) return;
    try {
      await invoke("remove_unit", { id: unit.id });
      setTested((m) => {
        const next = new Map(m);
        next.delete(unit.id);
        return next;
      });
      const s = await reload();
      select(s.units[0]?.id ?? NEW, s.units);
    } catch (e) {
      setRefused({ refused: e as Refused, typed: typed.address });
    }
  };

  const result = unit ? tested.get(unit.id) ?? null : null;
  const isTesting = unit !== null && testing === unit.id;
  const heading = typed.name.trim() || unit?.address || w.newUnit;
  const addressEdited = unit !== null ? typed.address.trim() !== unit.address : typed.address.trim() !== "";
  const list: { id: Selected; name: string; line: string }[] = shown.units.map((u) => ({
    id: u.id,
    name: u.name.trim() || u.address,
    line: listLine(lang, u.address, tested.get(u.id)?.trial ?? null),
  }));
  if (unit === null && !locked) list.push({ id: NEW, name: typed.name.trim() || w.newUnit, line: w.notSavedYet });

  return (
    <div className="relative mt-[34px] flex min-h-0 flex-1">
      <aside className="relative flex w-[372px] shrink-0 flex-col pt-[23px]">
        <UnitList items={list} selected={selected} onSelect={(id) => select(id, shown.units)} />
        <div className="mt-[17px] flex flex-col items-start gap-[10px]">
          <button
            type="button"
            className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink enabled:hover:bg-raised disabled:text-faint"
            disabled={shown.full || locked || unit === null}
            onClick={() => select(NEW, shown.units)}
          >
            {w.addUnit}
          </button>
          {shown.full && !locked && <p className="m-0 max-w-[300px] text-[13px] leading-[20px] text-mute">{w.full(shown.max)}</p>}
        </div>
        <p className="m-0 mt-auto max-w-[322px] text-[13px] leading-[20px] text-mute">{w.talksOnly}</p>
      </aside>

      <section className="flex min-w-0 flex-1 flex-col">
        <div className="flex items-baseline justify-between gap-4">
          <h2 className="m-0 truncate text-[26px] leading-[34px] font-semibold">{heading}</h2>
          {!locked && <p className="m-0 shrink-0 text-[13px] text-mute">{unit ? w.savesAsYouType : w.savedWithAddress}</p>}
        </div>

        {locked && (
          <div className="mt-[12px]">
            {[...problems, refusedText(lang, { kind: "file_not_read" }, "", shown.max)].map((p) => (
              <p key={p} className="m-0 text-[14px] leading-[22px] text-amber">
                {p}
              </p>
            ))}
          </div>
        )}

        <div className="mt-[22px] grid grid-cols-3 gap-[20px]">
          <Field label={w.name} value={typed.name} disabled={locked} onChange={(name) => saveText({ ...typed, name })} />
          <Field
            label={w.address}
            value={typed.address}
            disabled={locked}
            warn={refused !== null && refused.refused.kind === "address"}
            onChange={(address) => {
              setTyped({ ...typed, address });
              setRefused(null);
            }}
            onCommit={saveAddress}
          />
          <Field label={w.note} value={typed.note} disabled={locked} onChange={(note) => saveText({ ...typed, note })} />
        </div>
        <div className="min-h-[22px] pt-[6px]">
          {refused ? (
            <p className="m-0 text-[13px] leading-[20px] text-amber">
              {refusedText(lang, refused.refused, refused.typed, shown.max)}
              {unit && refused.refused.kind !== "gone" && <span className="text-mute"> {stillReading(lang, unit.address)}</span>}
            </p>
          ) : (
            addressEdited && <p className="m-0 text-[13px] leading-[20px] text-mute">{w.addressSavesOnLeave}</p>
          )}
        </div>

        {/* A new unit is tested once its address is accepted and saved. */}
        {unit !== null && <Result lang={lang} address={unit.address} result={isTesting ? null : result} testing={isTesting} />}

        <div className="mt-auto flex h-[44px] items-center justify-between gap-4">
          <p className="m-0 text-[14px] text-mute">
            {unit === null ? "" : isTesting ? "" : result ? testedAgo(lang, now - result.at) : w.notTested}
          </p>
          <div className="flex gap-[12px]">
            {!locked && unit !== null && (
              <button
                type="button"
                className="h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-red hover:bg-raised"
                onClick={remove}
              >
                {w.remove}
              </button>
            )}
            {unit !== null && (
              <button
                type="button"
                className="h-[44px] rounded-full bg-ink px-[18px] text-[14px] font-semibold text-panel enabled:hover:opacity-90 disabled:opacity-50"
                disabled={isTesting}
                onClick={() => test(unit.id)}
              >
                {result ? w.testAgain : w.test}
              </button>
            )}
          </div>
        </div>
      </section>

      <button
        type="button"
        className="absolute top-[-80px] right-0 h-[44px] rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised"
        onClick={onBack}
      >
        {w.back}
      </button>
    </div>
  );
}

/** The units, one under the other, joined by a line. The chosen one is joined to the right. */
function UnitList({ items, selected, onSelect }: { items: { id: Selected; name: string; line: string }[]; selected: Selected; onSelect: (id: Selected) => void }) {
  const STEP = 64;
  return (
    <div className="relative" style={{ height: items.length * STEP - 12 }}>
      <svg className="pointer-events-none absolute top-0 left-0" width={372} height={items.length * STEP} aria-hidden>
        {items.length > 1 && <line x1={13} y1={22} x2={13} y2={22 + (items.length - 1) * STEP} stroke="var(--color-faint)" strokeWidth={2} />}
        {items.map((item, i) => {
          const y = 22 + i * STEP;
          const on = item.id === selected;
          return (
            <g key={item.id}>
              <circle cx={13} cy={y} r={7} fill={on ? "var(--color-ink)" : "var(--color-panel)"} stroke={on ? "var(--color-ink)" : "var(--color-mute)"} strokeWidth={2} />
              {on && <line x1={250} y1={y} x2={356} y2={y} stroke="var(--color-ink)" strokeWidth={3} />}
            </g>
          );
        })}
      </svg>
      {items.map((item, i) => {
        const on = item.id === selected;
        return (
          <button
            key={item.id}
            type="button"
            className="absolute left-0 block w-[244px] cursor-pointer pl-[38px] text-left"
            style={{ top: i * STEP }}
            aria-current={on}
            onClick={() => onSelect(item.id)}
          >
            <span className={`block truncate text-[17px] leading-[24px] font-semibold ${on ? "text-ink" : "text-mute"}`}>{item.name}</span>
            <span className="block truncate text-[13px] leading-[20px] text-mute">{item.line}</span>
          </button>
        );
      })}
    </div>
  );
}

function Field({
  label,
  value,
  disabled,
  warn = false,
  onChange,
  onCommit,
}: {
  label: string;
  value: string;
  disabled: boolean;
  warn?: boolean;
  onChange: (v: string) => void;
  onCommit?: () => void;
}) {
  return (
    <label className="block min-w-0">
      <span className="block text-[13px] leading-[18px] text-mute">{label}</span>
      <input
        className={`mt-[5px] h-[44px] w-full rounded-[4px] border bg-well px-[12px] text-[15px] text-ink outline-none focus:border-mute disabled:text-mute ${warn ? "border-amber" : "border-edge"}`}
        value={value}
        disabled={disabled}
        spellCheck={false}
        autoComplete="off"
        onChange={(e) => onChange(e.target.value)}
        onBlur={onCommit}
        onKeyDown={(e) => {
          if (e.key === "Enter") onCommit?.();
        }}
      />
    </label>
  );
}

function Result({ lang, address, result, testing }: { lang: Lang; address: string; result: Tested | null; testing: boolean }) {
  const w = unitsWords(lang);
  const shown = steps(lang, address, result?.trial ?? null);
  const head = testing ? w.testing : result ? (result.trial.can_read ? w.canRead : w.cannotRead) : null;
  const headColour = testing ? "text-mute" : result?.trial.can_read ? "text-ink" : "text-amber";
  return (
    <div className="mt-[9px]">
      <h3 className={`m-0 h-[28px] text-[20px] leading-[28px] font-semibold ${headColour}`}>{head}</h3>
      <ol className="m-0 mt-[16px] list-none p-0">
        {shown.map((s, i) => (
          <li key={i} className="relative flex gap-[14px] pb-[16px]">
            {i < shown.length - 1 && <span className="absolute top-[26px] bottom-0 left-[12px] w-[2px] bg-ink" aria-hidden />}
            <svg width={26} height={26} className="shrink-0" aria-hidden>
              <MarkShape mark={s.mark} cx={13} cy={13} r={13} />
            </svg>
            <div className="min-w-0 max-w-[640px]">
              <p className={`m-0 text-[17px] leading-[24px] font-semibold ${s.quiet ? "text-mute" : "text-ink"}`}>{s.title}</p>
              {s.lines.map((line, j) => (
                <p key={j} className={`m-0 text-[14px] leading-[22px] text-mute ${j > 0 ? "mt-[8px]" : "mt-[2px]"}`}>
                  {line}
                </p>
              ))}
            </div>
          </li>
        ))}
      </ol>
    </div>
  );
}

// The notices screen (issue #14; approved mock-up docs/design/screens/P10-Notices.png, option B
// of 2026-12-04): the sound and the tray mark, both off until the person turns them on, on one
// line from top to bottom. Liveperch never shows the system's notifications.
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { MarkShape } from "./parts/Marks";
import { chime } from "./sound";
import type { Lang } from "./text";
import type { Level, Refused, Settings } from "./types";
import { noticesWords } from "./noticesText";
import plain from "../src-tauri/icons/tray/plain-white.png";
import lookAtThis from "../src-tauri/icons/tray/look_at_this-white.png";
import stopped from "../src-tauri/icons/tray/stopped-white.png";
import notYet from "../src-tauri/icons/tray/not_yet-white.png";

export function Notices({ lang, onBack }: { lang: Lang; onBack: () => void }) {
  const w = noticesWords(lang);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [held, setHeld] = useState(false);

  useEffect(() => {
    invoke<Settings>("settings").then(setSettings);
  }, []);
  // The tones are the same whether the setting is on or off: "Play" is how to hear them first.

  if (settings === null) return null;

  const change = async (next: Settings) => {
    try {
      await invoke("set_settings", { next });
      setSettings(next);
      setProblem(null);
    } catch (e) {
      // set_settings refuses with not_saved (nothing changed) or tray_not_shown (saved, but the
      // system did not take the mark; src-tauri/src/main.rs).
      const r = e as Refused;
      if (r.kind === "tray_not_shown") setSettings(next);
      setProblem(r.kind === "not_saved" ? w.notSaved(r.detail) : r.kind === "tray_not_shown" ? w.trayNotShown(r.detail) : r.kind);
    }
  };

  const play = (level: Level) => setHeld(!chime(level));

  return (
    <div className="relative mt-[34px] flex min-h-0 flex-1 flex-col">
      <div className="flex items-baseline justify-between">
        <h2 className="m-0 text-[26px] leading-[34px] font-semibold">{w.notices}</h2>
        {/* In the place of "Changes save as you go", so the screen does not move. */}
        {problem ? <p className="m-0 ml-6 truncate text-[13px] text-amber">{problem}</p> : <p className="m-0 text-[13px] text-mute">{w.saved}</p>}
      </div>

      <div className="relative mt-[30px] h-[400px] w-[798px]">
        {/* The line joining the two settings. */}
        <svg className="pointer-events-none absolute top-0 left-0" width={30} height={300} aria-hidden>
          <line x1={13} y1={13} x2={13} y2={264} stroke="var(--color-faint)" strokeWidth={2} />
          <circle cx={13} cy={13} r={7} fill={settings.sound ? "var(--color-ink)" : "var(--color-panel)"} stroke={settings.sound ? "var(--color-ink)" : "var(--color-mute)"} strokeWidth={2} />
          <circle cx={13} cy={264} r={7} fill={settings.tray ? "var(--color-ink)" : "var(--color-panel)"} stroke={settings.tray ? "var(--color-ink)" : "var(--color-mute)"} strokeWidth={2} />
        </svg>

        <section className="pl-[38px]">
          <Row title={w.sound} sub={w.soundSub} on={settings.sound} words={w} onChange={(sound) => change({ ...settings, sound })} />
          <p className="m-0 mt-[6px] text-[13px] leading-[20px] text-amber">{w.soundWarn}</p>
          {(
            [
              ["look_at_this", w.look, w.lookSound],
              ["right_now", w.now, w.nowSound],
            ] as const
          ).map(([level, title, sub]) => (
            <div key={level} className="mt-[18px] flex items-center gap-[14px]">
              <svg width={26} height={26} className="shrink-0" aria-hidden>
                <MarkShape mark={level === "look_at_this" ? "look_at_this" : "stopped"} cx={13} cy={13} r={13} />
              </svg>
              <div className="min-w-0 flex-1">
                <p className="m-0 text-[14px] leading-[22px] font-semibold">{title}</p>
                <p className="m-0 text-[13px] leading-[20px] text-mute">{sub}</p>
              </div>
              <button
                type="button"
                className="h-[44px] shrink-0 rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink hover:bg-raised"
                onClick={() => play(level)}
              >
                {w.play}
              </button>
            </div>
          ))}
          {held && <p className="m-0 mt-[10px] text-[13px] text-amber">{w.held}</p>}
        </section>

        {/* At the mock-up's place, whether or not the sound note below "Play" is shown. */}
        <section className="absolute top-[250px] right-0 left-0 pl-[38px]">
          <Row title={w.tray} sub={w.traySub} on={settings.tray} words={w} onChange={(tray) => change({ ...settings, tray })} />
          <div className="mt-[18px] flex gap-[28px]">
            {[plain, lookAtThis, stopped, notYet].map((src, i) => (
              <div key={src} className="flex flex-col items-center gap-[8px]">
                <div className="flex h-[44px] w-[44px] items-center justify-center rounded-[6px] bg-well">
                  <img src={src} width={32} height={32} alt="" />
                </div>
                <span className="text-[13px] leading-[20px] text-mute">{w.trayStates[i]}</span>
              </div>
            ))}
          </div>
        </section>
      </div>

      <p className="m-0 mt-[130px] w-[798px] pl-[38px] text-[13px] leading-[20px] text-mute">{w.never}</p>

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

function Row({
  title,
  sub,
  on,
  words,
  onChange,
}: {
  title: string;
  sub: string;
  on: boolean;
  words: ReturnType<typeof noticesWords>;
  onChange: (on: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-6">
      <div className="min-w-0">
        <p className="m-0 text-[17px] leading-[24px] font-semibold">{title}</p>
        <p className="m-0 mt-[2px] text-[14px] leading-[22px] text-mute">{sub}</p>
      </div>
      <div role="radiogroup" aria-label={title} className="flex h-[44px] shrink-0 rounded-full border border-edge p-[3px]">
        {[false, true].map((value) => (
          <button
            key={String(value)}
            type="button"
            role="radio"
            aria-checked={on === value}
            className={`rounded-full px-[18px] text-[14px] font-semibold ${on === value ? "bg-raised text-ink shadow-[inset_0_0_0_1px_var(--color-faint)]" : "text-mute hover:text-ink"}`}
            onClick={() => on !== value && onChange(value)}
          >
            {value ? words.on : words.off}
          </button>
        ))}
      </div>
    </div>
  );
}

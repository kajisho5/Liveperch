// The self-check screen (issue #19; docs/design.ja.md 14.9; Livecanary's mock-ups U12 and U13 in
// Liveperch's wide window). On the left, what was checked at the start, on one line from top to
// bottom; on the right, the records of Liveperch stopping unexpectedly, and "Write to a file".
// Nothing is sent anywhere: the file goes only where the person picks in the "Save" window.
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { checkWords, when } from "./checkText";
import { MarkShape } from "./parts/Marks";
import type { Lang } from "./text";
import type { CheckShown, Mark, Refused } from "./types";

/** The typefaces inside the app (src/index.css), with a letter each one has. */
const FACES: [string, number, string][] = [
  ["IBM Plex Sans", 400, "A"],
  ["IBM Plex Sans", 500, "A"],
  ["IBM Plex Sans", 600, "A"],
  ["IBM Plex Sans Condensed", 500, "0"],
  ["IBM Plex Sans Condensed", 600, "0"],
  ["IBM Plex Sans JP", 400, "あ"],
  ["IBM Plex Sans JP", 500, "あ"],
  ["IBM Plex Sans JP", 600, "あ"],
];
export const FACE_COUNT = FACES.length;

/** The typefaces that could not be loaded, as "IBM Plex Sans JP 600". Checked in the window,
 * where they are used. Nothing is fetched to make up for a missing one. */
export async function missingFaces(): Promise<string[]> {
  const missing: string[] = [];
  for (const [family, weight, letter] of FACES) {
    const spec = `${weight} 16px "${family}"`;
    try {
      const loaded = await document.fonts.load(spec, letter);
      if (loaded.length === 0 || !document.fonts.check(spec, letter)) missing.push(`${family} ${weight}`);
    } catch {
      missing.push(`${family} ${weight}`);
    }
  }
  return missing;
}

export function Check({ lang, shown, faces, onBack }: { lang: Lang; shown: CheckShown; faces: string[]; onBack: () => void }) {
  const w = checkWords(lang);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);
  const { check, crashes } = shown;

  // Opening this screen is seeing the records: the line on the main screen goes.
  useEffect(() => {
    void invoke("crashes_seen").catch(() => undefined);
  }, []);

  const rows: { title: string; text: string; mark: Mark }[] = [
    { title: w.fonts, text: faces.length === 0 ? w.fontsOk(FACE_COUNT) : w.fontsMissing(faces), mark: faces.length === 0 ? "normal" : "look_at_this" },
    { title: w.units, text: w.file("units", check.units), mark: trouble(check.units.kind) ? "look_at_this" : "normal" },
    { title: w.settings, text: w.file("settings", check.settings), mark: trouble(check.settings.kind) ? "look_at_this" : "normal" },
    {
      title: w.records,
      text: [w.folder(check.records), check.old_records_problem && w.oldRecords(check.old_records_problem)].filter(Boolean).join(" "),
      mark: check.records.kind === "writable" && check.old_records_problem === null ? "normal" : "look_at_this",
    },
  ];

  const write = async () => {
    try {
      const path = await invoke<string | null>("save_check_report", {
        lang,
        offsetMinutes: -new Date().getTimezoneOffset(),
        fontsMissing: faces,
      });
      setResult(path === null ? null : { ok: true, text: w.written(path) });
    } catch (e) {
      // From save_check_report only "not_checked" and "not_saved" come back (src-tauri/src/main.rs).
      const r = e as Refused;
      setResult({ ok: false, text: r.kind === "not_checked" ? w.notChecked : w.notWritten("detail" in r ? r.detail : String(e)) });
    }
  };

  const shownRecords = crashes.records.slice(0, 3);
  return (
    <div className="relative mt-[34px] flex min-h-0 flex-1 flex-col">
      <h2 className="m-0 text-[26px] leading-[34px] font-semibold">{w.check}</h2>
      <p className="m-0 mt-[4px] text-[14px] leading-[22px] text-mute">{w.checkedAt(when(check.checked_at, lang))}</p>

      <div className="mt-[30px] flex gap-[56px]">
        <ol className="m-0 w-[520px] shrink-0 list-none p-0">
          {rows.map((row, i) => (
            <li key={row.title} className="relative flex gap-[14px] pb-[22px]">
              {/* The line joining the rows, behind the marks. */}
              {i < rows.length - 1 && <span className="absolute top-[26px] bottom-0 left-[12px] w-[2px] bg-ink" aria-hidden />}
              <svg width={26} height={26} className="relative shrink-0" aria-hidden>
                <MarkShape mark={row.mark} cx={13} cy={13} r={13} />
              </svg>
              <div className="min-w-0">
                <p className="m-0 text-[17px] leading-[24px] font-semibold">{row.title}</p>
                <p className="m-0 mt-[2px] text-[14px] leading-[22px] text-mute">{row.text}</p>
              </div>
            </li>
          ))}
        </ol>

        <section className="min-w-0 flex-1">
          <p className="m-0 text-[17px] leading-[24px] font-semibold">{w.crashes}</p>
          <p className="m-0 mt-[2px] text-[14px] leading-[22px] text-mute">{w.crashesSub}</p>
          {crashes.records.length === 0 ? (
            <p className="m-0 mt-[18px] text-[14px] leading-[22px]">{w.none}</p>
          ) : (
            <ul className="m-0 mt-[14px] list-none p-0">
              {shownRecords.map((r) => (
                <li key={`${r.at}-${r.message}`} className="border-t border-edge py-[10px]">
                  <p className="m-0 text-[14px] leading-[22px] font-semibold">
                    {when(r.at, lang)}
                    <span className="ml-[10px] font-normal">{w.stopped}</span>
                  </p>
                  <p className="m-0 line-clamp-2 text-[13px] leading-[20px] break-all text-mute">{r.message}</p>
                  <p className="m-0 text-[13px] leading-[20px] text-mute">{w.version(r.app_version, r.os)}</p>
                </li>
              ))}
            </ul>
          )}
          {crashes.records.length > shownRecords.length && <p className="m-0 text-[13px] leading-[20px] text-mute">{w.more(crashes.records.length - shownRecords.length)}</p>}
          {crashes.unreadable > 0 && <p className="m-0 mt-[6px] text-[13px] leading-[20px] text-mute">{w.unreadable(crashes.unreadable)}</p>}

          <p className="m-0 mt-[18px] text-[13px] leading-[20px] text-mute">{w.readFirst}</p>
          <div className="mt-[14px] flex items-center gap-[14px]">
            <button
              type="button"
              className="h-[44px] shrink-0 rounded-full bg-ink px-[18px] text-[14px] font-semibold text-panel hover:bg-mute"
              onClick={() => void write()}
            >
              {w.write}
            </button>
            {result && <p className={`m-0 min-w-0 truncate text-[13px] ${result.ok ? "text-mute" : "text-amber"}`}>{result.text}</p>}
          </div>
        </section>
      </div>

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

function trouble(kind: string): boolean {
  return kind !== "ok" && kind !== "missing";
}

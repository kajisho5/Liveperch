// The "About" screen (issue #18; approved mock-up docs/design/screens/P12-About.png, option A of
// 2026-12-04): Liveperch's version and licence, that it is not affiliated with Blackmagic
// Design, and the parts it is built with, each with its licence texts.
//
// The list is src-tauri/licenses/third-party.json, which tools/licenses/collect.py writes from
// the parts the app really ships (the automatic check fails when it is out of date). It is read
// only when this screen opens, so the main window does not carry it.
import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";
import { aboutWords, type Where } from "./aboutText";
import { updateWords } from "./updateText";
import type { Lang } from "./text";

type Part = {
  name: string;
  version: string;
  licence: string;
  source: string;
  where: Where;
  texts: { file: string; text: number }[];
};
type Licences = { parts: Part[]; texts: string[] };

export function About({ lang, onUpdates, onBack }: { lang: Lang; onUpdates: () => void; onBack: () => void }) {
  const w = aboutWords(lang);
  const [version, setVersion] = useState<string | null>(null);
  const [licences, setLicences] = useState<Licences | null>(null);
  const [chosen, setChosen] = useState(0);

  useEffect(() => {
    void getVersion().then(setVersion);
    void import("../src-tauri/licenses/third-party.json?raw").then((m) => setLicences(JSON.parse(m.default) as Licences));
  }, []);

  const part = licences?.parts[chosen];
  return (
    <div className="relative mt-[34px] flex min-h-0 flex-1 flex-col">
      <h2 className="m-0 text-[26px] leading-[34px] font-semibold">{w.title}</h2>
      <div className="mt-[18px] flex h-[22px] items-center gap-[14px]">
        <p className="m-0 text-[15px] leading-[22px] font-semibold">{version && w.version(version)}</p>
        {/* New versions (issue #19): the update screen. */}
        <button type="button" className="h-[32px] rounded-full border border-edge px-[14px] text-[13px] font-semibold text-ink hover:bg-raised" onClick={onUpdates}>
          {updateWords(lang).open}
        </button>
      </div>
      <p className="m-0 mt-[4px] text-[14px] leading-[22px]">{w.own}</p>
      <p className="m-0 mt-[6px] text-[13px] leading-[20px] text-mute">{w.unaffiliated}</p>
      <p className="m-0 mt-[6px] text-[12px] leading-[18px] text-mute">{w.file}</p>

      <h3 className="m-0 mt-[22px] mb-[10px] text-[15px] font-semibold">{licences && w.parts(licences.parts.length)}</h3>
      <div className="grid min-h-0 flex-1 grid-cols-[560px_1fr] gap-4">
        <div className="min-h-0 overflow-y-auto rounded-[8px] border border-edge">
          <table className="w-full border-collapse text-[13px]">
            <thead className="sticky top-0 bg-panel">
              <tr className="text-left text-mute">
                <th className="border-b border-edge px-3 py-2 font-normal whitespace-nowrap">{w.part}</th>
                <th className="border-b border-edge px-3 py-2 font-normal whitespace-nowrap">{w.partVersion}</th>
                <th className="border-b border-edge px-3 py-2 font-normal whitespace-nowrap">{w.licence}</th>
              </tr>
            </thead>
            <tbody>
              {licences?.parts.map((p, i) => (
                <tr
                  key={`${p.name} ${p.version}`}
                  className={`cursor-pointer ${i === chosen ? "bg-raised" : "hover:bg-raised"}`}
                  aria-selected={i === chosen}
                  tabIndex={0}
                  onClick={() => setChosen(i)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      setChosen(i);
                    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                      e.preventDefault();
                      const next = Math.min(Math.max(i + (e.key === "ArrowDown" ? 1 : -1), 0), licences.parts.length - 1);
                      setChosen(next);
                      (e.currentTarget.parentElement?.children[next] as HTMLElement | undefined)?.focus();
                    }
                  }}
                >
                  <td className="px-3 py-[5px] font-semibold whitespace-nowrap">{p.name}</td>
                  <td className="px-3 py-[5px] whitespace-nowrap">{p.version}</td>
                  <td className="px-3 py-[5px]">{p.licence}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {/* The chosen part's licence texts, as its authors wrote them. */}
        <div className="min-h-0 overflow-y-auto rounded-[8px] border border-edge bg-well px-4 py-[14px]">
          {part && licences && (
            <>
              <p className="m-0 text-[14px] font-semibold">
                {part.name} {part.version}
              </p>
              <p className="m-0 mt-[6px] text-[12px] leading-[18px] text-mute select-text">
                {w.in}: {w.where[part.where]} · {w.source}: {part.source} · {part.texts.map((t) => t.file).join(", ")}
              </p>
              {part.texts.map((t) => (
                <div key={t.file}>
                  {part.texts.length > 1 && <p className="m-0 mt-[14px] text-[12px] font-semibold text-mute">{t.file}</p>}
                  <pre className="m-0 mt-[10px] font-sans text-[12px] leading-[18px] whitespace-pre-wrap select-text">{licences.texts[t.text]}</pre>
                </div>
              ))}
            </>
          )}
        </div>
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

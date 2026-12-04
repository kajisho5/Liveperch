// The update screen (issue #19; docs/design.ja.md 14.11; mock-up docs/design/screens/P15-Update.png;
// as kajisho5/Livecanary's chapter 22, in Liveperch's wide window). On the left, whether
// Liveperch may ask GitHub, "Look now" and what GitHub gets; on the right, GitHub's last answer
// and, for a newer version, how to install it by hand. Liveperch downloads nothing.
import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import type { Lang } from "./text";
import type { Consent, Refused, UpdateShown } from "./types";
import { updateWords } from "./updateText";

export function Update({ lang, shown, onShown, onBack }: { lang: Lang; shown: UpdateShown; onShown: (s: UpdateShown) => void; onBack: () => void }) {
  const w = updateWords(lang);
  const [problem, setProblem] = useState<string | null>(null);

  const refused = (e: unknown) => {
    const r = e as Refused;
    setProblem(
      r.kind === "not_saved"
        ? w.notSaved(r.detail)
        : r.kind === "not_opened"
          ? w.notOpened(r.detail)
          : r.kind === "no_release"
            ? w.noRelease
            : r.kind === "not_now"
              ? w.why(r.why)
              : String(e),
    );
  };
  const choose = (consent: Consent) =>
    invoke<UpdateShown>("set_update_consent", { consent })
      .then((s) => {
        setProblem(null);
        onShown(s);
      })
      .catch(refused);
  const lookNow = () =>
    invoke<UpdateShown>("look_now")
      .then((s) => {
        setProblem(null);
        onShown(s);
      })
      .catch(refused);
  const openPage = () =>
    invoke("open_release_page")
      .then(() => setProblem(null))
      .catch(refused);

  const o = shown.outcome;
  const result = w.outcome(o, shown.version);
  return (
    <div className="relative mt-[34px] flex min-h-0 flex-1 flex-col">
      <div className="flex items-baseline justify-between">
        <h2 className="m-0 text-[26px] leading-[34px] font-semibold">{w.title}</h2>
        {problem ? <p className="m-0 ml-6 truncate text-[13px] text-amber">{problem}</p> : <p className="m-0 text-[13px] text-mute">{w.saved}</p>}
      </div>

      <div className="mt-[30px] flex gap-[56px]">
        <section className="w-[560px] shrink-0">
          <div className="flex items-center justify-between gap-6">
            <div className="min-w-0">
              <p className="m-0 text-[17px] leading-[24px] font-semibold">{w.look}</p>
              <p className="m-0 mt-[2px] text-[14px] leading-[22px] text-mute">{w.lookSub}</p>
            </div>
            <div role="radiogroup" aria-label={w.look} className="flex h-[44px] shrink-0 rounded-full border border-edge p-[3px]">
              {(["off", "allowed"] as const).map((value) => (
                <button
                  key={value}
                  type="button"
                  role="radio"
                  aria-checked={shown.consent === value}
                  className={`rounded-full px-[18px] text-[14px] font-semibold ${shown.consent === value ? "bg-raised text-ink shadow-[inset_0_0_0_1px_var(--color-faint)]" : "text-mute hover:text-ink"}`}
                  onClick={() => (shown.consent !== value || shown.from_copy) && void choose(value)}
                >
                  {value === "allowed" ? w.on : w.off}
                </button>
              ))}
            </div>
          </div>
          {shown.consent === "not_asked" && <p className="m-0 mt-[8px] text-[14px] leading-[22px]">{w.notChosen}</p>}

          <div className="mt-[28px] flex items-center gap-[14px]">
            <button
              type="button"
              className="h-[44px] shrink-0 rounded-full border border-edge px-[18px] text-[14px] font-semibold text-ink enabled:hover:bg-raised disabled:text-faint"
              disabled={shown.cannot_look !== null}
              onClick={() => void lookNow()}
            >
              {w.lookNow}
            </button>
            <p className="m-0 min-w-0 text-[13px] leading-[20px] text-mute">
              {shown.asking ? w.asking : shown.cannot_look !== null ? w.why(shown.cannot_look) : ""}
            </p>
          </div>
          {shown.not_saved && <p className="m-0 mt-[10px] text-[13px] leading-[20px] text-amber">{w.notSaved(shown.not_saved)}</p>}

          <p className="m-0 mt-[28px] text-[13px] leading-[20px] text-mute">{w.sent}</p>
          <p className="m-0 mt-[6px] text-[13px] leading-[20px] text-mute">{w.noDownload}</p>
        </section>

        <section className="min-w-0 flex-1">
          <p className="m-0 text-[14px] leading-[22px] text-mute">{w.last(shown.last_at, lang)}</p>
          {o.kind === "newer" ? (
            <div className="mt-[10px]">
              <p className="m-0 text-[22px] leading-[30px] font-semibold">{w.newer(o.release.version)}</p>
              <p className="m-0 mt-[2px] text-[14px] leading-[22px] text-mute">{w.published(o.release.published, lang)}</p>
              {o.major && <p className="m-0 mt-[12px] text-[14px] leading-[22px] font-semibold">{w.major}</p>}
              <ol className="m-0 mt-[16px] list-none p-0">
                {w.steps(shown, o.release.file).map((step, i) => (
                  <li key={step} className="flex gap-[12px] pb-[10px]">
                    <span className="flex h-[24px] w-[24px] shrink-0 items-center justify-center rounded-full border border-edge text-[13px] font-semibold">{i + 1}</span>
                    <span className="min-w-0 text-[14px] leading-[24px] [overflow-wrap:anywhere]">{step}</span>
                  </li>
                ))}
              </ol>
              <button
                type="button"
                className="mt-[8px] h-[44px] rounded-full bg-ink px-[18px] text-[14px] font-semibold text-panel hover:bg-mute"
                onClick={() => void openPage()}
              >
                {w.page}
              </button>
            </div>
          ) : (
            result && (
              <>
                <p className="m-0 mt-[10px] text-[17px] leading-[24px] font-semibold">{result}</p>
                {o.kind === "failed" && <p className="m-0 mt-[4px] text-[13px] leading-[20px] text-mute [overflow-wrap:anywhere]">{o.why}</p>}
              </>
            )
          )}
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

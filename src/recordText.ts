// The words of the record screen (issue #15; mock-up docs/design/screens/P6-Record.png), in
// English and Japanese. What happened, and every number, come from the core
// (crates/core/src/history.rs); this only writes it out. The unit's words are not translated.

import { span, type Lang } from "./text";
import type { Happening, NoticeKind, Refused, What } from "./types";

const fixed = {
  en: {
    record: "Record",
    back: "Back",
    saveCsv: "Save as CSV",
    saveReport: "Save a report",
    state: "State",
    cache: "Cache",
    happened: "What happened",
    note: "Times are this PC's clock. Where Liveperch could not read the unit, the record shows a gap and does not fill it in.",
    noRecord: "No record yet. Liveperch starts one when the unit starts to stream.",
    cutShort: "The record's last line was cut off when Liveperch stopped, so it is left out.",
    saved: (path: string) => `Saved: ${path}`,
  },
  ja: {
    record: "記録",
    back: "戻る",
    saveCsv: "CSV で保存",
    saveReport: "報告を保存",
    state: "状態",
    cache: "キャッシュ",
    happened: "起きたこと",
    note: "時刻はこの PC の時計です。Liveperch が本体を読めなかった時間は、記録を空けたままにします。数字で埋めません。",
    noRecord: "まだ記録がありません。本体が配信を始めると、Liveperch が記録を始めます。",
    cutShort: "Liveperch が止まったときに、記録の最後の1行が途中で切れたため、その行は入れていません。",
    saved: (path: string) => `保存しました：${path}`,
  },
};

export function recordWords(lang: Lang) {
  return fixed[lang];
}

function cacheSentence(lang: Lang, cache: number | null, then: "rising" | "going_down" | null): string {
  if (cache === null) return "";
  if (lang === "ja") {
    if (then === "rising") return `キャッシュは ${cache} % で、そのあと増えました。`;
    if (then === "going_down") return `キャッシュは ${cache} % で、そのあと減りました。`;
    return `キャッシュは ${cache} % です。`;
  }
  if (then === "rising") return ` Cache ${cache} %, then rising.`;
  if (then === "going_down") return ` Cache ${cache} %, then going down.`;
  return ` Cache ${cache} %.`;
}

function noticeSentence(lang: Lang, notice: NoticeKind): string {
  const ja = lang === "ja";
  switch (notice) {
    case "cache_rose":
      return ja ? "キャッシュが増え始めました。" : "The cache started to fill.";
    case "cache_stayed_high":
      return ja ? "キャッシュが高いまま続きました。" : "The cache stayed high.";
    case "interrupted":
      return ja ? "本体の状態が Interrupted になりました。" : "The unit reports Interrupted.";
    case "cache_very_high":
      return ja ? "キャッシュがとても高くなりました。" : "The cache is very high.";
    case "cache_filling_fast":
      return ja ? "この増え方が続くと、キャッシュがすぐ満杯になります。" : "At this rate the cache is full soon.";
    case "not_read_while_streaming":
      return ja ? "配信中に、本体を読めなくなりました。" : "The unit could not be read while it was streaming.";
  }
}

/** One row's sentence. */
export function happened(lang: Lang, h: Happening): string {
  const ja = lang === "ja";
  const w: What = h.what;
  switch (w.kind) {
    case "started":
      return ja ? `本体の状態が ${w.word} になりました。` : `The unit reports ${w.word}.`;
    case "status":
      return (ja ? `本体の状態が ${w.word} になりました。` : `The unit reports ${w.word}.`) + cacheSentence(lang, w.cache, w.then);
    case "cache_rose":
      return ja
        ? `キャッシュが増え始めました。${span(lang, w.over_ms)}で ${w.from} % から ${w.to} % へ。`
        : `The cache started to fill. ${w.from} % to ${w.to} % in ${span(lang, w.over_ms)}.`;
    case "notice":
      return noticeSentence(lang, w.notice) + cacheSentence(lang, w.cache, null);
    case "not_read":
      return ja ? "Liveperch から本体を読めなくなりました。" : "Liveperch could not read the unit from here.";
    case "read_again":
      if (w.word === null) return ja ? "本体をまた読めるようになりました。" : "Liveperch reads the unit again.";
      return ja ? `本体をまた読めるようになりました。本体の状態は ${w.word} です。` : `Liveperch reads the unit again. It reports ${w.word}.`;
    case "acknowledged":
      return ja ? "「確認した」を押しました。" : "“I have seen this” was pressed.";
  }
}

/** Why the record could not be shown or saved. */
export function recordRefused(lang: Lang, r: Refused): string {
  const ja = lang === "ja";
  switch (r.kind) {
    case "no_record":
      return fixed[lang].noRecord;
    case "record_not_read":
      return ja ? `記録を読めませんでした：${r.detail}` : `The record could not be read: ${r.detail}`;
    case "not_saved":
      return ja ? `保存できませんでした：${r.detail}` : `Could not save: ${r.detail}`;
    case "file_not_read":
      return ja
        ? "起動したときに本体の登録のファイルを読めなかったため、記録を開けません。"
        : "The file of units could not be read when Liveperch started, so the record cannot be opened.";
    case "gone":
      return ja ? "この本体は外されています。" : "This unit has been removed.";
    default:
      return r.kind;
  }
}

// The words of the main window, in English and Japanese (docs/design.ja.md chapter 10.4).
// The unit's own words (Streaming, Flushing, Interrupted ...) are never translated.
// Every number in a sentence comes from the core; nothing here decides what is shown.

import type { NotReadBecause, Situation, Snapshot, Tone } from "./types";

export type Lang = "en" | "ja";

/** English unless this PC's language is Japanese. */
export function langOfThisPc(): Lang {
  return navigator.language.toLowerCase().startsWith("ja") ? "ja" : "en";
}

/** 9:41:07, on this PC's clock. */
export function clock(ms: number): string {
  const d = new Date(ms);
  return `${d.getHours()}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

/** 9:40, for the graph's time axis. */
export function clockMinutes(ms: number): string {
  const d = new Date(ms);
  return `${d.getHours()}:${pad(d.getMinutes())}`;
}

/** 1:08:00 or 1:40, for the large numbers at the top. */
export function hms(seconds: number): string {
  const s = Math.floor(seconds);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h > 0 ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

/** A span of time: "38 s", "1 min 40 s" / "38秒", "1分40秒". */
export function span(lang: Lang, ms: number): string {
  const s = Math.round(ms / 1000);
  const m = Math.floor(s / 60);
  const rest = s % 60;
  if (lang === "ja") return m > 0 ? `${m}分${rest > 0 ? `${rest}秒` : ""}` : `${rest}秒`;
  return m > 0 ? `${m} min${rest > 0 ? ` ${rest} s` : ""}` : `${rest} s`;
}

/** "About" a time ahead, rounded to minutes past one minute: "30 s", "6 minutes" / "30秒", "6分". */
function about(lang: Lang, ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return lang === "ja" ? `${s}秒` : `${s} s`;
  const m = Math.round(s / 60);
  if (lang === "ja") return `${m}分`;
  return m === 1 ? "1 minute" : `${m} minutes`;
}

/** Seconds since the last reading, rounded up: it was read no longer ago than this. */
function readAgo(lang: Lang, ms: number | null): string {
  const s = Math.max(1, Math.ceil((ms ?? 0) / 1000));
  if (lang === "ja") return `${s}秒前に読みました。`;
  return s === 1 ? "read 1 second ago." : `read ${s} seconds ago.`;
}

const fixed = {
  en: {
    bitrate: "Bitrate",
    bitrateSub: "as the unit reports it",
    cache: "Cache",
    cacheSub: "of the unit's memory",
    notRead: "Not read",
    notReturned: "Not returned by this unit",
    notReadFor: "Not read for",
    note: "Bitrate is the unit's own number. Blackmagic does not define whether it is what the encoder made or what left for the line, so read it together with the cache.",
    onlyReads: "Liveperch only reads. It cannot start, stop or change the unit.",
    noProduct: "Product name not read",
    noNote: "No note",
    noUnits: "No unit is registered",
    recordProblem: "The record cannot be written: ",
    unrelated: "Liveperch is not made by Blackmagic Design.",
  },
  ja: {
    bitrate: "ビットレート",
    bitrateSub: "本体が返した数字",
    cache: "キャッシュ",
    cacheSub: "本体のメモリーの使用率",
    notRead: "読めていません",
    notReturned: "この本体は返しません",
    notReadFor: "読めていない時間",
    note: "ビットレートは、本体が返した数字です。エンコーダーが作った量なのか、回線へ出た量なのかを、Blackmagic は定義していません。\nキャッシュとあわせて読んでください。",
    onlyReads: "Liveperch は読むだけです。本体の開始、停止、設定の変更はできません。",
    noProduct: "製品名は読めていません",
    noNote: "メモなし",
    noUnits: "本体が登録されていません",
    recordProblem: "記録を書き込めません：",
    unrelated: "Liveperch は Blackmagic Design の製品ではありません。",
  },
} as const;

export function words(lang: Lang) {
  return fixed[lang];
}

/** "Main, 192.0.2.21" / "メイン、192.0.2.21" */
export function who(lang: Lang, name: string, address: string): string {
  return lang === "ja" ? `${name}、${address}` : `${name}, ${address}`;
}

export interface Top {
  head: string;
  /** The headline's colour. */
  tone: Tone | "ink";
  sub: string;
  /** Under the destination's name. */
  dest: string;
}

function reasonSince(lang: Lang, because: NotReadBecause | null, address: string): string {
  switch (because?.kind) {
    case "no_reply":
      return lang === "ja" ? "3秒以内の返事がありません" : "No reply within 3 seconds";
    case "no_connection":
      return lang === "ja" ? `${address} につながりません` : `No connection to ${address}`;
    case "http_status":
      return lang === "ja" ? `本体が HTTP ${because.code} を返しています` : `The unit answers HTTP ${because.code}`;
    case "reply_not_readable":
      return lang === "ja" ? "本体の返事を読み取れません" : "The unit's reply cannot be read";
    default:
      return lang === "ja" ? "読めていません" : "Not read";
  }
}

function reasonNever(lang: Lang, because: NotReadBecause | null, address: string): string {
  const again = lang === "ja" ? "1秒ごとに尋ね直しています。" : "Liveperch asks again every second.";
  switch (because?.kind) {
    case "no_reply":
      return lang === "ja"
        ? `${address} から、3秒以内の返事がありません。${again}`
        : `No reply from ${address} within 3 seconds. ${again}`;
    case "no_connection":
      return lang === "ja" ? `${address} につながりません。${again}` : `No connection to ${address}. ${again}`;
    case "http_status":
      return lang === "ja"
        ? `${address} が HTTP ${because.code} を返しています。${again}`
        : `${address} answers HTTP ${because.code}. ${again}`;
    case "reply_not_readable":
      return lang === "ja" ? `${address} の返事を読み取れません。${again}` : `The reply from ${address} cannot be read. ${again}`;
    default:
      return lang === "ja" ? `${address} に尋ねています。` : `Liveperch is asking ${address}.`;
  }
}

/** The top sentence, the line under it, and the words under the destination. */
export function top(lang: Lang, snap: Snapshot): Top {
  const s: Situation = snap.situation;
  const ja = lang === "ja";
  const product = snap.product_name;
  const readLine = product
    ? ja
      ? `${product}。${readAgo(lang, snap.since_last_reading_ms)}`
      : `${product}, ${readAgo(lang, snap.since_last_reading_ms)}`
    : ja
      ? readAgo(lang, snap.since_last_reading_ms)
      : capital(readAgo(lang, snap.since_last_reading_ms));

  switch (s.kind) {
    case "never_read":
      return {
        head: ja ? "本体を読めていません" : "Liveperch cannot read the unit",
        tone: "ink",
        sub: reasonNever(lang, s.because, snap.address),
        dest: ja ? "まだ読めていません" : "Not read yet",
      };
    case "not_read": {
      const at = clock(s.last_read_at);
      const reason = reasonSince(lang, s.because, snap.address);
      return {
        head: ja ? "本体を読めていません" : "Liveperch cannot read the unit",
        tone: s.look ? "amber" : "ink",
        sub: ja
          ? `${at} から、${reason}。そのときの本体の状態は ${s.last_status} でした。いまの様子は分かりません。`
          : `${reason}, since ${at}. The unit reported ${s.last_status} then. What it does now is not known.`,
        dest: ja ? `最後に読めたのは ${at}（${s.last_status}）` : `Last read ${at}, ${s.last_status}`,
      };
    }
    case "interrupted": {
      const parts: string[] = [];
      if (s.since !== null && s.for_ms !== null) {
        parts.push(ja ? `${clock(s.since)} から${span(lang, s.for_ms)}たちました。` : `Since ${clock(s.since)}, for ${span(lang, s.for_ms)}.`);
      } else {
        parts.push(ja ? "いつからかは分かりません。" : "Liveperch did not see when it began.");
      }
      if (s.cache !== null) {
        if (s.full_in_ms !== null) {
          parts.push(
            ja
              ? `キャッシュは ${s.cache} % で、増えています。この増え方が続くと、約${about(lang, s.full_in_ms)}で満杯です。`
              : `The cache is at ${s.cache} % and rising. At this rate it is full in about ${about(lang, s.full_in_ms)}.`,
          );
        } else {
          parts.push(ja ? `キャッシュは ${s.cache} % です。` : `The cache is at ${s.cache} %.`);
        }
      }
      return {
        head: ja ? "本体の状態が Interrupted です" : "The unit reports Interrupted",
        tone: snap.road.tone,
        sub: parts.join(ja ? "" : " "),
        dest: s.since !== null ? (ja ? `${clock(s.since)} から Interrupted` : `Interrupted since ${clock(s.since)}`) : "Interrupted",
      };
    }
    case "flushing": {
      const parts: string[] = [];
      if (s.since !== null && s.cache_then !== null && s.cache_now !== null) {
        const at = clock(s.since);
        parts.push(
          s.going_down
            ? ja
              ? `キャッシュは減っています。${at} に ${s.cache_then} %、いまは ${s.cache_now} % です。`
              : `The cache is going down: ${s.cache_then} % at ${at}, ${s.cache_now} % now.`
            : ja
              ? `キャッシュは ${at} に ${s.cache_then} %、いまは ${s.cache_now} % です。`
              : `The cache was ${s.cache_then} % at ${at} and is ${s.cache_now} % now.`,
        );
      } else if (s.cache_now !== null) {
        parts.push(ja ? `キャッシュは ${s.cache_now} % です。` : `The cache is at ${s.cache_now} %.`);
      }
      parts.push(ja ? "Flushing の意味は、Blackmagic の文書に書かれていません。" : "Blackmagic does not document what Flushing means.");
      return {
        head: ja ? "本体の状態が Flushing です" : "The unit reports Flushing",
        tone: snap.road.tone,
        sub: parts.join(ja ? "" : " "),
        dest: s.since !== null ? (ja ? `${clock(s.since)} から Flushing` : `Flushing since ${clock(s.since)}`) : "Flushing",
      };
    }
    case "connecting":
      return {
        head: ja ? "本体の状態が Connecting です" : "The unit reports Connecting",
        tone: snap.road.tone,
        sub: s.since !== null ? (ja ? `${clock(s.since)} からです。` : `Since ${clock(s.since)}.`) : readLine,
        dest: s.since !== null ? (ja ? `${clock(s.since)} から Connecting` : `Connecting since ${clock(s.since)}`) : "Connecting",
      };
    case "idle":
      return {
        head: ja ? "配信していません" : "Not streaming",
        tone: "ink",
        sub: ja ? `本体の状態は Idle です。${readLine}` : `The unit reports Idle. ${readLine}`,
        dest: "Idle",
      };
    case "unknown_word":
      return {
        head: ja ? `本体の状態が ${s.word} です` : `The unit reports ${s.word}`,
        tone: snap.road.tone === "plain" ? "ink" : snap.road.tone,
        sub: ja
          ? "Liveperch が知らない言葉です。Blackmagic の文書にありません。"
          : "Liveperch does not know this word. It is not in Blackmagic's document.",
        dest: s.word,
      };
    case "cache_notice": {
      const rising = s.full_in_ms !== null;
      const still = ja ? "本体の状態は Streaming のままです。" : "The unit still reports Streaming.";
      const sub = rising
        ? ja
          ? `${span(lang, snap.graph.to - s.low_at)}で ${s.low} % から ${s.now} % へ増えました。この増え方が続くと、約${about(lang, s.full_in_ms!)}で満杯です。${still}`
          : `From ${s.low} % to ${s.now} % in ${span(lang, snap.graph.to - s.low_at)}. At this rate it is full in about ${about(lang, s.full_in_ms!)}. ${still}`
        : ja
          ? `${s.low} % から ${s.high} % まで増え、いまは ${s.now} % です。${still}`
          : `It rose from ${s.low} % to ${s.high} %, and is ${s.now} % now. ${still}`;
      return {
        head: rising ? (ja ? "キャッシュが増えています" : "The cache is filling") : ja ? "キャッシュが増えました" : "The cache rose",
        tone: snap.road.tone,
        sub,
        dest: rising ? (ja ? "Streaming、キャッシュが増加中" : "Streaming, cache filling") : ja ? "Streaming、キャッシュが増えた" : "Streaming, cache rose",
      };
    }
    case "cache_not_returned":
      return {
        head: ja ? "配信中。この本体はキャッシュを返しません" : "Streaming. This unit does not return the cache.",
        tone: "ink",
        sub: readLine,
        dest: "Streaming",
      };
    case "calm":
      return {
        head: ja ? "配信中。キャッシュは増えていません" : "Streaming. The cache is not filling.",
        tone: "ink",
        sub: readLine,
        dest: "Streaming",
      };
  }
}

function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

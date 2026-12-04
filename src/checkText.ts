// The words of the self-check screen and of Liveperch's notice about itself on the main screen
// (issue #19; docs/design.ja.md 14.9), in English and Japanese. What was found comes from the
// core (crates/core/src/selfcheck.rs and crash.rs); this only puts it into words.

import type { Lang } from "./text";
import type { FileCheck, FolderCheck } from "./types";

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

/** "Dec 3, 21:14" or "12月3日 21:14", on this PC's clock. The date is always written out. */
export function when(ms: number, lang: Lang): string {
  const d = new Date(ms);
  const time = `${d.getHours()}:${pad(d.getMinutes())}`;
  if (lang === "ja") return `${d.getMonth() + 1}月${d.getDate()}日 ${time}`;
  const month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][d.getMonth()];
  return `${month} ${d.getDate()}, ${time}`;
}

type Which = "units" | "settings";

const en = {
  check: "Self-check",
  open: "Self-check",
  back: "Back",
  checkedAt: (at: string) => `Made when Liveperch started (${at}).`,
  fonts: "Typefaces",
  fontsOk: (n: number) => `All ${n} typefaces inside the app were loaded.`,
  fontsMissing: (names: string[]) => `Not loaded: ${names.join(", ")}. The system's typeface is used instead.`,
  units: "Registered units",
  settings: "Notice settings",
  records: "Records folder",
  file: (which: Which, f: FileCheck): string => {
    // A file left where it is (kept_as null) could not be opened or moved: it may not be damaged,
    // and it is never written over (core `store`).
    const kept = (k: string | null) => (k ? `The damaged file was kept as ${k}.` : "The file was left where it is and is not written over.");
    const unread = (k: string | null) => (k ? "It was damaged." : "It could not be read.");
    const without = (k: string | null) =>
      which === "settings" ? "Both notices are off." : k ? "Register the units again." : "The units cannot be changed until the file can be read.";
    switch (f.kind) {
      case "ok":
        return "Read without a problem.";
      case "missing":
        return "Nothing saved yet.";
      case "used_copy":
        return `${unread(f.kept_as)} The copy saved ${f.copy_saved_at === null ? "earlier" : `at ${when(f.copy_saved_at, "en")}`} is in use. ${kept(f.kept_as)}`;
      case "damaged":
        return `${unread(f.kept_as)} There was no good copy. ${kept(f.kept_as)} ${without(f.kept_as)}`;
      case "newer":
        return `It was written by a newer Liveperch and was kept as ${f.kept_as ?? "it was"}. ${f.used_copy ? "An older copy is in use." : without(f.kept_as)}`;
    }
  },
  folder: (f: FolderCheck): string => (f.kind === "writable" ? "Files can be written." : `Files cannot be written, so new records are not kept (${f.detail}).`),
  oldRecords: (detail: string) => `Records older than 30 days could not be removed (${detail}).`,
  crashes: "When Liveperch stopped unexpectedly",
  crashesSub: "Kept on this PC only. Liveperch sends them nowhere.",
  none: "No records.",
  stopped: "Stopped unexpectedly",
  version: (v: string, os: string) => `Version ${v}, ${os}`,
  more: (n: number) => `${n} more. "Write to a file" includes ${n === 1 ? "it" : "them"}.`,
  unreadable: (n: number) => `${n} record file${n === 1 ? "" : "s"} could not be read.`,
  readFirst: "The file can hold folder names from this PC. Read it before you hand it to anyone.",
  write: "Write to a file",
  written: (path: string) => `Written: ${path}`,
  notWritten: (detail: string) => `Could not write the file: ${detail}`,
  notChecked: "The self-check has not been made yet, so there is nothing to write.",
  // The line on the main screen.
  lastTime: (at: string) => `There is a record of Liveperch stopping unexpectedly (${at}).`,
  look: (n: number) => (n === 1 ? "The self-check found one thing to look at." : `The self-check found ${n} things to look at.`),
};

const ja: typeof en = {
  check: "自己点検",
  open: "自己点検",
  back: "戻る",
  checkedAt: (at) => `Liveperch の起動時（${at}）に行いました。`,
  fonts: "書体",
  fontsOk: (n) => `アプリに入っている書体を、${n}つすべて読み込めました。`,
  fontsMissing: (names) => `読み込めなかった書体：${names.join("、")}。OS の書体で表示しています。`,
  units: "登録した本体",
  settings: "知らせの設定",
  records: "記録のフォルダ",
  file: (which, f) => {
    const kept = (k: string | null) => (k ? `壊れたファイルは ${k} として残してあります。` : "ファイルはそのまま置いてあり、上書きしません。");
    const unread = (k: string | null) => (k ? "壊れていました。" : "読めませんでした。");
    const without = (k: string | null) =>
      which === "settings" ? "知らせは、音もトレイの印も切で動いています。" : k ? "本体を登録し直してください。" : "ファイルを読めるようになるまで、本体の登録は変えられません。";
    switch (f.kind) {
      case "ok":
        return "問題なく読めました。";
      case "missing":
        return "まだ保存していません。";
      case "used_copy":
        return `${unread(f.kept_as)}${f.copy_saved_at === null ? "" : `${when(f.copy_saved_at, "ja")} に保存した`}控えを使っています。${kept(f.kept_as)}`;
      case "damaged":
        return `${unread(f.kept_as)}控えもありませんでした。${kept(f.kept_as)}${without(f.kept_as)}`;
      case "newer":
        return `新しいバージョンの Liveperch が書いたファイルでした。${f.kept_as ? `${f.kept_as} として残してあります。` : "そのまま置いてあります。"}${f.used_copy ? "それより前の控えを使っています。" : without(f.kept_as)}`;
    }
  },
  folder: (f) => (f.kind === "writable" ? "書き込めます。" : `書き込めません。新しい記録を残せません（${f.detail}）。`),
  oldRecords: (detail) => `30日を過ぎた記録を消せませんでした（${detail}）。`,
  crashes: "予期せず止まったときの記録",
  crashesSub: "この PC にだけ残しています。Liveperch はどこにも送りません。",
  none: "記録はありません。",
  stopped: "予期せず止まりました",
  version: (v, os) => `バージョン ${v}、${os}`,
  more: (n) => `ほかに ${n} 件あります。「ファイルに書き出す」で書き出すファイルに入ります。`,
  unreadable: (n) => `読めなかった記録のファイルが ${n} 件あります。`,
  readFirst: "書き出したファイルにはこの PC のフォルダの名前などが入ることがあります。人に渡す前に、中身を読んでください。",
  write: "ファイルに書き出す",
  written: (path) => `書き出しました：${path}`,
  notWritten: (detail) => `書き出せませんでした：${detail}`,
  notChecked: "自己点検がまだ終わっていないため、書き出すものがありません。",
  lastTime: (at) => `Liveperch が予期せず止まった記録があります（${at}）。`,
  look: (n) => `自己点検で、見てほしい点が${n}つあります。`,
};

export function checkWords(lang: Lang) {
  return lang === "ja" ? ja : en;
}

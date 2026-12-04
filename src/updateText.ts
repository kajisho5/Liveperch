// The words of the update screen and of the line about new versions on the main screen (issue
// #19; docs/design.ja.md 14.10 and 14.11), in English and Japanese. What was found comes from the
// core (crates/core/src/update.rs and release.rs); this only puts it into words. As in
// kajisho5/Livecanary's chapter 22.

import { when } from "./checkText";
import type { Lang } from "./text";
import type { LookWhy, Outcome, UpdateShown } from "./types";

function day(ms: number, lang: Lang): string {
  const d = new Date(ms);
  if (lang === "ja") return `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日`;
  const month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][d.getMonth()];
  return `${month} ${d.getDate()}, ${d.getFullYear()}`;
}

const en = {
  title: "Updates",
  open: "Updates",
  back: "Back",
  saved: "Changes save as you go",
  off: "Off",
  on: "On",
  look: "Look for new versions",
  lookSub: "Liveperch asks GitHub whether a new version is out, at most once a day, and only when it can tell that no unit is streaming.",
  notChosen: "Not chosen yet. Liveperch asks nothing until you turn this on.",
  lookNow: "Look now",
  asking: "Asking GitHub…",
  last: (at: number | null, lang: Lang) => (at === null ? "Not asked yet." : `Last asked ${when(at, lang)}.`),
  outcome: (o: Outcome, version: string): string => {
    switch (o.kind) {
      case "not_yet":
        return "";
      case "up_to_date":
        return `No newer version. This is version ${version}.`;
      case "newer":
        return `Version ${o.release.version} is out.`;
      case "none_published":
        return "No version has been published for everyone yet.";
      case "limited":
        return "GitHub's limit of questions from this IP address had been reached, so there was no answer.";
      case "failed":
        return "Could not find out.";
    }
  },
  why: (why: LookWhy): string => {
    switch (why) {
      case "not_allowed":
        return "Turn “Look for new versions” on to look now.";
      case "on_air":
        return "A unit may be streaming, so Liveperch does not ask now.";
      case "on_air_not_known":
        return "A unit is not read, so Liveperch cannot tell whether it is streaming and does not ask now.";
      case "settings_from_copy":
        return "This choice was read from its copy. Choose On or Off again to look.";
      case "too_soon":
        return "Asking GitHub…";
    }
  },
  newer: (v: string) => `Version ${v}`,
  published: (ms: number, lang: Lang) => `Published ${day(ms, lang)}.`,
  major: "The major version goes up. Read the release notes on the release page before you install it.",
  steps: (s: UpdateShown, file: string | null): string[] => [
    "Open the release page on GitHub with the button below.",
    file ? `Download ${file}.` : "Download the installer for this PC. Liveperch did not find one for this system in GitHub’s answer.",
    s.os === "macos" ? "Open the .dmg and move Liveperch into Applications, over the one there." : "Close Liveperch, then open the file you downloaded and install it.",
  ],
  page: "Open the release page",
  noDownload: "Liveperch downloads nothing itself. You install the new version by hand.",
  sent: "GitHub gets this PC’s IP address, the time, and the name “Liveperch”. Liveperch sends no version, system, unit address or name.",
  notSaved: (d: string) => `Could not save: ${d}`,
  notOpened: (d: string) => `Could not open the page: ${d}`,
  noRelease: "There is no release page to open. Look again.",
  // The line on the main screen.
  lineNewer: (v: string) => `Version ${v} is out.`,
  lineAsk: "Choose whether Liveperch looks for new versions.",
  see: "See",
};

const ja: typeof en = {
  title: "更新",
  open: "更新",
  back: "戻る",
  saved: "変更はすぐ保存されます",
  off: "切",
  on: "入",
  look: "新しいバージョンを確かめる",
  lookSub: "新しいバージョンがあるかを GitHub に問い合わせます。1日1回までで、どの本体も配信していないと確かめられたときだけです。",
  notChosen: "まだ選んでいません。入にするまで、Liveperch は何も問い合わせません。",
  lookNow: "いま確認する",
  asking: "GitHub に問い合わせています…",
  last: (at, lang) => (at === null ? "まだ問い合わせていません。" : `最後に問い合わせたのは ${when(at, lang)} です。`),
  outcome: (o, version) => {
    switch (o.kind) {
      case "not_yet":
        return "";
      case "up_to_date":
        return `新しいバージョンはありません。いまはバージョン ${version} です。`;
      case "newer":
        return `バージョン ${o.release.version} があります。`;
      case "none_published":
        return "公開されたバージョンはまだありません。";
      case "limited":
        return "この IP アドレスからの問い合わせが GitHub の上限に達していて、答えをもらえませんでした。";
      case "failed":
        return "確認できませんでした。";
    }
  },
  why: (why) => {
    switch (why) {
      case "not_allowed":
        return "「新しいバージョンを確かめる」を入にすると押せます。";
      case "on_air":
        return "配信しているかもしれない本体があるため、いまは問い合わせません。";
      case "on_air_not_known":
        return "読めていない本体があり、配信しているかが分からないため、いまは問い合わせません。";
      case "settings_from_copy":
        return "この設定は控えから読みました。入か切をもう一度選ぶと、問い合わせられます。";
      case "too_soon":
        return "GitHub に問い合わせています…";
    }
  },
  newer: (v) => `バージョン ${v}`,
  published: (ms, lang) => `${day(ms, lang)}に公開されました。`,
  major: "メジャーバージョンが上がります。入れる前に、公開ページのリリースノートを読んでください。",
  steps: (s, file) => [
    "下のボタンで、GitHub の公開ページを開きます。",
    file ? `${file} を受け取ります。` : "この PC 用のインストーラーを受け取ります。GitHub の答えに、この OS 用のファイルが見つかりませんでした。",
    s.os === "macos" ? ".dmg を開いて、Liveperch を「アプリケーション」へ入れ替えます。" : "Liveperch を閉じてから、受け取ったファイルを開いて入れます。",
  ],
  page: "公開ページを開く",
  noDownload: "Liveperch は自分では何も受け取りません。新しいバージョンは手で入れます。",
  sent: "GitHub に伝わるのは、この PC の IP アドレス、時刻、「Liveperch」という名前です。バージョン、OS、本体のアドレスや名前は送りません。",
  notSaved: (d) => `保存できませんでした：${d}`,
  notOpened: (d) => `ページを開けませんでした：${d}`,
  noRelease: "開く公開ページがありません。もう一度問い合わせてください。",
  lineNewer: (v) => `バージョン ${v} があります。`,
  lineAsk: "新しいバージョンを確かめるかどうかを、選んでください。",
  see: "内容を見る",
};

export function updateWords(lang: Lang) {
  return lang === "ja" ? ja : en;
}

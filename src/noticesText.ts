// The words of the notices screen (issue #14; mock-up docs/design/screens/P10-Notices.png), in
// English and Japanese, and of the "I have seen this" button on the main screen.
// The 30 seconds are the core's provisional value (crates/core/src/monitor.rs,
// RIGHT_NOW_AGAIN_AFTER); keep the two in step.

import type { Lang } from "./text";

const fixed = {
  en: {
    notices: "Notices",
    back: "Back",
    saved: "Changes save as you go",
    off: "Off",
    on: "On",
    sound: "Sound",
    soundSub: "Plays on this PC when a notice is raised.",
    soundWarn: "If this PC's sound goes into the stream, leave this off.",
    look: "Look at this",
    lookSound: "Two low tones, once, when the notice is raised.",
    now: "Right now",
    nowSound: "Three high tones, every 30 seconds until you press “I have seen this” or it recovers.",
    play: "Play",
    held: "This PC is holding the sound back. Click anywhere in the window once, then try again.",
    tray: "Tray mark",
    traySub: "A white or black mark in the taskbar (the menu bar on a Mac), with the state’s shape on it.",
    trayStates: ["Read", "Look at this", "Right now", "Not yet"],
    never:
      "Liveperch never shows the system’s notifications and never brings its window to the front, so nothing appears over the stream.",
    seen: "I have seen this",
    heldOnMain: "A sound could not play: this PC holds it back until the window is clicked. Click once and the next one plays.",
    notSaved: (detail: string) => `Could not save, so nothing changed: ${detail}`,
    trayNotShown: (detail: string) => `Saved, but the tray mark could not be shown: ${detail}`,
  },
  ja: {
    notices: "知らせ",
    back: "戻る",
    saved: "変更はすぐ保存されます",
    off: "切",
    on: "入",
    sound: "音",
    soundSub: "知らせが出たときに、この PC で鳴らします。",
    soundWarn: "この PC の音が配信に乗る使い方では、入れないでください。",
    look: "見てほしい",
    lookSound: "低い音を2回。知らせが出たときに1回だけ鳴らします。",
    now: "いますぐ",
    nowSound: "高い音を3回。「確認した」を押すか、直るまで、30秒ごとに鳴らします。",
    play: "鳴らしてみる",
    held: "この PC が音を止めています。窓の中を一度クリックしてから、もう一度試してください。",
    tray: "トレイの印",
    traySub: "タスクバー（Mac ではメニューバー）に、白か黒の一色の印を出します。状態の形を重ねます。",
    trayStates: ["読めている", "見てほしい", "いますぐ", "まだ"],
    never: "Liveperch は OS の通知を出しません。窓を勝手に前に出すこともしません。配信の画面に写り込まないようにするためです。",
    seen: "確認した",
    heldOnMain: "音を鳴らせませんでした。窓を一度クリックするまで、この PC が音を止めています。クリックすると、次から鳴ります。",
    notSaved: (detail: string) => `保存できなかったため、変えていません：${detail}`,
    trayNotShown: (detail: string) => `保存しましたが、トレイの印を出せませんでした：${detail}`,
  },
};

export function noticesWords(lang: Lang) {
  return fixed[lang];
}

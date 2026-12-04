// The words of the "About" screen (issue #18; mock-up docs/design/screens/P12-About.png), in
// English and Japanese. The list of parts and their licences is not translated: it is what each
// part's authors wrote (src-tauri/licenses/, made by tools/licenses/collect.py).

import type { Lang } from "./text";

/** Where a part is in Liveperch, as tools/licenses/collect.py writes it. */
export type Where = "app" | "app, Windows" | "app, macOS" | "window" | "reports";

const fixed = {
  en: {
    about: "About",
    title: "About Liveperch",
    back: "Back",
    version: (v: string) => `Version ${v}`,
    own: "Liveperch is under the MIT licence.",
    unaffiliated:
      "Liveperch is not affiliated with Blackmagic Design. Web Presenter and Streaming Encoder are products of Blackmagic Design.",
    file: "The same list is in THIRD-PARTY-LICENSES.txt, installed with the app.",
    parts: (n: number) => `Parts it is built with · ${n}`,
    part: "Part",
    partVersion: "Version",
    licence: "Licence",
    in: "In",
    source: "Source",
    where: {
      app: "app",
      "app, Windows": "app, Windows only",
      "app, macOS": "app, Mac only",
      window: "window",
      reports: "reports",
    } satisfies { [w in Where]: string },
  },
  ja: {
    about: "このアプリについて",
    title: "Liveperch について",
    back: "戻る",
    version: (v: string) => `バージョン ${v}`,
    own: "Liveperch は MIT ライセンスです。",
    unaffiliated:
      "Liveperch は Blackmagic Design とは関係がありません。Web Presenter と Streaming Encoder は Blackmagic Design の製品です。",
    file: "同じ一覧を、アプリといっしょに入る THIRD-PARTY-LICENSES.txt にも入れています。",
    parts: (n: number) => `使っている部品 · ${n}`,
    part: "部品",
    partVersion: "バージョン",
    licence: "ライセンス",
    in: "入っている所",
    source: "ソース",
    where: {
      app: "アプリ",
      "app, Windows": "アプリ（Windows だけ）",
      "app, macOS": "アプリ（Mac だけ）",
      window: "画面",
      reports: "報告",
    } satisfies { [w in Where]: string },
  },
};

export function aboutWords(lang: Lang) {
  return fixed[lang];
}

// The words on the page, in English and Japanese. Everything here is already said in the README
// and the manual; the page must not claim more than they do (issue #36).
import app from "../../package.json";

export type Lang = "en" | "ja";
export const version: string = app.version;

const repo = "https://github.com/kajisho5/Liveperch";
export const links = {
  repo,
  releases: `${repo}/releases`,
  manual: { en: `${repo}/blob/main/docs/manual.md`, ja: `${repo}/blob/main/docs/ja/manual.md` },
};

type Row = [string, string];
export type Words = {
  title: string;
  description: string;
  nav: { reads: string; notices: string; promises: string; download: string; other: string };
  h1: string;
  lead: string;
  status: string;
  download: string;
  manual: string;
  road: { cache: string; caption: string; alt: string };
  reads: { title: string; rows: Row[] };
  notices: { title: string; rows: Row[]; note: string[] };
  record: { title: string; rows: Row[] };
  promises: { title: string; rows: Row[] };
  lan: { title: string; text: string };
  get: { title: string; rows: Row[] };
  foot: string[];
  page: string;
};

export const words: Record<Lang, Words> = {
  en: {
    title: "Liveperch: a read-only watcher for Blackmagic streaming encoders",
    description:
      "Liveperch reads the state of Blackmagic streaming encoders over the LAN and shows when the cache starts to fill. It only reads. Not affiliated with Blackmagic Design.",
    nav: { reads: "What it reads", notices: "Notices", promises: "Promises", download: "Download", other: "日本語" },
    h1: "See the cache start to fill.",
    lead:
      "Liveperch reads the state of Blackmagic streaming encoders (Web Presenter HD / 4K, Streaming Encoder HD / 4K) over the LAN and shows it. It only reads: it does not change the unit's settings, and it does not start or stop a stream.",
    status: `Trial version ${version}. Not yet tried with a real unit. The notice thresholds are provisional.`,
    download: "Download",
    manual: "Manual",
    road: {
      cache: "Cache",
      caption:
        "The line is the road from the unit to the destination. The box on it is the cache, filled from the left by how much of it is used. Colour appears only when something needs a look.",
      alt: "Liveperch's window: the cache has risen to 25% and an amber mark is shown",
    },
    reads: {
      title: "What it reads",
      rows: [
        ["State", "Idle, Connecting, Streaming, Flushing, Interrupted, shown as the unit gives them"],
        ["Bitrate", "The number the unit returns. Do not read it as upload speed or line speed"],
        ["Cache", "The share in use (%), as the unit returns it. Liveperch does not turn it into seconds or bytes"],
        ["Stream length", "The unit's own count since the stream started"],
      ],
    },
    notices: {
      title: "Notices",
      rows: [
        ["Look at this", "The cache starts to rise, or stays high; or the unit cannot be read while streaming"],
        ["Right now", "The unit reports Interrupted, the cache is high, or at its rise it would soon be full"],
      ],
      note: [
        "Every cache number is provisional. They will be set again after measuring real units.",
        "Outside the window, the only notices are a sound and the tray mark. Both start off. Liveperch never shows the system's notifications.",
      ],
    },
    record: {
      title: "Record and exports",
      rows: [
        ["Record", "One per stream: every second's numbers and what happened. Where it could not read, the record is left empty"],
        ["CSV", "For a spreadsheet"],
        ["Report", "One HTML file to print on A4. It always carries the notes on what the numbers mean"],
      ],
    },
    promises: {
      title: "Promises",
      rows: [
        ["Read only", "It sends the unit only read requests (GET)"],
        ["No stream key", "It never reads the place that holds the stream key, and never connects to TCP 9977, which sends the key as soon as anything connects"],
        ["LAN only", "It talks only to the units you registered. It does not search for units"],
        ["Nothing sent out", "No usage data. Looking for a new version is off until you turn it on, and asks GitHub once a day at most"],
      ],
    },
    lan: {
      title: "Keep the unit on its own LAN",
      text:
        "Blackmagic's REST API document says nothing about authentication, so anything on the same LAN as the unit may be able to control it. This is how the unit is made; Liveperch cannot prevent it.",
    },
    get: {
      title: "Download",
      rows: [
        ["Windows", "64-bit (.exe). The installer is not signed; the manual says how to open it"],
        ["Mac", "Apple silicon only (.dmg). 0.2.0 is not signed. From the next version it is signed and notarized by Apple"],
        ["The unit", "Software 3.4 or later, which brought the REST API"],
      ],
    },
    foot: [
      "Liveperch is under the MIT licence.",
      "Liveperch is not affiliated with, endorsed by or supported by Blackmagic Design. Web Presenter and Streaming Encoder are products of Blackmagic Design.",
      "This page has no analytics, and its typefaces are part of the page.",
    ],
    page: "Source on GitHub",
  },
  ja: {
    title: "Liveperch：Blackmagic の配信用エンコーダーを読むだけの見張り役",
    description:
      "Liveperch は Blackmagic の配信用エンコーダーの状態を LAN ごしに読み、キャッシュが増え始めたのを見せます。読むだけです。Blackmagic Design とは関係がありません。",
    nav: { reads: "読むもの", notices: "知らせ", promises: "約束", download: "ダウンロード", other: "English" },
    h1: "キャッシュが増え始めたのを、手元で見る。",
    lead:
      "Liveperch は Blackmagic の配信用エンコーダー（Web Presenter HD / 4K、Streaming Encoder HD / 4K）の状態を LAN ごしに読み、見せるソフトです。読むだけで、本体の設定は変えません。配信の開始も停止もしません。",
    status: `試用バージョン ${version}。実機ではまだ試していません。知らせの数字は仮の値です。`,
    download: "ダウンロード",
    manual: "説明書",
    road: {
      cache: "キャッシュ",
      caption:
        "線は本体から配信先までの道です。途中の四角がキャッシュで、使用率のぶんだけ左から埋まります。色が付くのは、見てほしいときだけです。",
      alt: "Liveperch の画面。キャッシュが25％まで増え、アンバーの印が出ている",
    },
    reads: {
      title: "読むもの",
      rows: [
        ["状態", "Idle、Connecting、Streaming、Flushing、Interrupted。本体の言葉を訳さずに出します"],
        ["ビットレート", "本体が返した数字です。送信速度や回線の速さとは読まないでください"],
        ["キャッシュ", "本体が返した使用率（％）です。秒数や容量には直しません"],
        ["経過時間", "本体が数えた、配信が始まってからの時間です"],
      ],
    },
    notices: {
      title: "知らせ",
      rows: [
        ["見てほしい", "キャッシュが増え始めたとき、高いまま続いたとき、配信中に本体を読めなくなったとき"],
        ["いますぐ", "本体が Interrupted を返したとき、キャッシュが高くなったとき、このままだと満杯になりそうなとき"],
      ],
      note: [
        "キャッシュの数字はすべて仮の値です。実機で測ってから決め直します。",
        "窓の外への知らせは音とトレイの印だけで、どちらも初めは切です。OS の通知は出しません。",
      ],
    },
    record: {
      title: "記録と書き出し",
      rows: [
        ["記録", "配信ごとに、1秒ごとの数字と起きたことを残します。読めなかった時間は空けたままにします"],
        ["CSV", "表計算ソフトで開けます"],
        ["報告", "1つの HTML のファイルで、A4 で印刷できます。数字の意味についての注意書きが必ず入ります"],
      ],
    },
    promises: {
      title: "約束",
      rows: [
        ["読むだけ", "本体へ送るのは読み取りの要求（GET）だけです"],
        ["配信キーに触れない", "配信キーが入っている場所は読みません。つないだだけで配信キーが届く TCP 9977 にも、つなぎません"],
        ["LAN の中だけ", "通信するのは、登録した本体だけです。本体を自動で探しません"],
        ["外へ送らない", "利用状況は送りません。新しいバージョンの確認は、入にするまで行いません。入にしても、GitHub への問い合わせは1日1回までです"],
      ],
    },
    lan: {
      title: "本体を置く LAN を分けてください",
      text:
        "Blackmagic の REST API の文書には、認証についての記載がありません。そのため、本体と同じ LAN にいる機器からは、本体を操作できるおそれがあります。これは本体の作りの話で、Liveperch では防げません。",
    },
    get: {
      title: "ダウンロード",
      rows: [
        ["Windows", "64ビット（.exe）。インストーラーには署名をしていません。最初に開くときの手順は説明書にあります"],
        ["Mac", "Apple シリコンの Mac だけ（.dmg）。0.2.0 には署名がありません。次のバージョンから、署名と Apple の公証があります"],
        ["本体", "ソフトウェア 3.4 以降。REST API が入ったバージョンです"],
      ],
    },
    foot: [
      "Liveperch は MIT ライセンスです。",
      "Liveperch は Blackmagic Design とは関係がありません。Blackmagic Design との提携、承認、サポートはありません。Web Presenter と Streaming Encoder は Blackmagic Design の製品です。",
      "このページにアクセス解析は入れていません。書体はこのページに入っています。",
    ],
    page: "GitHub のリポジトリ",
  },
};

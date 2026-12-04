// The words of the units screen (issue #13; mock-up docs/design/screens/P5-Units.png), in
// English and Japanese. Every judgement comes from the core (crates/core/src/trial.rs and
// unit.rs); this only writes it out. Where Liveperch cannot tell, the sentence says so.

import { recordRefused } from "./recordText";
import type { Lang } from "./text";
import type { AddressRefusal, Mark, Refused, Trial } from "./types";

const fixed = {
  en: {
    units: "Units",
    back: "Back",
    addUnit: "Add a unit",
    remove: "Remove",
    test: "Test",
    testAgain: "Test again",
    name: "Name",
    address: "IP address",
    note: "Sends to (your note)",
    savesAsYouType: "Changes save as you type",
    savedWithAddress: "Saved once the IP address is accepted",
    addressSavesOnLeave: "Saved when you press Enter or leave this box.",
    newUnit: "New unit",
    notSavedYet: "Not saved yet",
    talksOnly:
      "Liveperch talks only to the addresses listed here. It asks for the product name and the stream state. It never asks for the stream key.",
    notTested: "Not tested yet.",
    testing: "Testing",
    canRead: "Liveperch can read this unit",
    cannotRead: "Could not read this unit",
    notTried: "Not tried",
    restApi: "REST API",
    streamState: "Stream state",
    full: (max: number) => `Liveperch reads up to ${max} units. Remove one to add another.`,
  },
  ja: {
    units: "本体",
    back: "戻る",
    addUnit: "本体を足す",
    remove: "外す",
    test: "試す",
    testAgain: "もう一度試す",
    name: "名前",
    address: "IP アドレス",
    note: "配信先（自分用のメモ）",
    savesAsYouType: "変更はすぐ保存されます",
    savedWithAddress: "IP アドレスが通ったら保存されます",
    addressSavesOnLeave: "Enter を押すか、この欄を離れると保存します。",
    newUnit: "新しい本体",
    notSavedYet: "まだ保存していません",
    talksOnly: "Liveperch が通信する相手は、ここに並んだアドレスだけです。読むのは製品名と配信の状態です。配信キーは読みません。",
    notTested: "まだ試していません。",
    testing: "試しています",
    canRead: "この本体を読めました",
    cannotRead: "この本体を読めませんでした",
    notTried: "試していません",
    restApi: "REST API",
    streamState: "配信の状態",
    full: (max: number) => `登録できるのは${max}台までです。足すには、どれかを外してください。`,
  },
};

export function unitsWords(lang: Lang) {
  return fixed[lang];
}

/** "Tested 12 seconds ago." / "12秒前に試しました。" */
export function testedAgo(lang: Lang, ms: number): string {
  const s = Math.max(1, Math.floor(ms / 1000));
  if (s < 60) {
    if (lang === "ja") return `${s}秒前に試しました。`;
    return s === 1 ? "Tested 1 second ago." : `Tested ${s} seconds ago.`;
  }
  const m = Math.floor(s / 60);
  if (lang === "ja") return `${m}分前に試しました。`;
  return m === 1 ? "Tested 1 minute ago." : `Tested ${m} minutes ago.`;
}

/** The line under a unit's name in the list. */
export function listLine(lang: Lang, address: string, trial: Trial | null): string {
  const comma = lang === "ja" ? "、" : ", ";
  if (trial === null) return address;
  if (!trial.can_read) return address + comma + (lang === "ja" ? "読めませんでした" : "could not be read");
  const product = trial.rest_api.kind === "answered" ? trial.rest_api.product.product_name : null;
  return product ? product + comma + address : address;
}

function answer(code: number, reason: string | null): string {
  return reason ? `${code} ${reason}` : `HTTP ${code}`;
}

/** One step of "Test", as the screen shows it. */
export interface StepText {
  mark: Mark;
  title: string;
  /** Grey title: the step was not tried. */
  quiet: boolean;
  lines: string[];
}

/** The three steps of a test, in order. `trial` is null before the first test. */
export function steps(lang: Lang, address: string, trial: Trial | null): StepText[] {
  const ja = lang === "ja";
  const w = fixed[lang];
  const notTried = (title: string): StepText => ({ mark: "not_yet", title, quiet: true, lines: [w.notTried] });
  const look = (title: string, ...lines: string[]): StepText => ({ mark: "look_at_this", title, quiet: false, lines });
  const fine = (title: string, ...lines: string[]): StepText => ({ mark: "normal", title, quiet: false, lines });
  const notDocumented = (detail: string) =>
    ja ? `返事が Blackmagic の REST API の文書の形と違います（${detail}）。` : `The answer was not in the shape of Blackmagic's REST API document (${detail}).`;

  if (trial === null) return [notTried(ja ? `${address} へのつながり` : `Connection to ${address}`), notTried(w.restApi), notTried(w.streamState)];

  let reach: StepText;
  switch (trial.reach.kind) {
    case "reached":
      reach = fine(ja ? `${address} に届きました` : `Reached ${address}`, ja ? "ポート 80 から返事がありました。" : "Port 80 answered.");
      break;
    case "no_connection":
      reach = look(
        ja ? `${address} につながりません` : `Could not connect to ${address}`,
        ja ? `ポート 80。OS の答え：${trial.reach.detail}` : `Port 80. The system said: ${trial.reach.detail}`,
        ja
          ? "本体の電源が切れているのか、アドレスが違うのか、ネットワークの途中で止まっているのかは、Liveperch には分かりません。"
          : "Liveperch cannot tell whether the unit is off, the address is wrong, or something on the network is in the way.",
      );
      break;
    case "no_reply":
      reach = look(
        ja ? `${address} から返事がありません` : `No answer from ${address}`,
        ja
          ? "3秒以内に何も返ってきませんでした。本体まで届いたかどうかは、Liveperch には分かりません。"
          : "Nothing came back within 3 seconds. Liveperch cannot tell whether it reached the unit.",
      );
      break;
  }

  let rest: StepText;
  const asked = ja ? "製品名を尋ねました。" : "Asked for the product name.";
  switch (trial.rest_api.kind) {
    case "not_tried":
      rest = notTried(w.restApi);
      break;
    case "answered": {
      const p = trial.rest_api.product;
      const product = p.product_name ?? (ja ? "製品名は返りませんでした" : "No product name returned");
      const version = p.software_version
        ? ja
          ? `ソフトウェア ${p.software_version}`
          : `software ${p.software_version}`
        : ja
          ? "ソフトウェアのバージョンは返りませんでした"
          : "no software version returned";
      rest = fine(ja ? "REST API から返事がありました" : "The REST API answered", ja ? `${product}、${version}。` : `${product}, ${version}.`);
      break;
    }
    case "answered_without_product":
      rest = fine(
        ja ? "REST API から返事がありました" : "The REST API answered",
        ja ? `${asked}返事は 501 Not Implemented で、製品名は分かりません。` : `${asked} The answer was 501 Not Implemented, so the product name is not known.`,
      );
      break;
    case "status": {
      const { code, reason } = trial.rest_api;
      rest = look(
        ja ? "REST API から返事がありません" : "The REST API did not answer",
        ja ? `${asked}返事は ${answer(code, reason)} でした。` : `${asked} The answer was ${answer(code, reason)}.`,
        code === 404
          ? ja
            ? "Liveperch は REST API で読みます。REST API は、Blackmagic がソフトウェア 3.4 で足したものです。アドレスを確かめるか、Blackmagic のユーティリティで本体を更新してください。Liveperch は本体の更新も設定の変更もしません。"
            : "Liveperch reads through the REST API, which Blackmagic added in software 3.4. Check the address, or update the unit with Blackmagic's own utility. Liveperch does not update or change units."
          : ja
            ? "この返事が本体で何を意味するのかは、Liveperch には分かりません。"
            : "Liveperch does not know what this answer means on this unit.",
      );
      break;
    }
    case "not_readable":
      rest = look(
        ja ? "REST API の返事を読み取れません" : "Could not read the REST API's answer",
        asked + (ja ? "" : " ") + notDocumented(trial.rest_api.detail),
        ja ? "アドレスを確かめてください。別の機器かもしれません。" : "Check the address: it may be another device.",
      );
      break;
  }

  let stream: StepText;
  const cannot = ja ? "配信の状態を読めません" : "Could not read the stream state";
  switch (trial.stream.kind) {
    case "not_tried":
      stream = notTried(w.streamState);
      break;
    case "read":
      stream = fine(
        ja ? "配信の状態を読めました" : "Read the stream state",
        ja ? `本体の状態は ${trial.stream.status} です。` : `The unit says ${trial.stream.status}.`,
      );
      break;
    case "status":
      stream = look(cannot, ja ? `返事は ${answer(trial.stream.code, trial.stream.reason)} でした。` : `The answer was ${answer(trial.stream.code, trial.stream.reason)}.`);
      break;
    case "not_readable":
      stream = look(cannot, notDocumented(trial.stream.detail));
      break;
    case "no_connection":
      stream = look(cannot, ja ? `つながりが切れました。OS の答え：${trial.stream.detail}` : `The connection failed. The system said: ${trial.stream.detail}`);
      break;
    case "no_reply":
      stream = look(cannot, ja ? "3秒以内に返事がありませんでした。" : "No answer within 3 seconds.");
      break;
  }
  return [reach, rest, stream];
}

function addressRefusal(lang: Lang, refusal: AddressRefusal, typed: string): string {
  const ja = lang === "ja";
  switch (refusal) {
    case "empty":
      return ja ? "本体の IP アドレスを書いてください。" : "Write the unit's IP address.";
    case "name":
      return ja
        ? "名前では登録できません。192.168.1.20 のような IP アドレスを書いてください。Liveperch は名前を引きません。"
        : "Names are not accepted. Write the IP address, such as 192.168.1.20. Liveperch does not look names up.";
    case "not_an_address":
      return ja
        ? "IP アドレスではありません。http:// やポート番号を付けずに、アドレスだけを書いてください。"
        : "This is not an IP address. Write only the address, without http:// or a port.";
    case "outside_lan":
      return ja
        ? `${typed.trim()} は LAN の外のアドレスです。Liveperch が読むのは、LAN の中のアドレスだけです（10.x、172.16〜31.x、192.168.x、169.254.x、IPv6 の fc00::/7）。`
        : `${typed.trim()} is outside the LAN. Liveperch reads only addresses inside the LAN (10.x, 172.16–31.x, 192.168.x, 169.254.x, IPv6 fc00::/7).`;
    case "ipv6_link_local":
      return ja ? "IPv6 のリンクローカルアドレス（fe80::）は、いまは登録できません。" : "IPv6 link-local addresses (fe80::) are not accepted for now.";
    case "ipv4_as_ipv6":
      return ja
        ? "IPv6 の形で書かれた IPv4 アドレスです。192.168.1.20 のように、IPv4 の形で書いてください。"
        : "This is an IPv4 address written as IPv6. Write it as IPv4, such as 192.168.1.20.";
  }
}

/** Why a change was not made. `typed` is what was in the IP address box. */
export function refusedText(lang: Lang, refused: Refused, typed: string, max: number): string {
  const ja = lang === "ja";
  switch (refused.kind) {
    case "address":
      return addressRefusal(lang, refused.refusal, typed);
    case "register":
      return refused.refusal === "full"
        ? fixed[lang].full(max)
        : ja
          ? "このアドレスはほかの本体で登録しています。"
          : "Another unit already has this address.";
    case "file_not_read":
      return ja
        ? "起動したときに本体の登録のファイルを読めなかったため、Liveperch はこのファイルを変えません。"
        : "The file of units could not be read when Liveperch started, so Liveperch does not change it.";
    case "not_saved":
      return ja ? `保存できませんでした：${refused.detail}` : `Could not save: ${refused.detail}`;
    case "gone":
      return ja ? "この本体は外されています。" : "This unit has been removed.";
    case "tray_not_shown":
      // Only from the notices screen (Notices.tsx), never from the units screen.
      return ja ? `トレイの印を出せませんでした：${refused.detail}` : `The tray mark could not be shown: ${refused.detail}`;
    case "no_record":
    case "record_not_read":
      // Only from the record screen, never from the units screen: its own words.
      return recordRefused(lang, refused);
    case "not_checked":
      // Only from the self-check screen (Check.tsx), never from the units screen.
      return ja ? "自己点検がまだ終わっていません。" : "The self-check has not been made yet.";
    case "not_now":
    case "no_release":
    case "not_opened":
      // Only from the update screen (Update.tsx, its own words), never from the units screen.
      return ja ? "いまはできません。" : "Not possible now.";
  }
}

/** Under a refused address of a saved unit: the unit is still read at its saved address. */
export function stillReading(lang: Lang, address: string): string {
  return lang === "ja" ? `いまも ${address} を読んでいます。` : `Liveperch still reads ${address}.`;
}

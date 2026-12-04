<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../assets/logo/logo-on-dark.svg">
    <img src="../../assets/logo/logo-on-light.svg" height="64" alt="Liveperch">
  </picture>
</p>

**Blackmagic の配信用エンコーダーを、読むだけで見張るソフト。** LAN の中の Web Presenter HD / 4K、Streaming Encoder HD / 4K のそばに止まって状態を読み、キャッシュが増え始めたかを見せます。

[紹介のページ](https://kajisho5.github.io/Liveperch/ja/) · [ダウンロード](https://github.com/kajisho5/Liveperch/releases) · [説明書](manual.md) · [設計書](../design.ja.md) · [ロードマップ](../../ROADMAP.md) · [English](../../README.md)

> **いまの状態：試作のバージョン（0.2.0）です。実機ではまだ試していません。**
> いままでに動かした相手は、Blackmagic の文書のとおりに返事をする作り物のサーバーだけです。知らせの数字は仮の値です。Windows のインストーラーには署名をしていません。Mac の `.dmg` は、0.2.0 の次のバージョンから署名と Apple の公証があります。何を確かめて、何を確かめていないかは、[説明書](manual.md#確かめたこと確かめていないこと)にまとめています。

![Liveperch の窓。本体からたまり場を通って配信先へ線が伸び、その下にビットレートとキャッシュのグラフがある](../screenshots/18/main-ja.png)

<sub>作り物の本体を読んでいる窓です。数字はテスト用のサーバーのもので、実機の数字ではありません。</sub>

## ダウンロード

[リリースのページ](https://github.com/kajisho5/Liveperch/releases)から受け取ります。Windows（64ビット）は `Liveperch_<バージョン>_x64-setup.exe`、Apple シリコンの Mac は `Liveperch-<バージョン>.dmg` です（0.2.0 だけは `Liveperch_0.2.0_aarch64.dmg`）。Intel の Mac 用はまだありません。署名のないものの開き方は、[説明書](manual.md#入れ方と開き方)にあります。

## 何をするソフトか

- 本体から、1秒ごとに4つを読みます。状態（Idle、Connecting、Streaming、Flushing、Interrupted）、ビットレート、キャッシュの使用率、配信の経過時間です。
- ビットレートとキャッシュを、同じ時間の軸に並べて描きます。
- キャッシュが増え始めたときと、本体の状態が Interrupted になったときに知らせます。
- 配信ごとに記録を残します。CSV か、印刷できる HTML の報告に書き出して、何時に何が起きたかをお客さんに説明できます。

## 決してしないこと

- **本体を変えない。** 配信の開始も停止も、設定の変更もしません。送るのは読み取りの要求だけです。
- **配信キーを読まない。** 配信キーが入っている本体の設定は、尋ねません。
- **ほかと通信しない。** 相手は、IP アドレスで登録した LAN の中の本体だけです。利用状況も送りません。ただ1つの例外は新しいバージョンの確認です。入にしたときだけ、1日1回まで、どの本体も配信していないときだけ、GitHub に1つ問い合わせます。何も受け取りません（[説明書](manual.md#新しいバージョン)）。
- **推測で埋めない。** 数字は「読めた」か「読めなかった」のどちらかです。読めない本体を、正常とは出しません。
- **数字を言いすぎない。** 本体が返すビットレートが、エンコーダーが作った量なのか、回線へ出た量なのかを、Blackmagic の文書は定義していません。Liveperch は画面と報告にそう書き、ビットレートをキャッシュとあわせて読みます。

## 本体は別の LAN に置く

Blackmagic の REST API の文書には、認証についての記載がありません。その API には配信の開始と停止も入っています。本体と同じ LAN にいる機器からは、本体を操作できるおそれがあります。本体は配信の機器だけをつないだ LAN に置いてください（[説明書](manual.md#はじめる前に本体を置く-lan-を分ける)）。Liveperch はこれを防げません。Liveperch は読むだけです。

## 家族

Liveperch は、配信の現場で使うソフトの家族の4つめです。[Livecanary](https://github.com/kajisho5/Livecanary) は配信 PC と OBS を見張り、[Livecarrier](https://github.com/kajisho5/Livecarrier) は送り、[Livenest](https://github.com/kajisho5/Livenest) は PC を整えます。

## Blackmagic Design とは無関係です

Liveperch は独立したソフトです。Blackmagic Design との提携、承認、サポートはありません。Web Presenter と Streaming Encoder は Blackmagic Design の製品です。

## ライセンス

MIT。[LICENSE](../../LICENSE) を見てください。使っている部品とそのライセンスは、アプリの「このアプリについて」の画面と、インストーラーがアプリといっしょに入れる [THIRD-PARTY-LICENSES.txt](../../src-tauri/licenses/THIRD-PARTY-LICENSES.txt) にあります。

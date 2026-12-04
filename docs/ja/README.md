<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../assets/logo/logo-on-dark.svg">
    <img src="../../assets/logo/logo-on-light.svg" height="64" alt="Liveperch">
  </picture>
</p>

**Blackmagic の配信用エンコーダーを、読むだけで見張るソフト。** LAN の中の Web Presenter HD / 4K、Streaming Encoder HD / 4K のそばに止まって状態を読み、キャッシュが増え始めたかを見せます。

[設計書](../design.ja.md) · [ロードマップ](../../ROADMAP.md) · [画面の見本](../design/screens/) · [English](../../README.md)

> **いまの状態：作っている途中です。配っているものはありません。**
> 設計書、見た目、ロゴは 2026-12-04 に承認され、同じ日に作り始めました。いまのアプリは空の窓を開くだけで、本体はまだ読みません。

![Liveperch の画面の見本。本体からたまり場を通って配信先へ線が伸び、その下にビットレートとキャッシュのグラフがある](../design/screens/P7-Japanese.png)

<sub>これは設計の見本で、実際の画面ではありません。いまのアプリにはまだこの画面はありません。中の数字は作り物です。</sub>

## 何をするソフトか

- 本体から、1秒ごとに4つを読みます。状態（Idle、Connecting、Streaming、Flushing、Interrupted）、ビットレート、キャッシュの使用率、配信の経過時間です。
- ビットレートとキャッシュを、同じ時間の軸に並べて描きます。
- キャッシュが増え始めたときと、本体の状態が Interrupted になったときに知らせます。
- 記録を残します。あとで書き出して、何時に何が起きたかをお客さんに説明できます。

## 決してしないこと

- **本体を変えない。** 配信の開始も停止も、設定の変更もしません。送るのは読み取りの要求だけです。
- **配信キーを読まない。** 配信キーが入っている本体の設定は、尋ねません。
- **ほかと通信しない。** 相手は、IP アドレスで登録した LAN の中の本体だけです。利用状況も送りません。
- **推測で埋めない。** 数字は「読めた」か「読めなかった」のどちらかです。読めない本体を、正常とは出しません。
- **数字を言いすぎない。** 本体が返すビットレートが、エンコーダーが作った量なのか、回線へ出た量なのかを、Blackmagic の文書は定義していません。Liveperch は画面と報告にそう書き、ビットレートをキャッシュとあわせて読みます。

## 家族

Liveperch は、配信の現場で使うソフトの家族の4つめです。[Livecanary](https://github.com/kajisho5/Livecanary) は配信 PC と OBS を見張り、[Livecarrier](https://github.com/kajisho5/Livecarrier) は送り、[Livenest](https://github.com/kajisho5/Livenest) は PC を整えます。

## Blackmagic Design とは無関係です

Liveperch は独立したソフトです。Blackmagic Design との提携、承認、サポートはありません。Web Presenter と Streaming Encoder は Blackmagic Design の製品です。

## ライセンス

MIT。[LICENSE](../../LICENSE) を見てください。

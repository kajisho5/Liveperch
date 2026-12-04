# 画面の撮影（窓の中身の確認用）

見本と同じ場面を作り物の本体（`fake-unit`）で流し、窓の中身を撮影します。製品には入りません。

1. 場面を流します。8つの場面を同時に、10分ほど流します。各場面の最後の状態が指定したフォルダに JSON で残ります。

   ```bash
   cargo run -p liveperch-client --example screens -- /tmp/liveperch-scenes
   ```

2. 窓の中身を組み立てて、手元で開きます。

   ```bash
   npm run build
   ```

   ```bash
   npx vite preview --port 4173 --strictPort
   ```

3. 撮影します。英語と日本語の両方を撮ります。時計は日本時間に合わせます。

   ```bash
   node tools/screens/shoot.cjs /tmp/liveperch-scenes /tmp/liveperch-shots http://localhost:4173/ 1
   ```

4. 本体の登録の画面（#13）を撮ります。先に、作り物の本体を「試す」で読んだ結果を残します。そのあと、窓の中身を開いたまま撮影します。

   ```bash
   cargo run -p liveperch-client --example trials -- /tmp/liveperch-trials
   ```

   ```bash
   node tools/screens/shoot-units.cjs /tmp/liveperch-trials/trials.json /tmp/liveperch-shots http://localhost:4173/ 1
   ```

   「試す」の結果と、入れたアドレスを断るかどうかは、中核が決めたものをそのまま使います。

5. 知らせの画面（#14）を撮ります。設定は切から始め、入に切り替えた場面と、保存できなかった場面も撮ります。

   ```bash
   node tools/screens/shoot-notices.cjs /tmp/liveperch-shots http://localhost:4173/ 1
   ```

6. 記録の画面（#15）を撮ります。1で流した場面の記録から、中核が作る画面の中身、CSV、報告を残してから撮影します。

   ```bash
   cargo run -p liveperch-core --example history -- /tmp/liveperch-scenes/records/p4-flushing/*.jsonl /tmp/liveperch-history/p4-flushing 540
   ```

   ```bash
   cargo run -p liveperch-core --example history -- /tmp/liveperch-scenes/records/p8a-not-read/*.jsonl /tmp/liveperch-history/p8a-not-read 540
   ```

   ```bash
   node tools/screens/shoot-record.cjs /tmp/liveperch-history /tmp/liveperch-scenes /tmp/liveperch-shots http://localhost:4173/ 1
   ```

   先に `mkdir -p /tmp/liveperch-history` でフォルダを作っておきます。CSV（`p4-flushing-ja.csv` など）は、表計算ソフトで開いて確かめます。

7. 報告（#16）を開いて撮ります。6で書き出した報告（`p4-flushing-ja.html` など）をブラウザーで開き、画面と印刷のときの見た目を撮ります。宛先を空にしたときと、書き込んだときの両方を撮ります。A4 で印刷した PDF も残します。

   ```bash
   node tools/screens/shoot-report.cjs /tmp/liveperch-shots 1 /tmp/liveperch-history/p4-flushing-en.html /tmp/liveperch-history/p4-flushing-ja.html
   ```

   報告を開いたときにブラウザーが何かを読みに行ったら、その URL を出して失敗で終わります。

8. 「このアプリについて」の画面（#18）を撮ります。開いたとき、部品を選んだとき（キーボードでも動かします）、一覧のいちばん下までの3つです。

   ```bash
   node tools/screens/shoot-about.cjs /tmp/liveperch-shots http://localhost:4173/ 1
   ```

   一覧は `src-tauri/licenses/third-party.json` です。部品を変えたら、先に `python3 tools/licenses/collect.py` で作り直します。

9. 紹介のページ（#36）を撮ります。`site` で組み立てて手元で開き、英語と日本語を、パソコンとスマホの幅で撮ります。ほかのアドレスから何かを読み込んだら、その URL を出して失敗で終わります。

   ```bash
   (cd site && npm run build && npx astro preview --port 4321)
   ```

   ```bash
   node tools/screens/shoot-site.cjs /tmp/liveperch-shots http://localhost:4321/Liveperch/ 1
   ```

10. Liveperch 自身の知らせと自己点検の画面（#19）を撮ります。1で流した場面（Idle の `p13-idle` と、配信中の `p1-calm`）を使います。自己点検の結果と記録は、中核が送る形で撮影の側が作ります。

   ```bash
   node tools/screens/shoot-check.cjs /tmp/liveperch-scenes /tmp/liveperch-shots http://localhost:4173/ 1
   ```

   配信中に知らせが出たとき、Idle で出ないとき、画面を開いても記録が「見た」にならないとき、見たあとも知らせが残るときは、失敗で終わります。

11. 新しいバージョンを知らせる1行と、更新の画面（#19）を撮ります。1で流した場面（`p13-idle` と `p1-calm`）を使います。新しいバージョンのことは、アプリが送る形で撮影の側が作ります。GitHub には問い合わせません。

   ```bash
   node tools/screens/shoot-update.cjs /tmp/liveperch-scenes /tmp/liveperch-shots http://localhost:4173/ 1
   ```

   配信中に1行が出たとき、Idle で出ないとき、画面が窓より横に広がったときは、失敗で終わります。見本の `P15-UpdateLine.png` は `p15-line-newer`、`P16-Update.png` は `p16-update-newer` を2倍で撮ったものです。

- 撮影には Playwright を使います。`package.json` には入れていないので、使える環境で動かしてください。
- 窓とアプリの間のやり取り（Tauri）は、撮影のときだけ代わりの物に差し替えます。窓には、場面の JSON をそのまま渡します。
- 作り物の本体は 127.0.0.1 で待ち受けます。アプリは LAN の外のアドレスを読まないので、アプリでは開けません。撮影の場面は、テストのときだけ入る切り替え（`test-on-this-pc`）で読んでいます。
- 画面に出るアドレス（192.0.2.21 など）は、見本に合わせた文書用のアドレスです。実際に読んでいるのは 127.0.0.1 の作り物です。

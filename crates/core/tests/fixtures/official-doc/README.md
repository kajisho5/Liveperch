# 公式の文書から作った見本

実機の返事ではありません。公式の文書「Blackmagic Streaming REST API」（2026年1月、https://documents.blackmagicdesign.com/DeveloperManuals/RESTAPIBlackmagicWebPresenter.pdf ）の、項目ごとの例を組み合わせて作りました。

- 文書には、返事をまるごと書いた例がありません。項目ごとの例（`Idle`、`123456789`、`1280x720p30`、`1234`、`7`）を、文書の形に入れました
- 組み合わせは Liveperch が決めました。たとえば Idle の見本には `duration` を入れていません。文書に「Idle のときは無い」と書かれているためです
- `deviceName` の例は文書では `None` です。架空の名前（Example Live）に変えました
- WebSocket の見本は、文書の表（`type`、`data.action`、`data.property`、`data.value` など）から作りました。文書には WebSocket の URL も、届く文の実例もありません

M0（#3）で実機の返事を採ったら、`fixtures/` の下に実機の見本を足し、テストをそちらへ移します。

| ファイル | 中身 |
|---|---|
| `livestream-idle.json` | `GET /livestreams/0`、Idle。`duration` が無い |
| `livestream-streaming.json` | `GET /livestreams/0`、Streaming |
| `product.json` | `GET /system/product` |
| `notice-livestream.json` | WebSocket の `propertyValueChanged`（`/livestreams/0`） |
| `response-subscribe.json` | WebSocket の `subscribe` への返事 |

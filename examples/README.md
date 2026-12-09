# examples

| ファイル | 内容 |
|---|---|
| `hello.pbas` | 最小のプログラム |
| `fizzbuzz.pbas` | FOR / IF / MOD |
| `primes.pbas` | 配列・WHILE・OUT 引数 |
| `wordcount.pbas` | SPLIT・辞書・SORT・FORMAT$ |
| `structs.pbas` | STRUCT(値型)・REF・既定値・構造体の配列 |
| `errors.pbas` | TRY / CATCH / THROW・ネスト・伝播 |
| `gosub.pbas` | GOTO / GOSUB / RETURN |
| `ball.pbas` | 仕様書のサンプル(跳ね返るボール) |
| `shapes.pbas` | 描画命令。`--screenshot` で PNG を保存 |
| `lifecycle.pbas` + `lifecycle.script` | タッチ入力と ON PAUSE / RESUME / BACK |
| `calculator/` | 電卓(四則演算・累乗 `^`・括弧・`%`・平方根・三角関数・π・メモリー・履歴。式の評価は再帰下降パーサ `calc.pbas`) |
| `callbacks.pbas` | コールバック方式の UI(`ON CLICK` / `ON CHANGE` / `ON SUBMIT`) |
| `uidemo/` | UI 部品(ボタン・入力ボックス・ダイアログ)のデモ |
| `tetris/` | テトリス(ロジックは `logic.pbas` に分離、タッチ操作・ゴースト・ネクスト・レベル・ベスト保存) |
| `tapbubbles/` | USE・STRUCT・タッチ・PREF を使ったゲーム(プロジェクト形式) |

```
pocbc run examples/fizzbuzz.pbas
pocbc run --frames 60 --fast --screenshot ball.png examples/ball.pbas
pocbc run --fast --script examples/lifecycle.script examples/lifecycle.pbas
cd examples/tapbubbles && pocbc run --fast --frames 600 --script input.script
cd examples/calculator && pocbc run --web              # ブラウザで電卓(キーボードでも入力できる)
cd examples/uidemo && pocbc run --web                  # ブラウザで UI デモ
cd examples/tetris && pocbc run                       # 画面をマウス/タッチ相当で操作するには Android ホストへ
```

`expected/` は `cargo test` が照合する期待出力です。

# pocbc — PocketBasic 処理系

PocketBasic 言語仕様書 v0.2 の実装です(Rust、外部クレート依存なし)。

```
pocbc new myapp        # プロジェクト作成
cd myapp
pocbc run              # PC上で実行
pocbc build            # build/<名前>.pbc を生成
pocbc pack             # build/<名前>.zip を書き出し
```

`run` のオプション: `--frames N`(VSYNC N回で正常終了)、`--fast`(待たない)、`--gfx-log`(描画・音・UI命令を標準エラーに出力)、`--no-watchdog`。

## 実装範囲(v0.2 時点)

実装済み: 字句・構文(第3〜10章)、型サフィックス、配列、STRUCT(値型)、辞書、制御構文、関数(OUT / REF / 既定値 / 再帰)、
TRY/CATCH/THROW、USE と名前空間、ユーザー定数、OPTION STRICT、PREF とファイル、文字列・数学・時間・配列・辞書の標準命令、
実行時制限値(第19章のうち呼び出し深さ・配列・辞書・文字列・5秒強制停止・100ms警告)、CLI。

## 既知の差分・未実装

- `.pbc` は PBC1 ヘッダ付きのコンテナで、中身は解決済みのソース束です。実行は構文木を直接評価するため、スタックマシンのバイトコードVM(第14章)は未実装です。
- 描画・スプライト・サウンド・UI・タッチ/センサーは CLI ホストでは何もしません(入力は常に無入力)。wgpu、Android/iOS ホスト、専用エディタは含みません。
- `OPTION STRICT` の宣言チェックは、ビルド時ではなく実行時に最初に使われた時点で行います。
- メモリ上限(128MB / `#E_MEMORY`)は配列・辞書・文字列の個別上限のみ。`--warn-cycles` は受け付けるだけで、サイクル検出は v1.1 の予定です。
- 実数 → 整数の代入は切り下げ(FLOOR)です。設定ファイルは `pocketbasic.toml`(`pocbc.toml` も可)。

## テスト

`cargo test`(`tests/cases/*.pbas` と `.out` / `.err` の期待出力、CLI の統合テスト)。

# pocbc — PocketBasic 処理系

[![CI](https://github.com/rimsky-yamatov/pocbc/actions/workflows/ci.yml/badge.svg)](https://github.com/rimsky-yamatov/pocbc/actions/workflows/ci.yml)

PocketBasic 言語仕様書 v0.2 の実装です(Rust、外部クレート依存なし)。

```
pocbc new myapp        # プロジェクト作成
cd myapp
pocbc run              # PC上で実行
pocbc build            # build/<名前>.pbc を生成
pocbc dump build/myapp.pbc   # .pbc の中身を表示
pocbc pack             # build/<名前>.zip を書き出し
pocbc android          # Android の Gradle プロジェクトを生成(APK は gradle で)
pocbc icon             # ランチャーアイコンの下書きを assets/icon.png に生成
```

スマホ向けのプログラムも、PC のブラウザで遊べます: `pocbc run --web`(例: `cd examples/tetris && pocbc run --web`)。

![TapBubbles](docs/tapbubbles.png) ![Tetris](docs/tetris.png) ![Calculator](docs/calculator.png)

## run のオプション

| オプション | 内容 |
|---|---|
| `--frames N` | VSYNC を N 回通ったら正常終了 |
| `--fast` | VSYNC / WAIT で待たない |
| `--web [PORT]` | ブラウザで遊ぶ(`http://127.0.0.1:PORT/`、既定 8080)。マウス/タッチ/キーボード対応 |
| `--script FILE` | タッチ・ON PAUSE/RESUME/BACK などの入力を再現([形式](src/script.rs)) |
| `--screenshot F` | 終了時の画面を PNG(`.ppm` なら PPM)で保存 |
| `--gfx-log` | 描画・音・UI 命令を標準エラーに出力 |
| `--warn-cycles` | 配列・辞書の循環参照を警告 |
| `--no-watchdog` | 5 秒の強制停止を無効化 |

## 実装範囲

実装済み(仕様書の章):

- 3〜10: 字句・型サフィックス・演算子・配列・STRUCT(値型)・辞書・制御構文・関数(OUT / REF / 既定値 / 再帰)
- 11: `ON PAUSE / RESUME / BACK`(`--script` で発火)、`XSCREEN`、`VSYNC`
- 12: 標準ライブラリ(文字列・数学・時間・配列・辞書・`PREF`・ファイル・タッチ/キー/加速度入力・描画)
- 13: `TRY / CATCH / THROW` とエラー定数
- 14: `.pbc` バイナリ形式(ヘッダ・定数プール・関数テーブル・コード・行番号)、参照カウント相当の挙動と `--warn-cycles`
- 15: `USE`(名前空間・衝突/循環のビルドエラー)、`pocketbasic.toml`
- 16(CLI 部分): `new / run / build / pack / dump / android / icon`、PC のブラウザで遊べる `run --web`
- 17: Android 配布(Kotlin ホスト + JNI。`pocbc android` で Gradle プロジェクトを生成、APK/AAB は gradle)。ランチャーアイコンは `pocketbasic.toml` の `icon = "assets/icon.png"`(正方形の PNG、48〜1024 px)で指定、未指定ならアプリ名から自動生成。詳細は [android/README.md](android/README.md)
- 19: 実行時制限値(深さ・配列・辞書・文字列・5 秒強制停止・100ms 警告・メモリ 128MB)
- `OPTION STRICT` はビルド時に未宣言変数を検出

制限事項:

- 実行は構文木の評価です。`.pbc` は構文木のバイナリ表現で、スタックマシン VM(第14章の命令列)ではありません。
- スプライト(`SPSET` など)と UI 部品(`UIBUTTON` など)は未実装です。`BEEP` / `SEPLAY` / `BGMPLAY` / `DIALOG` は Android ホストでだけ鳴ります(CLI では何もしません)。
- Android ホストは Kotlin の `SurfaceView` にソフトウェアフレームバッファを描く方式で、wgpu は使っていません。iOS ホスト(C ABI は共通で利用可)とアプリ内エディタは含みません。
- Android アプリのビルドは Android SDK / NDK が必要で、この開発環境では実機・エミュレータでの動作確認をしていません(CI がビルドまで検証)。
- 描画は CPU のフレームバッファで、文字は 5x7 の簡易フォント(英数字と記号)です。
- 実数 → 整数の代入は切り下げ(FLOOR)。設定ファイルは `pocketbasic.toml`(`pocbc.toml` も可)。

## examples

[examples/](examples/README.md) を参照。`tapbubbles/` は USE・STRUCT・タッチ・PREF を使うゲームです。

## 開発

```
cargo test        # tests/cases の .pbas と .out/.err、CLI・.pbc・入力・描画の統合テスト
```

CI は Linux / macOS / Windows と MSRV(Rust 1.75)で `cargo build` / `cargo test` を実行します。

## リリース

`Cargo.toml` の `version` と [CHANGELOG.md](CHANGELOG.md) を更新してコミットし、`v<version>` のタグを push すると、
GitHub Actions が 5 ターゲット(Linux x86_64 / aarch64、macOS x86_64 / aarch64、Windows x86_64)のバイナリをビルドし、
GitHub Release を自動作成します。

```
git tag v0.2.0
git push origin v0.2.0
```

## ライセンス

MIT

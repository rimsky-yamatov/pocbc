# 開発に参加する

バグ報告・サンプルの追加・機能の提案を歓迎します。Issue か Pull Request で気軽にどうぞ。

## ビルドとテスト

Rust 1.75 以上が必要です(外部クレートはありません)。

```
cargo build
cargo test              # 単体・統合テストと、ドキュメント内のコード例の実行
cargo run -- run examples/fizzbuzz.pbas
```

`cargo test` が緑であることが、Pull Request の最低条件です。CI(Linux / macOS / Windows と Rust 1.75、Android のビルド)も同じものを回します。

## ドキュメント(GitHub Pages)

`docs/` は GitHub Pages の公開フォルダです(リポジトリの Settings → Pages → Build and deployment → "Deploy from a branch" → Branch `main` / `/docs`)。
各ページの先頭には `layout: page` と `title` の front matter が必要で、`docs/_config.yml` の `header_pages` に載せるとナビゲーションに出ます(テストが確認します)。
`docs/reference.md` は `src/builtin_table.rs` から自動生成されます。命令を足したら `cargo run -- doc > docs/reference.md` で更新してください(古いとテストが落ちます)。

## ソースの構成

| ファイル | 役割 |
|---|---|
| `src/lexer.rs` `parser.rs` `ast.rs` | 字句解析・構文解析・構文木 |
| `src/strict.rs` | `OPTION STRICT` のビルド時チェック |
| `src/interp.rs` | インタプリタ本体(モジュール・スコープ・文・式・関数呼び出し) |
| `src/builtins.rs` | 標準ライブラリ(`match` の 1 アームが 1 命令) |
| `src/value.rs` | 実行時の値、挿入順を保つ辞書 |
| `src/gfx.rs` | CPU フレームバッファ・5×7 フォント・PNG 書き出し・既定アイコン |
| `src/ui.rs` | UI 部品(ボタン・文字・入力ボックス・ダイアログ) |
| `src/bytecode.rs` | `.pbc` バイナリ形式 |
| `src/project.rs` | `pocketbasic.toml`・USE の解決・ZIP |
| `src/host.rs` `ffi.rs` `web.rs` | ホスト抽象、C ABI / JNI、ブラウザ用 HTTP ホスト |
| `src/androidgen.rs` + `android/template/` | Android プロジェクトの生成と Kotlin ホスト |
| `src/main.rs` | CLI |

ホストは `Host` トレイト(`host.rs`)を実装して、`VSYNC` のたびにフレームを受け取り、入力を返します。
Android(`ffi.rs` + Kotlin)とブラウザ(`web.rs`)は同じ C ABI を使います。

## テスト

- `tests/cases/*.pbas` … 1 ファイルのプログラム。`.out`(標準出力)と `.err`(エラー)が期待値です。
- `tests/run.rs` … CLI・`.pbc`・入力スクリプト・描画・Android 生成・サンプルの通しテスト。
- `tests/ui.rs` `tests/ffi.rs` `tests/web.rs` … UI 部品、C ABI(Android と同じ手順)、ブラウザ用ホスト。
- `tests/docs.rs` … README と `docs/` の ` ```basic ` を実際に実行し、リンク切れも調べます。コード例を載せるときは、そのまま動くものにしてください(断片は ` ```bas `)。
- 入力が必要なものは `pocbc run --script` の入力スクリプトで再現します(形式は `src/script.rs`)。

標準ライブラリの命令を足すときは、`builtins.rs` に 1 アームを足し、`src/builtin_table.rs` に名前・命令か関数か・書式・説明を足し(テストが両者の一致を確かめます)、`tests/cases` にケースを足し、`docs/reference.md` を再生成してください。

## コミット

履歴をたどれるよう、1 つのコミットは 1 つの変更にします。メッセージは `種別(範囲): 内容` の形です(例: `feat(ui): ダイアログを追加`、`fix(web): …`、`test(…)`、`docs(…)`、`ci(…)`)。
機能の実装・配線・テストは分けると読みやすくなります。

## リリース

1. `Cargo.toml` の `version` を上げ、`CHANGELOG.md` に項を足してコミットする。
2. タグを打って push する。

```
git tag v0.3.0
git push origin v0.3.0
```

タグが `Cargo.toml` の version と一致していることを確認してから、GitHub Actions が Linux(x86_64 / aarch64)・macOS(Intel / Apple Silicon)・Windows のバイナリをビルドします。
Android 用のネイティブライブラリ(jniLibs の zip)とサンプルの APK は、成功したときだけ添付されます(失敗してもバイナリのリリースは公開されます)。

## ライセンス

貢献された内容は [MIT ライセンス](LICENSE) で公開されます。

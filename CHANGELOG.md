# Changelog

## [0.4.0]

言語仕様 v0.3(docs/spec.md)。仕様の空白を補い、規則に一貫性を持たせた(破壊的変更あり。移行は仕様の付録 A)。

### 追加
- コールバック: `ON CLICK / CHANGE / SUBMIT id CALL 関数`(UI 部品)。ライフサイクル(`ON PAUSE / RESUME / BACK`)と同じ書き方で、外すときは `OFF`。サンプル `callbacks`
- `PREFSET`(設定の書き込み)
- ドキュメントを GitHub Pages 用に再構成(`docs/`: 言語ガイド・言語仕様 v0.3・UI 部品・Android・自動生成の命令リファレンス)
- 組み込み命令の一覧表(`src/builtin_table.rs`)を単一の情報源にし、実装・リファレンスとの一致をテストで確認

### 変更(破壊的)
- 組み込みの名前・予約語を、変数・関数・構造体・引数・定数の名前に使うとビルドエラー
- 命令(値を返さない `DEF`、`GCLS` などの組み込み命令)を式の中で使うとエラー。関数かどうかは定義の形で決まる
- 引数のない組み込み関数にも `()` が必要(`MAINCNT` → `MAINCNT()`)
- `OUT` を使う `DEF` が `RETURN 値` を返すとビルドエラー
- 配列・辞書・構造体の `==` / `!=` は値で比較する(以前はエラー)
- `ON` は、関数が未定義・引数の数が違うと登録時にエラー


## [0.3.1]

### 追加
- UI 部品: `UIBUTTON` / `UITEXT` / `UIINPUT` / `UIPRESSED` / `UISUBMIT` / `UIVALUE$` / `UISET` / `UIENABLE` / `UIFOCUS` / `UICLR` / `DIALOG` / `UIDIALOG`。ランタイムが描画と入力を処理するので、CLI・ブラウザ・Android で同じに動く。Android は入力ボックスでソフトキーボードを出す。サンプル `uidemo`
- ドキュメント: 外部向けの README(日本語 / English)、言語ガイド `docs/language.md`、UI リファレンス `docs/ui.md`、`CONTRIBUTING.md`。コード例とリンクはテストで検証する
- `KEYBOARD()` は 1 文字の英字を大文字で返す(入力ボックスには打った文字がそのまま入る)
- リリースと CI の APK ビルドに `uidemo` を追加。リリースのアーカイブに英語版 README と `docs/` を含める

### 変更
- `DIALOG` は Android の Toast ではなく、ランタイムが描くダイアログになった(どのホストでも同じ表示)

## [0.3.0]

### 追加
- アプリアイコン: `pocketbasic.toml` の `icon`(正方形の PNG)で指定。未指定ならアプリ名から自動生成。`pocbc icon` で下書きを作成。Android の mipmap として生成される
- `pocbc run --web [PORT]`: PC のブラウザで遊べる(canvas 描画・マウス/タッチ・キーボード・タブの表示/非表示を ON PAUSE/RESUME に対応)。標準ライブラリのみで実装
- 名前空間付きの関数をコマンド形式(`U.SHOW 1, "A"`)で呼べる
- tetris にキーボード操作(矢印 / WASD / Space)
- サンプル `calculator`(四則演算・累乗・括弧・%・平方根・三角関数・π・メモリー・履歴、タッチとキーボード対応。式評価は PocketBasic で書いた再帰下降パーサ)
- `GPRINT x, y, text, color, scale` で文字の拡大、フォントに `^ ~ | { } \\` を追加
- リリースと CI で `tapbubbles` / `tetris` / `calculator` の APK をビルド

### 修正
- `pocketbasic.toml` の `screen` が論理解像度の既定として使われていなかった(ホストの画面サイズが最初の VSYNC で 360x640 に戻っていた)

## [0.2.4]

### 変更
- リリースに `tetris` のデバッグ APK(`tetris-<tag>-debug.apk`)も添付する。CI でも tetris の APK をビルドして検証する

## [0.2.3]

### 追加
- サンプル `tetris`(7種のミノ・回転と壁蹴り・ゴースト・ネクスト・ライン消去・レベルによる加速・ベスト保存・ゲームオーバーとリスタート)。ロジックは `logic.pbas` に分け、盤面・衝突・ライン消去の単体テストを追加

## [0.2.2]

### 変更
- サンプル `tapbubbles` を終わらないゲームにした(ライフ3・ゲームオーバー・タップでリスタート・ベストスコアを `PREF` に保存)。以前は300フレーム(約5秒)で `MAIN` が終わり、仕様どおりアプリが閉じていた

## [0.2.1]

CI で見つかった問題の修正リリース(機能の変更なし)。

### 修正
- `android_project_generation` テストが git 管理外の空ディレクトリに依存していた
- clippy の `not_unsafe_ptr_arg_deref` で CI が失敗していた(C ABI の不透明ハンドル)
- Windows で bin と lib の `.pdb` が衝突する警告。ライブラリ crate 名を `pocbc_core` に変更(Android のネイティブライブラリは `libpocbc_core.so`)
- Android の CI で `setup-android` が失敗していた。ランナーの SDK を使い、ライセンス同意・プラットフォーム・NDK を `sdkmanager` で用意する
- Android ジョブが失敗してもバイナリのリリースは公開する(Android 成果物は成功時のみ添付)

## [0.2.0]

PocketBasic 言語仕様書 v0.2 の最初の実装。

### 追加
- 字句・構文解析、型サフィックス、配列、STRUCT(値型)、辞書(挿入順)、制御構文、関数(OUT / REF / 既定値 / 再帰)、TRY/CATCH/THROW、USE と名前空間、ユーザー定数、OPTION STRICT(ビルド時チェック)
- 標準ライブラリ(文字列・数学・時間・配列・辞書・PREF・ファイル)
- 実行時制限値: 呼び出し深さ 2000、配列 / 辞書 / 文字列の上限、メモリ 128MB(`#E_MEMORY`)、5 秒の強制停止と 100ms 警告
- ソフトウェアフレームバッファによる描画(点・線・矩形・円・文字)と `--screenshot`(PNG / PPM)
- 入力スクリプト `--script`(タッチ・ON PAUSE / RESUME / BACK・キー・加速度)
- `.pbc` バイナリ形式(定数プール・関数テーブル・コード・行番号デバッグ情報)と `pocbc dump`
- `--warn-cycles`(配列・辞書の循環参照の警告)
- CLI: `pocbc new / run / build / pack / dump`
- Android ホスト: ホスト抽象(`Host`)、C ABI / JNI(`src/ffi.rs`)、Kotlin アプリのテンプレート、`pocbc android`
- CI(Linux / macOS / Windows、MSRV 1.75、Android ビルド)とタグ push による自動リリース(jniLibs とサンプル APK を添付)

### 既知の制限
- 実行は構文木の評価で、スタックマシン VM ではありません(`.pbc` は構文木のバイナリ表現)
- スプライト・UI 部品は未実装、サウンドは Android ホストのみ。wgpu / iOS ホスト / 専用エディタは含みません
- Android ホストは実機・エミュレータでの動作を未確認(CI でビルドのみ検証)

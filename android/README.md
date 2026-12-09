# Android ホスト

利用者向けの手順は [docs/android.md](../docs/android.md) にあります。このファイルはホストの作りの説明です。

PocketBasic のコア(Rust)を JNI 経由で呼ぶ Kotlin アプリのテンプレートです(仕様書 第2章・第17章)。

```
 Kotlin (dev.pocbc.runtime)                      Rust (libpocbc_core.so)
 ┌────────────────────────────┐   JNI    ┌───────────────────────────────────┐
 │ MainActivity   ライフサイクル │ ───────▶ │ src/ffi.rs   pocbc_* / Java_…     │
 │ PocketBasicView 描画・タッチ │ ◀─────── │   └ ワーカースレッドでインタプリタ実行 │
 │ Sound          音・Toast    │ 直接バッファ│ src/host.rs  VSYNC でフレームを渡す │
 └────────────────────────────┘          └───────────────────────────────────┘
```

- インタプリタは専用スレッドで動き、`VSYNC n` のたびにフレームバッファをホストへ渡して、画面の更新(Choreographer)を `n` 回待ちます。アプリがバックグラウンドへ行くと更新が止まり、プログラムも止まります。
- タッチは論理座標へ変換して渡します(最大10点、レターボックスで縦横比を維持)。
- `ON PAUSE` / `ON RESUME` は Activity の `onPause` / `onResume` で、`ON BACK` は戻る操作で呼ばれます。`ON BACK` が 0 を返す(または未登録)とアプリは終了します。
- `SAFEAREA` はウィンドウインセットを論理座標に換算して返します。`PRINT` の出力は Logcat(タグ `PocketBasic`)へ出ます。
- `BEEP` / `SEPLAY` / `BGMPLAY` / `BGMSTOP` / `VOLUME` は `Sound.kt` が処理します。音声ファイルは `assets/` から読みます。
- UI 部品(ボタン・入力ボックス・`DIALOG`)はコアが描画します。入力ボックスにフォーカスが入ると `UIFOCUS` がホストに届き、`PocketBasicView` がソフトキーボードを出して、打った文字をコアへ渡します(ハードウェアキーボードも可)。キーボードは画面を縮めない設定(`adjustNothing`)なので、入力ボックスは画面の上半分に置いてください。
- `PREF` / `SAVE` / `LOAD$` はアプリ専用領域(`filesDir/pocbc`)に保存されます。

## アプリアイコン

`pocketbasic.toml` の `[app]` に `icon = "assets/icon.png"`(プロジェクト内の相対パス、正方形の PNG、48〜1024 px、192 px 以上を推奨)を書くと、ランチャーアイコンになります。
未指定ならアプリ名から色と頭文字を決めたアイコンを自動生成します。`pocbc icon` で下書き(`assets/icon.png`)を作れます。
アイコンは `res/mipmap-xxxhdpi/ic_launcher.png` として入り、`assets/` には重ねて入りません(Android 8 以降のアダプティブアイコンは未対応で、従来形式のアイコンが使われます)。

## 使い方

```
pocbc android [プロジェクト] --jnilibs <libpocbc_core.so を入れたディレクトリ> -o build/android
cd build/android && gradle assembleDebug
```

`--build debug|release` を付けると生成後に `gradle` まで実行します。`libpocbc_core.so` は、リリースの `pocbc-<tag>-android-jniLibs.zip` を展開するか、
`cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o <dir> build --release --lib` で作れます(`<dir>/<abi>/libpocbc_core.so`)。

`template/` は `pocbc android` が埋め込んでいるファイルで、`{{APPLICATION_ID}}` などを `pocketbasic.toml` の値で置換します。

## 実装メモ

描画は wgpu ではなく、コアのソフトウェアフレームバッファを `SurfaceView` に `Bitmap` として描く方式です(2D の BASIC 描画命令には十分で、GPU 依存がありません)。

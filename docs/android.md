---
layout: page
title: Android アプリにする
---

# Android アプリにする

PocketBasic のプロジェクトは、Kotlin のホストアプリ(`PocketBasicView`)と Rust 製のランタイム(`libpocbc_core.so`)を組み合わせた Android アプリになります。

```
pocbc icon                                          # アイコンの下書き assets/icon.png(任意)
pocbc android --jnilibs <jniLibs> -o build/android  # Gradle プロジェクトを生成
cd build/android && gradle assembleDebug            # APK: app/build/outputs/apk/debug/
```

- `<jniLibs>`: [Releases](https://github.com/rimsky-yamatov/pocbc/releases) の `pocbc-<バージョン>-android-jniLibs.zip` を展開したディレクトリ(`arm64-v8a/` などが入っている)。自分でビルドするなら `cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o <dir> build --release --lib`。
- 必要なもの: JDK 17、Android SDK、Gradle 8.x。`--build debug|release` を付けると、生成のあとに `gradle` まで実行します。
- 設定は `pocketbasic.toml` に書きます。`id` が `applicationId`、`version` が `versionName`、`orientation` が画面の向き、`screen` が論理解像度です。

## アイコン

`pocketbasic.toml` の `[app]` に `icon = "assets/icon.png"` を書きます(プロジェクト内の相対パス、正方形の PNG、48〜1024 px、192 px 以上を推奨)。
指定しなければ、アプリ名から色と頭文字を決めたアイコンを自動生成します。`pocbc icon` で下書きを作れます。
Android 8 以降のアダプティブアイコンには未対応で、従来形式のアイコンが使われます。

## 署名してリリースする

環境変数 `POCBC_KEYSTORE`(キーストアのパス)、`POCBC_KEYSTORE_PASSWORD`、`POCBC_KEY_ALIAS`、`POCBC_KEY_PASSWORD` を設定して `gradle assembleRelease`(APK)か `gradle bundleRelease`(AAB)を実行します。

## ホストの動き

- 描画はコアの CPU フレームバッファを `SurfaceView` に `Bitmap` で出す方式です。画面の更新(Choreographer)ごとにコアの `VSYNC` が進みます。
- タッチは論理座標に変換して渡されます(最大 10 点)。`ON PAUSE` / `ON RESUME` は Activity の `onPause` / `onResume`、`ON BACK` は戻る操作で呼ばれます。戻る操作が消費されない(未登録、または 0 を返す)とアプリは終了します。
- `SAFEAREA` はウィンドウインセットを論理座標に換算した値です。`PRINT` の出力は Logcat(タグ `PocketBasic`)に出ます。
- 入力ボックスにフォーカスが入るとソフトキーボードが出ます。キーボードは画面を縮めずに重なるので、入力ボックスは画面の上半分に置いてください。
- `BEEP` / `SEPLAY` / `BGMPLAY` / `BGMSTOP` / `VOLUME` が鳴ります。音声ファイルは `assets/` に置きます。
- `PREF` / `SAVE` / `LOAD$` はアプリ専用領域(`filesDir/pocbc`)に保存されます。

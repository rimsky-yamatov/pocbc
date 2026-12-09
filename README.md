# pocbc — PocketBasic

**スマホ向けのゲーム・ツールを、BASIC 風の言語で手軽に作れる処理系です。**
大文字キーワードのプチコン風構文で書いて、PC のターミナルやブラウザで動かし、Android アプリ(APK)にして配れます。

[English](README.en.md) · [ドキュメント](docs/index.md) · [言語ガイド](docs/guide.md) · [言語仕様](docs/spec.md) · [UI 部品](docs/ui.md) · [命令リファレンス](docs/reference.md) · [Android](android/README.md) · [サンプル](examples/README.md)

[![CI](https://github.com/rimsky-yamatov/pocbc/actions/workflows/ci.yml/badge.svg)](https://github.com/rimsky-yamatov/pocbc/actions/workflows/ci.yml)

<p>
<img src="docs/assets/calculator.png" width="150"> <img src="docs/assets/tetris.png" width="150"> <img src="docs/assets/tapbubbles.png" width="150"> <img src="docs/assets/uidemo.png" width="150">
</p>

## 特徴

- **読みやすい BASIC**: `IF … THEN … ENDIF`、`FOR … NEXT`、`DEF … END`。型は名前の末尾(`%` 整数 / `$` 文字列 / なし 実数)で決まります。
- **ほどよく現代的**: 配列・辞書・構造体、関数(複数戻り値・参照渡し・既定値・再帰)、`TRY / CATCH`、モジュール(`USE`)。
- **スマホ向けの標準機能**: タッチ入力、描画、ボタン・入力ボックスなどの UI 部品、ライフサイクルイベント、設定の保存。
- **すぐ動かせる**: `pocbc run`(ターミナル)、`pocbc run --web`(ブラウザ。マウス・タッチ・キーボード対応)。
- **Android アプリにできる**: `pocbc android` で Gradle プロジェクトを生成。アイコンも設定できます。
- **単体で動く**: Rust 製の 1 つの実行ファイル。外部ライブラリなし。

## インストール

[Releases](https://github.com/rimsky-yamatov/pocbc/releases) から、お使いの OS 用のアーカイブをダウンロードして展開し、`pocbc`(Windows は `pocbc.exe`)を PATH の通った場所に置いてください。
Linux(x86_64 / aarch64)、macOS(Intel / Apple Silicon)、Windows(x86_64)に対応しています。

ソースから入れる場合(Rust 1.75 以上):

```
git clone https://github.com/rimsky-yamatov/pocbc && cd pocbc
cargo install --path .
```

## 5 分で始める

```
pocbc new hello
cd hello
pocbc run          # ターミナルで実行
pocbc run --web    # ブラウザで実行(http://127.0.0.1:8080/)
```

`hello/src/main.pbas` を編集して、もう一度 `pocbc run` するだけです。最初のプログラム:

```basic
DEF MAIN
  VAR NAME$ = "WORLD"
  PRINT "HELLO, " + NAME$ + "!"

  UIBUTTON 1, 80, 200, 200, 60, "TAP ME"      ' 画面にボタンを置く
  VAR N% = 0
  WHILE TRUE                                   ' 1 フレームごとのループ
    GCLS RGB(20, 20, 40)
    IF UIPRESSED(1) THEN N% += 1 : PRINT "TAPPED", N%
    GPRINT 90, 120, "TAPS: " + STR$(N%), #WHITE, 3
    VSYNC 1                                    ' 次のフレームまで待つ
  WEND
END
```

言語の全体は [言語ガイド](docs/guide.md) に、規則の厳密な定義は [言語仕様 v0.3](docs/spec.md) に、ボタンや入力ボックス(ポーリングとコールバックの両方)は [UI 部品](docs/ui.md) にまとめてあります。ドキュメントは GitHub Pages(`docs/`)でも公開できます。

## 言語のさわり

```basic
STRUCT ENEMY                          ' 構造体(代入でコピーされる値型)
  X, Y
  HP%
  NAME$
ENDSTRUCT

DEF HIT(REF E AS ENEMY, DMG% = 1)     ' REF = 参照渡し、DMG% は既定値つき
  E.HP% = E.HP% - DMG%
END

DEF MAIN
  VAR E AS ENEMY
  E = ENEMY(10, 20, 5, "SLIME")
  HIT E, 3

  DIM SCORE%{}                        ' 辞書(キーは文字列、挿入順を保持)
  SCORE%{"ALICE"} = 10
  FOR K$ IN SCORE%
    PRINT K$, SCORE%{K$}
  NEXT

  TRY                                 ' エラー処理
    PRINT 1 / 0
  CATCH MSG$, CODE%
    PRINT "ERROR", CODE%
  ENDTRY
END
```

## スマホアプリ(Android)にする

```
pocbc icon                              # アイコンの下書き assets/icon.png を作る(任意)
pocbc android --jnilibs <ライブラリ> -o build/android
cd build/android && gradle assembleDebug
```

`<ライブラリ>` には、Release の `pocbc-<バージョン>-android-jniLibs.zip` を展開したディレクトリを指定します。
JDK 17・Android SDK・Gradle 8.x が必要です。詳しくは [android/README.md](android/README.md) を見てください。
アイコンは `pocketbasic.toml` の `icon = "assets/icon.png"` で指定します(未指定ならアプリ名から自動生成されます)。

## コマンド

| コマンド | 内容 |
|---|---|
| `pocbc new <名前>` | プロジェクトを作成 |
| `pocbc run [パス]` | 実行(プロジェクト / `.pbas` / `.pbc`) |
| `pocbc run --web [PORT]` | ブラウザで遊ぶ(既定 8080) |
| `pocbc build` | `build/<名前>.pbc` を生成 |
| `pocbc pack` | プロジェクトを ZIP で書き出す |
| `pocbc android` | Android の Gradle プロジェクトを生成 |
| `pocbc icon` | アイコンの下書きを生成 |
| `pocbc dump <x.pbc>` | `.pbc` の中身を表示 |

`run` のオプション: `--frames N`(N フレームで終了)、`--fast`(待たずに実行)、`--script FILE`(タッチなどの入力を再現)、
`--screenshot FILE`(終了時の画面を PNG で保存)、`--warn-cycles`(配列・辞書の循環参照を警告)、`--gfx-log`、`--no-watchdog`。

プロジェクトの設定は `pocketbasic.toml` に書きます:

```toml
[app]
name = "TapBubbles"
id = "com.example.tapbubbles"     # Android の applicationId
version = "0.1.0"
orientation = "portrait"          # portrait / landscape / auto
screen = [360, 640]               # 論理解像度(XSCREEN で変更できる)
entry = "src/main.pbas"
icon = "assets/icon.png"          # 省略可
```

## サンプル

[examples/](examples/README.md) に、小さなプログラムから実際に遊べるアプリまで入っています。

| | |
|---|---|
| `calculator/` | 電卓。四則・累乗・括弧・平方根・三角関数・メモリー・履歴 |
| `tetris/` | テトリス。ゴースト・ネクスト・レベル・ベストスコア |
| `tapbubbles/` | 落ちてくるシャボン玉を割るゲーム |
| `uidemo/` | ボタン・入力ボックス・ダイアログのデモ |
| `hello.pbas` ほか | 言語機能ごとの短いサンプル |

## できること・まだできないこと

- 標準ライブラリ: 文字列、数学、時間、配列、辞書、保存(`PREF` / `SAVE`)、タッチ・キー・加速度、描画、UI 部品、音(Android)。
- 描画は CPU のフレームバッファで、組み込みフォントは英数字と記号です(日本語の文字は描けません)。
- スプライト(`SPSET` など)、iOS 対応、アプリ内エディタは未実装です。
- 実行は構文木の評価です(`.pbc` は構文木のバイナリ形式)。

## 仕様・ライセンス・開発

- 言語仕様: [言語仕様 v0.3](docs/spec.md)(v0.2 の仕様書を、実装と食い違いがないよう整理し、規則に一貫性を持たせた版。変更点は付録 A)
- 変更履歴: [CHANGELOG.md](CHANGELOG.md)
- 開発に参加する・ビルドとテスト・リリース手順: [CONTRIBUTING.md](CONTRIBUTING.md)
- ライセンス: [MIT](LICENSE)

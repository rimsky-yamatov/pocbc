---
layout: page
title: UI 部品
---

# UI 部品(ボタン・文字・入力ボックス・ダイアログ)

UI 部品はランタイムが描画と入力処理をします。**CLI のスクリーンショット、ブラウザ、Android のどれでも同じ見た目・同じ動き**です。
一度作った部品は画面に残り、プログラムが毎フレーム `GCLS` で画面を消しても、その上に重ねて描かれます。

```basic
DEF MAIN
  UITEXT 1, 20, 20, "YOUR NAME", #GRAY
  UIINPUT 2, 20, 40, 220, 36
  UIBUTTON 3, 20, 90, 120, 44, "HELLO"
  UITEXT 4, 20, 150, "", #GREEN, 2
  WHILE TRUE
    GCLS RGB(20, 20, 30)
    IF UIPRESSED(3) OR UISUBMIT(2) THEN
      UISET 4, "HELLO, " + UPPER$(UIVALUE$(2)) + "!"
    ENDIF
    VSYNC 1
  WEND
END
```

## 部品を作る

部品は **id**(整数)で区別します。同じ id で呼び直すと、位置や文字を更新します(入力ボックスの入力内容は消えません)。最大 256 個です。

| 命令 | 内容 |
|---|---|
| `UIBUTTON id, x, y, w, h, ラベル$` | ボタン |
| `UITEXT id, x, y, 文字$ [, 色 [, 倍率]]` | 文字(ラベル)。倍率は 1〜16、既定は色が白・倍率 1 |
| `UIINPUT id, x, y, w, h [, 初期値$]` | 1 行の入力ボックス(最大 200 文字) |

## 状態を調べる・変える

| 命令 | 内容 |
|---|---|
| `UIPRESSED(id)` | ボタンが押された(指がボタンの上で離れた)フレームだけ 1 |
| `UISUBMIT(id)` | 入力ボックスで Enter が押されたフレームだけ 1 |
| `UIVALUE$(id)` | 入力ボックス(ラベル・ボタンも)の文字列 |
| `UISET id, 文字$` | 文字列を書き換える |
| `UIENABLE id, 真偽` | 0 にすると押せなくなり、灰色で表示される |
| `UIFOCUS id` | 入力ボックスにフォーカスする(キーボードが出る) |
| `UICLR [id]` | 部品を消す。id なしなら全部(ダイアログも) |

存在しない id を指定すると `#E_ARG` です(`TRY` で捕まえられます)。

## ダイアログ

```bas
DIALOG "SAVED!" + CHR$(10) + "See you next time."   ' メッセージと OK ボタン
IF UIDIALOG() THEN ...                              ' 開いている間は 1
```

`DIALOG` は OK が押されるまで画面全体を暗くし、**プログラムへのタッチを受け付けません**(プログラムは止まらず、描画は続きます)。
長い文は単語単位で折り返され、改行は `CHR$(10)`(`\n` も可)です。Enter / Space / Esc でも閉じられます。

## タッチとキーボードの振り分け

- 部品の上で始まったタッチは UI のもので、`TOUCH` / `TOUCHDOWN` には届きません。部品以外の場所のタッチだけがプログラムに届きます。
- 入力ボックスをタップするとフォーカスが入り(枠が水色に光ります)、打った文字はその箱に入ります。別の場所をタップするとフォーカスが外れます。
  フォーカス中は `KEYBOARD()` に届きません。フォーカスがなければ、これまでどおり `KEYBOARD()` に届きます。
- キー名: `BACKSPACE` で 1 文字消去、`ENTER` で確定(`UISUBMIT` が 1 になりフォーカスが外れる)、`SPACE` で空白。

## ホストごとの注意

- **Android**: 入力ボックスにフォーカスが入るとソフトキーボードが出ます。キーボードは画面を縮めずに上から重なるので、入力ボックスは画面の上半分に置いてください。
  IME は文字をそのまま確定する形で使います(英数字と記号)。ハードウェアキーボードも使えます。
- **ブラウザ(`pocbc run --web`)**: PC のキーボードがそのまま入力されます。スマホのブラウザではソフトキーボードは出ません。
- **フォント**: 部品の文字は 5×7 の英数字・記号です。日本語は表示できません。
- **テスト**: `pocbc run --script` の `key` 行(例: `7 key abc def`)で、入力ボックスへの入力を再現できます。

## コールバックで受け取る

毎フレーム `UIPRESSED` などを調べる代わりに、イベントごとに関数を登録できます(どちらの方式も同時に使えます)。

```basic
VAR COUNT% = 0

DEF ON_PLUS(ID%)                    ' 部品の id を受け取る(受け取らなくてもよい)
  GLOBAL COUNT%
  COUNT% += 1
  UISET 2, "COUNT: " + STR$(COUNT%)
END

DEF ON_TYPING(ID%)
  UISET 4, "LENGTH: " + STR$(LEN(UIVALUE$(ID%)))
END

DEF MAIN
  UIBUTTON 1, 20, 20, 120, 44, "+1"
  UITEXT 2, 20, 80, "COUNT: 0", #WHITE, 2
  UIINPUT 3, 20, 120, 280, 36
  UITEXT 4, 20, 170, "LENGTH: 0"
  ON CLICK 1 CALL ON_PLUS
  ON CHANGE 3 CALL ON_TYPING
  WHILE TRUE
    VSYNC 1
  WEND
END
```

| 書き方 | 呼ばれるとき |
|---|---|
| `ON CLICK id CALL 関数` | ボタンが押された(指がボタンの上で離れた) |
| `ON CHANGE id CALL 関数` | 入力ボックスの文字が、キー入力で変わった(`UISET` では呼ばれない) |
| `ON SUBMIT id CALL 関数` | 入力ボックスで Enter が押された |
| `ON イベント id OFF` | 登録を外す(`UICLR` で部品を消すと、その部品の登録も消える) |

- 関数の引数は 0 個か 1 個(部品の id)。それ以外は `ON` の実行時にエラー(`#E_ARG`)です。登録する関数が定義されていなくてもエラーです。
- 関数は `VSYNC` の**中**で、そのフレームの入力を取り込んだ直後に呼ばれます。だから関数の中で `VSYNC` は呼べません(`#E_ARG`)。
- 関数の中のエラーは、`VSYNC` を呼んだ場所から投げられたものとして扱われます(`TRY` で捕まえられます)。
- 同じフレームに複数のイベントがあるときは、起きた順に呼ばれます。ポーリング(`UIPRESSED` など)も同じフレームで 1 になります。

動くサンプルは [uidemo](https://github.com/rimsky-yamatov/pocbc/tree/main/examples/uidemo)(ポーリング方式)と [callbacks.pbas](https://github.com/rimsky-yamatov/pocbc/blob/main/examples/callbacks.pbas)(コールバック方式)です。

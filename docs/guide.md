---
layout: page
title: 言語ガイド
---

# PocketBasic 言語ガイド

PocketBasic はプチコン風の BASIC です。このガイドは例を動かしながら言語を学ぶためのものです。規則の厳密な定義は [言語仕様 v0.3](spec.md) を見てください。
` ```basic ` のコードはそのまま保存して `pocbc run ファイル名.pbas` で動きます。

目次: [プログラムの構造](#プログラムの構造) · [型と変数](#型と変数) · [演算子](#演算子) · [文字列](#文字列) · [配列](#配列) · [辞書](#辞書) · [構造体](#構造体) · [制御構文](#制御構文) · [関数](#関数) · [エラー処理](#エラー処理) · [モジュール](#モジュール) · [実行モデル](#実行モデル) · [標準ライブラリ](#標準ライブラリ) · [制限値](#制限値)

## プログラムの構造

- 大文字小文字は区別しません(`print` も `PRINT` も同じ)。変数名も同様です。
- 1 行に 1 文。`:` で 1 行に複数の文を書けます。行末の `_` で次の行へ続けられます。
- コメントは `'` から行末まで、または `REM`。日本語は文字列とコメントの中だけで使えます。
- 実行は、ファイルの先頭から順に書かれた文(`VAR` など)→ `DEF MAIN` の順です。`MAIN` が終わるとアプリも終了します。

```basic
' 画面を毎フレーム更新するプログラムの形
DEF MAIN
  VAR X% = 0
  WHILE X% < 120
    GCLS RGB(0, 0, 0)
    GFILL X%, 100, X% + 20, 120, #WHITE
    X% += 2
    VSYNC 1              ' 1 フレーム待つ(60 フレーム/秒)
  WEND
END
```

`PRINT` は標準出力(Android では Logcat)へ出ます。`PRINT A, B` は間にタブ、`PRINT A; B` は区切りなし、末尾に `;` を付けると改行しません。

## 型と変数

名前の末尾で型が決まります。

| 末尾 | 型 | 例 |
|---|---|---|
| なし(または `#`) | 実数 | `X`, `SPEED#` |
| `%` | 整数(64 ビット) | `SCORE%` |
| `$` | 文字列(UTF-8、文字単位) | `NAME$` |

`A` と `A#` は同じ変数、`A%` と `A$` は別の変数です。

```basic
DEF MAIN
  VAR X% = 7, NAME$ = "BOB", RATE = 0.5
  VAR Y%                          ' 初期値なし: 数値は 0、文字列は ""
  PRINT X% / 2, X% DIV 2, NAME$, RATE
  Y% = 3.9                        ' 実数 → 整数は切り下げ(FLOOR)
  PRINT Y%, STR$(Y%) + "!", VAL("12") + 1
END
```

- 整数 → 実数は自動で変換します。数値と文字列を混ぜるとエラー(`#E_TYPE`)です。`STR$()` と `VAL()` で変換します。
- `VAR A, B% = 1, N$ = "x"` のようにカンマで複数宣言できます。型名で宣言するときは `VAR E AS ENEMY`。
- **スコープ**: ファイルの一番外側の `VAR` はグローバル。`DEF` の中の変数はローカルで、グローバルを使うときは `GLOBAL X%` と宣言します。
- ファイルの先頭に `OPTION STRICT` と書くと、宣言のない変数の使用がビルド時のエラーになります。
- 定数は `CONST #SPEED = 3`(ファイルの一番外側のみ)。組み込み定数は `#RED #WHITE #PI #E_DIV0` など。`TRUE` は 1、`FALSE` は 0。
- 数値は `10` `3.14` `1E3` `&HFF`(16 進)`&B1010`(2 進)。文字列は `"..."`、中の `"` は `""`、改行は `\n`、タブは `\t`。

## 演算子

優先順位(高い順): `()` `[]` `{}` `.` → 単項 `-` `NOT` `!` → `*` `/` `DIV` `MOD` → `+` `-` → `<<` `>>` → 比較(`==` `!=` `<` `>` `<=` `>=`) → `AND` → `XOR` → `OR`

- `=` は代入、`==` は比較です。複合代入 `+=` `-=` `*=` `/=` が使えます。
- `/` は実数の割り算、`DIV` は整数の割り算、`MOD` は余り。ゼロで割ると `#E_DIV0`。
- `AND` `OR` `XOR` `NOT` は、整数ではビット演算、`IF` や `WHILE` の条件の中では真偽として働きます(0 が偽、それ以外が真)。
- 文字列の連結は `+`。べき乗は演算子ではなく `POW(X, Y)`。整数の演算は桁あふれするとラップします。

## 文字列

文字の位置は **0 始まり**です。

```basic
DEF MAIN
  VAR S$ = "HELLO, WORLD"
  PRINT LEN(S$), LEFT$(S$, 5), RIGHT$(S$, 5), MID$(S$, 7, 5)
  PRINT INSTR(S$, "WORLD"), INSTR(S$, "XYZ")        ' 見つからなければ -1
  PRINT UPPER$("abc"), LOWER$("ABC"), CHR$(65), ASC("A")
  PRINT JOIN$(SPLIT("a,b,c", ","), "-")
  PRINT FORMAT$("%05d|%.2f|%-6s|%x", 42, 3.14159, "ab", 255)
END
```

`FORMAT$` は `%d %i %f %s %x %X %b` と、幅・`0` 埋め・`-`(左寄せ)・`+`・`.精度` を使えます。

## 配列

```basic
DEF MAIN
  DIM A%[3]                      ' 3 個を 0 で確保
  DIM GRID$[2, 3]                ' 多次元
  VAR B% = [5, 1, 4]             ' 配列リテラル
  PUSH B%, 9                     ' 末尾に追加(自動で伸びる)
  PRINT POP(B%), LEN(B%)         ' 末尾を取り出す
  SORT B%
  REVERSE B%
  INSERT B%, 1, 7
  REMOVE B%, 0
  VAR C% = COPY(B%)              ' 複製
  FOR V% IN B%                   ' 要素のコピーを順に取り出す
    PRINT V%
  NEXT
  A%[1] = 5
  PRINT A%[1], GRID$[1, 2] == ""
END
```

- 配列は参照として扱います(代入や引数渡しでは同じものを共有)。複製するには `COPY`。
- 範囲外のアクセスは `#E_RANGE`。ほかに `UNSHIFT` `SHIFT` があります。
- 関数の引数では `A%[]` のように中身を空にして書きます。

## 辞書

キーは文字列、値の型は変数名の末尾で決まり、挿入順を保ちます。配列と同じ参照型です。

```basic
DEF MAIN
  DIM SC%{}                              ' 空の辞書
  SC%{"ALICE"} = 10
  SC%{"ALICE"} += 5
  DIM T%{} = {"A": 1, "B": 2}            ' リテラル
  PRINT SC%{"ALICE"}                     ' キーがなければ #E_KEY
  PRINT GET(SC%, "BOB", -1), HAS(SC%, "BOB")
  DEL SC%, "ALICE"
  PRINT LEN(T%), JOIN$(KEYS$(T%), ",")
  FOR K$ IN T%
    PRINT K$, T%{K$}
  NEXT
END
```

## 構造体

構造体は**値型**です。代入や引数渡しでコピーされ、中の配列・辞書も深くコピーされます。

```basic
STRUCT UNIT
  NAME$
  HP%
  POS[]                          ' 配列のフィールド('{}' なら辞書、'AS 型名' で入れ子)
ENDSTRUCT

DEF MAIN
  VAR A AS UNIT
  A = UNIT("KNIGHT", 10, [1, 2])        ' 位置引数で作る
  VAR B AS UNIT
  B = A
  B.HP% = 1
  B.POS[0] = 99
  PRINT A.HP%, A.POS[0], B.HP%, B.POS[0]   ' A は変わらない
  DIM TEAM[3] AS UNIT
  TEAM[0].HP% = 5
  PRINT TEAM[0].HP%
END
```

関数で構造体を変更するときは、`OUT` で返すか `REF` 引数を使います。

## 制御構文

```basic
DEF MAIN
  VAR A% = 5
  IF A% > 3 THEN PRINT "BIG" ELSE PRINT "SMALL"        ' 1 行 IF(ENDIF は要らない)
  IF A% == 5 THEN
    PRINT "FIVE"
  ELSEIF A% == 6 THEN
    PRINT "SIX"
  ELSE
    PRINT "OTHER"
  ENDIF

  FOR I% = 10 TO 0 STEP -5 : PRINT I% : NEXT
  VAR N% = 0
  WHILE N% < 3 : N% += 1 : WEND
  REPEAT
    N% -= 1
  UNTIL N% <= 0

  CASE A%
    WHEN 1, 2
      PRINT "ONE OR TWO"
    WHEN 5
      PRINT "FIVE"
    OTHERWISE
      PRINT "OTHER"
  ENDCASE

  FOR I% = 0 TO 9
    IF I% == 2 THEN CONTINUE
    IF I% == 4 THEN BREAK
    PRINT "I", I%
  NEXT

  GOSUB @SHOW                          ' GOTO / GOSUB / RETURN(同じ関数の中で閉じる)
  PRINT "END"
  RETURN
@SHOW
  PRINT "SHOW"
  RETURN
END
```

`THEN` の後に文があれば 1 行 IF、改行なら `ENDIF` が必要なブロック IF です。

## 関数

```basic
DEF ADD%(A%, B%)                         ' 戻り値の型は名前の末尾で決まる
  RETURN A% + B%
END

DEF DIVMOD(A%, B%) OUT Q%, R%            ' 複数の値は OUT で返す
  Q% = A% DIV B% : R% = A% MOD B%
END

STRUCT ENEMY
  HP%
ENDSTRUCT

DEF HIT(REF E AS ENEMY, DMG% = 1)        ' REF = 参照渡し、DMG% = 既定値(末尾の引数だけ)
  E.HP% = E.HP% - DMG%
END

DEF FACT%(N%)
  IF N% <= 1 THEN RETURN 1
  RETURN N% * FACT%(N% - 1)              ' 再帰(深さ 2000 まで)
END

DEF MAIN
  VAR Q%, R%
  DIVMOD(7, 2) OUT Q%, R%                ' 複数の OUT は文として呼ぶ
  PRINT ADD%(1, 2), Q%, R%, FACT%(5)
  VAR E AS ENEMY
  E.HP% = 10
  HIT E, 3                               ' 文として呼ぶときは括弧を省略できる
  HIT(E)
  PRINT E.HP%
END
```

- 戻り値は「名前の末尾の型 + `RETURN 式`」か「`OUT` 変数」のどちらか一方です。`OUT` が 1 つの関数は式の中でも使えます(`B = MAKE(360)`)。
- 引数は、数値・文字列・構造体が値渡し、配列・辞書が参照渡し。`REF` の引数には変数・要素・フィールドだけを渡せます。
- 引数がなくても定義と呼び出しに `()` を付けます(文として呼ぶときは省略可)。組み込みの関数(`RNDF()` `MAINCNT()` `KEYBOARD()` など)も同じです。
- 値を返す**関数**(名前の末尾に `%` / `$` がある、`OUT` が 1 つ、または `RETURN 式` がある `DEF`)は式の中で使えます。そうでない `DEF` は**命令**で、文としてだけ呼べます。詳しくは [言語仕様](spec.md#7-関数と命令)。

## エラー処理

```basic
DEF MAIN
  DIM A%[2]
  TRY
    PRINT A%[5]
  CATCH MSG$, CODE%
    PRINT "CAUGHT", CODE%, CODE% == #E_RANGE
  ENDTRY
  TRY
    THROW 1001, "INVALID LEVEL"          ' ユーザー定義のエラー(コードは 1000 以上)
  CATCH M$, C%
    PRINT M$, C%
  ENDTRY
  TRY : PRINT 1 / 0 : CATCH : PRINT "変数は省略できる" : ENDTRY
END
```

| 定数 | 値 | 意味 |
|---|---|---|
| `#E_RANGE` | 1 | 配列などの範囲外 |
| `#E_TYPE` | 2 | 型の不一致 |
| `#E_DIV0` | 3 | ゼロ除算 |
| `#E_KEY` | 4 | 辞書にキーがない |
| `#E_IO` | 5 | ファイルの読み書き失敗 |
| `#E_ARG` | 6 | 引数が不正 |
| `#E_STACK` | 7 | 呼び出しが深すぎる |
| `#E_MEMORY` | 8 | メモリ不足 |

`TRY` はネストでき、関数をまたいで伝わります。捕まえなかったエラーは実行を止め、`行番号: メッセージ` を表示します。構文エラーはビルド時に `ファイル:行番号: 構文エラー: …` と出ます。

## モジュール

```bas
' src/main.pbas
USE "util.pbas" AS UTIL          ' 名前空間付き
VAR X% = UTIL.CLAMP%(15, 0, 10)
VAR E AS UTIL.ENEMY
PRINT UTIL.#MAXHP
UTIL.SHOW 1, "A"                 ' コマンド形式でも呼べる

' src/util.pbas
COMMON CONST #MAXHP = 50         ' COMMON を付けたものだけが公開される(変数は公開できない)
COMMON STRUCT ENEMY
  HP%
ENDSTRUCT
COMMON DEF CLAMP%(X%, LO%, HI%)
  IF X% < LO% THEN RETURN LO%
  IF X% > HI% THEN RETURN HI%
  RETURN X%
END
```

パスは `src/` が基準です。`AS` を省略すると公開名がそのまま見えますが、名前が衝突するとビルドエラーになります(両方のファイル位置を表示)。循環する `USE` もエラーです。

## 実行モデル

- **フレームループ**: 通常は `WHILE TRUE … VSYNC 1 … WEND`。`VSYNC n` は n フレーム待ちます。
- **画面**: 論理解像度は `XSCREEN w, h`(既定は `pocketbasic.toml` の `screen`、なければ 360×640)。機種に合わせて自動で拡縮されます。
- **ライフサイクル**:

```bas
DEF SAVEALL
  PREFSET "level", 3             ' 設定の保存
END
ON PAUSE CALL SAVEALL            ' バックグラウンドへ移る直前(1 秒以内に終えること)
ON RESUME CALL RELOAD            ' 復帰したとき
ON BACK CALL ASKQUIT%            ' 戻る操作。0 以外を返すと消費する。未登録または 0 ならアプリが終了
ON CLICK 1 CALL ONTAP            ' ボタン 1 が押されたとき(UI 部品のコールバック)
```

`ON イベント [id] CALL 関数名` はどのイベントでも同じ書き方です(外すときは `ON イベント [id] OFF`)。[言語仕様](spec.md#102-イベントとコールバック)を見てください。

- **入力**: `TOUCH id OUT T, X, Y`(押している間 `T` が 1)、`TOUCHDOWN(id)` / `TOUCHUP(id)`(押した/離したフレームだけ 1)、`TOUCHCOUNT()`。同時に 10 点まで(id は 0〜9)、座標は論理座標です。`KEYBOARD()` は打たれたキー名を返します(1 文字の英字は大文字、`LEFT` `RIGHT` `UP` `DOWN` `SPACE` `ENTER` `BACKSPACE` など)。`ACCEL OUT X, Y, Z`、`SAFEAREA OUT L, T, R, B`(ノッチなどを避ける余白)。
- **保存**: `PREF("key", 既定値)` で読み、`PREFSET "key", 値` で書き、`PREFDEL "key"` で削除。`SAVE "a.txt", TEXT$` / `LOAD$("a.txt")` / `EXISTS` / `FILEDEL` はアプリ専用領域だけを扱います。
- **画面の外の部品**: ボタンや入力ボックスは [UI 部品](ui.md) を見てください。

## 標準ライブラリ

すべての命令の書式と説明は [組み込み命令リファレンス](reference.md) にあります。主なものの一覧:

| 分類 | 命令 |
|---|---|
| 文字列 | `LEN LEFT$ RIGHT$ MID$ INSTR UPPER$ LOWER$ CHR$ ASC STR$ VAL SPLIT JOIN$ FORMAT$` |
| 数学 | `SIN COS TAN ATAN SQR ABS FLOOR ROUND MIN MAX POW RND RNDF RANDOMIZE` |
| 時間 | `MAINCNT TIME$ DATE$ WAIT` |
| 配列 | `PUSH POP UNSHIFT SHIFT INSERT REMOVE SORT REVERSE COPY LEN` |
| 辞書 | `GET HAS DEL KEYS$ COPY LEN` |
| 保存 | `PREF PREFDEL SAVE LOAD$ EXISTS FILEDEL` |
| 入力 | `TOUCH TOUCHDOWN TOUCHUP TOUCHCOUNT KEYBOARD ACCEL GYRO SAFEAREA` |
| 描画 | `GCLS GCOLOR GPSET GLINE GBOX GFILL GCIRCLE GPRINT RGB XSCREEN` |
| UI | `UIBUTTON UITEXT UIINPUT UIPRESSED UISUBMIT UIVALUE$ UISET UIENABLE UIFOCUS UICLR DIALOG UIDIALOG` |
| 音(Android) | `BEEP SEPLAY BGMPLAY BGMSTOP VOLUME` |

- `RND(n)` は 0〜n-1 の整数、`RNDF()` は 0 以上 1 未満の実数、`RANDOMIZE seed` で乱数列を固定できます。`FLOOR` / `ROUND` は整数を返します(`ROUND` は四捨五入)。`MIN` / `MAX` は引数 2 個以上か配列を取ります。
- 描画命令: `GCLS [色]`、`GCOLOR 色`、`GPSET x, y [,色]`、`GLINE x1, y1, x2, y2 [,色]`、`GBOX`(枠)、`GFILL`(塗りつぶし)、`GCIRCLE x, y, 半径 [,色]`、`GPRINT x, y, 文字 [,色 [,倍率]]`。色は `RGB(r, g, b)` か `#RED #GREEN #BLUE #YELLOW #CYAN #MAGENTA #WHITE #BLACK #GRAY #ORANGE`。文字は 5×7 の英数字・記号です。
- `SPSET` などスプライトの命令は、名前だけ受け付けて何もしません。

## 制限値

| 項目 | 値 |
|---|---|
| 呼び出しの深さ | 2,000(超えると `#E_STACK`) |
| 配列の要素数 | 最大 10,000,000 |
| 辞書の要素数 | 最大 1,000,000 |
| 文字列の長さ | 最大 16,000,000 文字 |
| メモリ | 128MB(超えると `#E_MEMORY`) |
| 1 フレームの処理時間 | 100ms で警告、`VSYNC` に届かないまま 5 秒たつと強制停止 |
| `ON PAUSE` の処理 | 1 秒以内 |
| 同時タッチ | 10 点 |

## 仕様書 v0.2 との違い・拡張

- 仕様書にない拡張: `GPRINT` の倍率、`UI…` と `DIALOG` の具体的な API、`KEYBOARD()` の動作、`pocketbasic.toml` の `icon`、`pocbc run --web`、`--script` による入力再現。
- 実数 → 整数の代入は切り下げ(`FLOOR`)。
- スプライト(`SPSET` など)と、アプリ内エディタ、iOS は未実装です。

---
layout: page
title: 組み込み命令リファレンス
---

# 組み込み命令リファレンス

<!-- このファイルは `pocbc doc` で生成されます。直接編集しないでください(元は src/builtin_table.rs)。 -->

**関数**は値を返し、式の中で `NAME(...)` と書けます(文として書くと値は捨てられます)。
**命令**は値を返さず、文としてだけ使えます(`NAME 引数, ...` でも `NAME(引数, ...)` でも書けます)。
関数は、引数がなくても `()` を付けて呼びます。

## 文字列

| 種別 | 書式 | 説明 |
|---|---|---|
| 関数 | `LEN(x)` | 文字列の文字数、配列・辞書の要素数 |
| 関数 | `LEFT$(s$, n)` | 先頭から n 文字 |
| 関数 | `RIGHT$(s$, n)` | 末尾から n 文字 |
| 関数 | `MID$(s$, pos [, n])` | pos(0 始まり)から n 文字。n を省くと最後まで |
| 関数 | `INSTR(s$, t$ [, start])` | t$ が最初に現れる位置(0 始まり)。なければ -1 |
| 関数 | `UPPER$(s$)` | 大文字にする |
| 関数 | `LOWER$(s$)` | 小文字にする |
| 関数 | `CHR$(code)` | 文字コードから 1 文字の文字列を作る |
| 関数 | `ASC(s$)` | 先頭の文字のコード。空文字列は #E_ARG |
| 関数 | `STR$(x)` | 数値を文字列にする |
| 関数 | `VAL(s$)` | 文字列を数値にする(`&H` 16 進、`&B` 2 進も可)。読めなければ 0 |
| 関数 | `SPLIT(s$, sep$)` | sep$ で分けた文字列の配列。sep$ が空なら 1 文字ずつ |
| 関数 | `JOIN$(a$[], sep$)` | 配列の要素を sep$ でつないだ文字列 |
| 関数 | `FORMAT$(fmt$, ...)` | 書式文字列(`%d %i %f %s %x %X %b`、幅・`0` 埋め・`-`・`+`・`.精度`) |

## 数学

| 種別 | 書式 | 説明 |
|---|---|---|
| 関数 | `SIN(x)` | 正弦(ラジアン) |
| 関数 | `COS(x)` | 余弦(ラジアン) |
| 関数 | `TAN(x)` | 正接(ラジアン) |
| 関数 | `ATAN(y [, x])` | 逆正接。2 引数なら atan2(y, x) |
| 関数 | `SQR(x)` | 平方根。負数は #E_ARG |
| 関数 | `ABS(x)` | 絶対値(整数は整数のまま) |
| 関数 | `FLOOR(x)` | 切り捨て(整数を返す) |
| 関数 | `ROUND(x)` | 四捨五入(整数を返す) |
| 関数 | `MIN(a, b, ...) / MIN(array)` | 最小値 |
| 関数 | `MAX(a, b, ...) / MAX(array)` | 最大値 |
| 関数 | `POW(x, y)` | x の y 乗(実数) |
| 関数 | `RND(n)` | 0〜n-1 の整数の乱数(n は 1 以上) |
| 関数 | `RNDF()` | 0 以上 1 未満の実数の乱数 |
| 命令 | `RANDOMIZE [seed]` | 乱数列を seed で固定する。省略すると毎回変わる |

## 時間・実行制御

| 種別 | 書式 | 説明 |
|---|---|---|
| 関数 | `MAINCNT()` | プログラム開始からの経過ミリ秒 |
| 関数 | `TIME$()` | 現在時刻 `HH:MM:SS`(UTC) |
| 関数 | `DATE$()` | 今日の日付 `YYYY/MM/DD`(UTC) |
| 命令 | `WAIT ms` | ms ミリ秒待つ |
| 命令 | `VSYNC [n]` | n フレーム(既定 1)待つ。画面の更新と入力の取り込みはここで行われる |
| 命令 | `XSCREEN w, h` | 論理解像度を変える(1〜4096) |

## 配列

| 種別 | 書式 | 説明 |
|---|---|---|
| 命令 | `PUSH a[], v, ...` | 末尾に追加する |
| 関数 | `POP(a[])` | 末尾を取り出す。空なら #E_RANGE |
| 命令 | `UNSHIFT a[], v, ...` | 先頭に追加する |
| 関数 | `SHIFT(a[])` | 先頭を取り出す。空なら #E_RANGE |
| 命令 | `INSERT a[], index, v` | index の位置に挿入する |
| 関数 | `REMOVE(a[], index)` | index の要素を取り除いて返す |
| 命令 | `SORT a[]` | 昇順に並べ替える(数値どうし、文字列どうし) |
| 命令 | `REVERSE a[]` | 逆順にする |
| 関数 | `COPY(x)` | 配列・辞書の複製(入れ子も複製する) |

## 辞書

| 種別 | 書式 | 説明 |
|---|---|---|
| 関数 | `GET(d{}, key$, default)` | key$ の値。なければ default |
| 関数 | `HAS(d{}, key$)` | key$ があれば 1 |
| 命令 | `DEL d{}, key$` | key$ を削除する。なければ #E_KEY |
| 関数 | `KEYS$(d{})` | キー(挿入順)の配列 |

## 保存

| 種別 | 書式 | 説明 |
|---|---|---|
| 関数 | `PREF(key$, default)` | 設定を読む。型は default の型で決まる(命令として `PREF key$, v` と書くと PREFSET と同じ) |
| 命令 | `PREFSET key$, value` | 設定を書く(数値か文字列) |
| 命令 | `PREFDEL key$` | 設定を削除する |
| 命令 | `SAVE name$, text$` | アプリ専用領域にファイルを書く |
| 関数 | `LOAD$(name$)` | アプリ専用領域のファイルを読む |
| 関数 | `EXISTS(name$)` | ファイルがあれば 1 |
| 命令 | `FILEDEL name$` | ファイルを削除する |

## 入力

| 種別 | 書式 | 説明 |
|---|---|---|
| 命令 | `TOUCH id OUT t, x, y` | id(0〜9)の指の状態。t は押している間 1、x・y は論理座標 |
| 関数 | `TOUCHDOWN(id)` | 指を置いたフレームだけ 1 |
| 関数 | `TOUCHUP(id)` | 指を離したフレームだけ 1 |
| 関数 | `TOUCHCOUNT()` | いま画面を押している指の数 |
| 関数 | `BUTTON(id)` | ボタン入力(未対応。常に 0) |
| 関数 | `KEYBOARD()` | 打たれたキー名。なければ ""(1 文字の英字は大文字、`LEFT` `RIGHT` `UP` `DOWN` `SPACE` `ENTER` `BACKSPACE` など) |
| 命令 | `ACCEL OUT x, y, z` | 加速度センサー |
| 命令 | `GYRO OUT x, y, z` | ジャイロ(常に 0) |
| 命令 | `SAFEAREA OUT l, t, r, b` | ノッチ・システムバーを避ける余白(論理座標) |

## 描画

| 種別 | 書式 | 説明 |
|---|---|---|
| 関数 | `RGB(r, g, b) / RGB(a, r, g, b)` | 色を作る(各 0〜255) |
| 命令 | `GCLS [color]` | 画面を塗りつぶす(既定は黒) |
| 命令 | `GCOLOR color` | 描画色を決める(既定は白) |
| 命令 | `GPSET x, y [, color]` | 点 |
| 命令 | `GLINE x1, y1, x2, y2 [, color]` | 線 |
| 命令 | `GBOX x1, y1, x2, y2 [, color]` | 四角の枠 |
| 命令 | `GFILL x1, y1, x2, y2 [, color]` | 塗りつぶした四角 |
| 命令 | `GCIRCLE x, y, r [, color]` | 円の輪郭 |
| 命令 | `GPRINT x, y, text [, color [, scale]]` | 文字(5×7 の英数字・記号)。scale は 1〜16 |

## UI

| 種別 | 書式 | 説明 |
|---|---|---|
| 命令 | `UIBUTTON id, x, y, w, h, label$` | ボタン |
| 命令 | `UITEXT id, x, y, text$ [, color [, scale]]` | 文字(ラベル) |
| 命令 | `UIINPUT id, x, y, w, h [, initial$]` | 1 行の入力ボックス |
| 関数 | `UIPRESSED(id)` | ボタンが押されたフレームだけ 1 |
| 関数 | `UISUBMIT(id)` | 入力ボックスで Enter が押されたフレームだけ 1 |
| 関数 | `UIVALUE$(id)` | 部品の文字列(入力ボックスなら入力内容) |
| 命令 | `UISET id, text$` | 部品の文字列を書き換える |
| 命令 | `UIENABLE id, flag` | 0 で押せなくする |
| 命令 | `UIFOCUS id` | 入力ボックスにフォーカスする |
| 命令 | `UICLR [id]` | 部品を消す(id なしなら全部)。その部品の `ON` の登録も消える |
| 命令 | `DIALOG text$` | メッセージと OK ボタンのダイアログ |
| 関数 | `UIDIALOG()` | ダイアログが開いている間は 1 |

## 音

| 種別 | 書式 | 説明 |
|---|---|---|
| 命令 | `BEEP [n]` | ビープ音(Android のみ) |
| 命令 | `SEPLAY file$` | 効果音(Android のみ。assets のファイル名) |
| 命令 | `BGMPLAY file$` | BGM をループ再生(Android のみ) |
| 命令 | `BGMSTOP` | BGM を止める(Android のみ) |
| 命令 | `VOLUME 0〜100` | 音量(Android のみ) |

## スプライト(未実装)

| 種別 | 書式 | 説明 |
|---|---|---|
| 命令 | `SPSET ...` | 未実装。引数を受け取って何もしない |
| 命令 | `SPOFS ...` | 未実装 |
| 命令 | `SPCHR ...` | 未実装 |
| 命令 | `SPSCALE ...` | 未実装 |
| 命令 | `SPROT ...` | 未実装 |
| 命令 | `SPCLR ...` | 未実装 |
| 命令 | `SPCOL ...` | 未実装 |

## 予約語

次の語は変数・関数・構造体・引数の名前に使えません(大文字小文字は区別されません)。

`VAR` `DIM` `CONST` `GLOBAL` `OPTION` `STRICT` `USE` `COMMON` `STRUCT` `ENDSTRUCT` `DEF` `END` `OUT` `REF` `AS` `IF` `THEN` `ELSE` `ELSEIF` `ENDIF` `FOR` `TO` `STEP` `IN` `NEXT` `WHILE` `WEND` `REPEAT` `UNTIL` `CASE` `WHEN` `OTHERWISE` `ENDCASE` `BREAK` `CONTINUE` `GOTO` `GOSUB` `RETURN` `TRY` `CATCH` `ENDTRY` `THROW` `ON` `CALL` `OFF` `PRINT` `REM` `AND` `OR` `XOR` `NOT` `DIV` `MOD` `TRUE` `FALSE`

組み込み命令・関数の名前(上の表)も同様に予約されています。

## 組み込み定数

| 定数 | 内容 |
|---|---|
| `#E_RANGE` | 1 配列などの範囲外 |
| `#E_TYPE` | 2 型の不一致 |
| `#E_DIV0` | 3 ゼロ除算 |
| `#E_KEY` | 4 辞書にキーがない |
| `#E_IO` | 5 ファイルの読み書きに失敗 |
| `#E_ARG` | 6 引数が不正 |
| `#E_STACK` | 7 呼び出しが深すぎる |
| `#E_MEMORY` | 8 メモリ不足 |
| `#BLACK` | 色 0xFF000000 |
| `#WHITE` | 色 0xFFFFFFFF |
| `#RED` | 色 0xFFFF0000 |
| `#GREEN` | 色 0xFF00FF00 |
| `#BLUE` | 色 0xFF0000FF |
| `#YELLOW` | 色 0xFFFFFF00 |
| `#CYAN` | 色 0xFF00FFFF |
| `#MAGENTA` | 色 0xFFFF00FF |
| `#GRAY` | 色 0xFF808080 |
| `#ORANGE` | 色 0xFFFFA500 |
| `#PI` | 円周率 3.14159… |


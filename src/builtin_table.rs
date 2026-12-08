//! The single source of truth for every built-in command and function: its name, whether it
//! returns a value, its syntax and a one-line description. The interpreter, the static checks and
//! the generated reference (`docs/reference.md`) all read this table, and a test keeps it in sync
//! with the implementation in builtins.rs.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// returns a value; callable in expressions as `NAME(...)` and as a statement (the value is dropped)
    Func,
    /// returns nothing; callable only as a statement, `NAME args` or `NAME(args)`
    Cmd,
}

pub struct Info {
    pub cat: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub sig: &'static str,
    pub doc: &'static str,
}

const fn f(cat: &'static str, name: &'static str, sig: &'static str, doc: &'static str) -> Info {
    Info { cat, name, kind: Kind::Func, sig, doc }
}
const fn c(cat: &'static str, name: &'static str, sig: &'static str, doc: &'static str) -> Info {
    Info { cat, name, kind: Kind::Cmd, sig, doc }
}

pub const CATEGORIES: &[&str] = &["文字列", "数学", "時間・実行制御", "配列", "辞書", "保存", "入力", "描画", "UI", "音", "スプライト(未実装)"];

pub const BUILTINS: &[Info] = &[
    // ---- 文字列 ----
    f("文字列", "LEN", "LEN(x)", "文字列の文字数、配列・辞書の要素数"),
    f("文字列", "LEFT$", "LEFT$(s$, n)", "先頭から n 文字"),
    f("文字列", "RIGHT$", "RIGHT$(s$, n)", "末尾から n 文字"),
    f("文字列", "MID$", "MID$(s$, pos [, n])", "pos(0 始まり)から n 文字。n を省くと最後まで"),
    f("文字列", "INSTR", "INSTR(s$, t$ [, start])", "t$ が最初に現れる位置(0 始まり)。なければ -1"),
    f("文字列", "UPPER$", "UPPER$(s$)", "大文字にする"),
    f("文字列", "LOWER$", "LOWER$(s$)", "小文字にする"),
    f("文字列", "CHR$", "CHR$(code)", "文字コードから 1 文字の文字列を作る"),
    f("文字列", "ASC", "ASC(s$)", "先頭の文字のコード。空文字列は #E_ARG"),
    f("文字列", "STR$", "STR$(x)", "数値を文字列にする"),
    f("文字列", "VAL", "VAL(s$)", "文字列を数値にする(`&H` 16 進、`&B` 2 進も可)。読めなければ 0"),
    f("文字列", "SPLIT", "SPLIT(s$, sep$)", "sep$ で分けた文字列の配列。sep$ が空なら 1 文字ずつ"),
    f("文字列", "JOIN$", "JOIN$(a$[], sep$)", "配列の要素を sep$ でつないだ文字列"),
    f("文字列", "FORMAT$", "FORMAT$(fmt$, ...)", "書式文字列(`%d %i %f %s %x %X %b`、幅・`0` 埋め・`-`・`+`・`.精度`)"),
    // ---- 数学 ----
    f("数学", "SIN", "SIN(x)", "正弦(ラジアン)"),
    f("数学", "COS", "COS(x)", "余弦(ラジアン)"),
    f("数学", "TAN", "TAN(x)", "正接(ラジアン)"),
    f("数学", "ATAN", "ATAN(y [, x])", "逆正接。2 引数なら atan2(y, x)"),
    f("数学", "SQR", "SQR(x)", "平方根。負数は #E_ARG"),
    f("数学", "ABS", "ABS(x)", "絶対値(整数は整数のまま)"),
    f("数学", "FLOOR", "FLOOR(x)", "切り捨て(整数を返す)"),
    f("数学", "ROUND", "ROUND(x)", "四捨五入(整数を返す)"),
    f("数学", "MIN", "MIN(a, b, ...) / MIN(array)", "最小値"),
    f("数学", "MAX", "MAX(a, b, ...) / MAX(array)", "最大値"),
    f("数学", "POW", "POW(x, y)", "x の y 乗(実数)"),
    f("数学", "RND", "RND(n)", "0〜n-1 の整数の乱数(n は 1 以上)"),
    f("数学", "RNDF", "RNDF()", "0 以上 1 未満の実数の乱数"),
    c("数学", "RANDOMIZE", "RANDOMIZE [seed]", "乱数列を seed で固定する。省略すると毎回変わる"),
    // ---- 時間・実行制御 ----
    f("時間・実行制御", "MAINCNT", "MAINCNT()", "プログラム開始からの経過ミリ秒"),
    f("時間・実行制御", "TIME$", "TIME$()", "現在時刻 `HH:MM:SS`(UTC)"),
    f("時間・実行制御", "DATE$", "DATE$()", "今日の日付 `YYYY/MM/DD`(UTC)"),
    c("時間・実行制御", "WAIT", "WAIT ms", "ms ミリ秒待つ"),
    c("時間・実行制御", "VSYNC", "VSYNC [n]", "n フレーム(既定 1)待つ。画面の更新と入力の取り込みはここで行われる"),
    c("時間・実行制御", "XSCREEN", "XSCREEN w, h", "論理解像度を変える(1〜4096)"),
    // ---- 配列 ----
    c("配列", "PUSH", "PUSH a[], v, ...", "末尾に追加する"),
    f("配列", "POP", "POP(a[])", "末尾を取り出す。空なら #E_RANGE"),
    c("配列", "UNSHIFT", "UNSHIFT a[], v, ...", "先頭に追加する"),
    f("配列", "SHIFT", "SHIFT(a[])", "先頭を取り出す。空なら #E_RANGE"),
    c("配列", "INSERT", "INSERT a[], index, v", "index の位置に挿入する"),
    f("配列", "REMOVE", "REMOVE(a[], index)", "index の要素を取り除いて返す"),
    c("配列", "SORT", "SORT a[]", "昇順に並べ替える(数値どうし、文字列どうし)"),
    c("配列", "REVERSE", "REVERSE a[]", "逆順にする"),
    f("配列", "COPY", "COPY(x)", "配列・辞書の複製(入れ子も複製する)"),
    // ---- 辞書 ----
    f("辞書", "GET", "GET(d{}, key$, default)", "key$ の値。なければ default"),
    f("辞書", "HAS", "HAS(d{}, key$)", "key$ があれば 1"),
    c("辞書", "DEL", "DEL d{}, key$", "key$ を削除する。なければ #E_KEY"),
    f("辞書", "KEYS$", "KEYS$(d{})", "キー(挿入順)の配列"),
    // ---- 保存 ----
    f("保存", "PREF", "PREF(key$, default)", "設定を読む。型は default の型で決まる(命令として `PREF key$, v` と書くと PREFSET と同じ)"),
    c("保存", "PREFSET", "PREFSET key$, value", "設定を書く(数値か文字列)"),
    c("保存", "PREFDEL", "PREFDEL key$", "設定を削除する"),
    c("保存", "SAVE", "SAVE name$, text$", "アプリ専用領域にファイルを書く"),
    f("保存", "LOAD$", "LOAD$(name$)", "アプリ専用領域のファイルを読む"),
    f("保存", "EXISTS", "EXISTS(name$)", "ファイルがあれば 1"),
    c("保存", "FILEDEL", "FILEDEL name$", "ファイルを削除する"),
    // ---- 入力 ----
    c("入力", "TOUCH", "TOUCH id OUT t, x, y", "id(0〜9)の指の状態。t は押している間 1、x・y は論理座標"),
    f("入力", "TOUCHDOWN", "TOUCHDOWN(id)", "指を置いたフレームだけ 1"),
    f("入力", "TOUCHUP", "TOUCHUP(id)", "指を離したフレームだけ 1"),
    f("入力", "TOUCHCOUNT", "TOUCHCOUNT()", "いま画面を押している指の数"),
    f("入力", "BUTTON", "BUTTON(id)", "ボタン入力(未対応。常に 0)"),
    f("入力", "KEYBOARD", "KEYBOARD()", "打たれたキー名。なければ \"\"(1 文字の英字は大文字、`LEFT` `RIGHT` `UP` `DOWN` `SPACE` `ENTER` `BACKSPACE` など)"),
    c("入力", "ACCEL", "ACCEL OUT x, y, z", "加速度センサー"),
    c("入力", "GYRO", "GYRO OUT x, y, z", "ジャイロ(常に 0)"),
    c("入力", "SAFEAREA", "SAFEAREA OUT l, t, r, b", "ノッチ・システムバーを避ける余白(論理座標)"),
    // ---- 描画 ----
    f("描画", "RGB", "RGB(r, g, b) / RGB(a, r, g, b)", "色を作る(各 0〜255)"),
    c("描画", "GCLS", "GCLS [color]", "画面を塗りつぶす(既定は黒)"),
    c("描画", "GCOLOR", "GCOLOR color", "描画色を決める(既定は白)"),
    c("描画", "GPSET", "GPSET x, y [, color]", "点"),
    c("描画", "GLINE", "GLINE x1, y1, x2, y2 [, color]", "線"),
    c("描画", "GBOX", "GBOX x1, y1, x2, y2 [, color]", "四角の枠"),
    c("描画", "GFILL", "GFILL x1, y1, x2, y2 [, color]", "塗りつぶした四角"),
    c("描画", "GCIRCLE", "GCIRCLE x, y, r [, color]", "円の輪郭"),
    c("描画", "GPRINT", "GPRINT x, y, text [, color [, scale]]", "文字(5×7 の英数字・記号)。scale は 1〜16"),
    // ---- UI ----
    c("UI", "UIBUTTON", "UIBUTTON id, x, y, w, h, label$", "ボタン"),
    c("UI", "UITEXT", "UITEXT id, x, y, text$ [, color [, scale]]", "文字(ラベル)"),
    c("UI", "UIINPUT", "UIINPUT id, x, y, w, h [, initial$]", "1 行の入力ボックス"),
    f("UI", "UIPRESSED", "UIPRESSED(id)", "ボタンが押されたフレームだけ 1"),
    f("UI", "UISUBMIT", "UISUBMIT(id)", "入力ボックスで Enter が押されたフレームだけ 1"),
    f("UI", "UIVALUE$", "UIVALUE$(id)", "部品の文字列(入力ボックスなら入力内容)"),
    c("UI", "UISET", "UISET id, text$", "部品の文字列を書き換える"),
    c("UI", "UIENABLE", "UIENABLE id, flag", "0 で押せなくする"),
    c("UI", "UIFOCUS", "UIFOCUS id", "入力ボックスにフォーカスする"),
    c("UI", "UICLR", "UICLR [id]", "部品を消す(id なしなら全部)。その部品の `ON` の登録も消える"),
    c("UI", "DIALOG", "DIALOG text$", "メッセージと OK ボタンのダイアログ"),
    f("UI", "UIDIALOG", "UIDIALOG()", "ダイアログが開いている間は 1"),
    // ---- 音 ----
    c("音", "BEEP", "BEEP [n]", "ビープ音(Android のみ)"),
    c("音", "SEPLAY", "SEPLAY file$", "効果音(Android のみ。assets のファイル名)"),
    c("音", "BGMPLAY", "BGMPLAY file$", "BGM をループ再生(Android のみ)"),
    c("音", "BGMSTOP", "BGMSTOP", "BGM を止める(Android のみ)"),
    c("音", "VOLUME", "VOLUME 0〜100", "音量(Android のみ)"),
    // ---- スプライト ----
    c("スプライト(未実装)", "SPSET", "SPSET ...", "未実装。引数を受け取って何もしない"),
    c("スプライト(未実装)", "SPOFS", "SPOFS ...", "未実装"),
    c("スプライト(未実装)", "SPCHR", "SPCHR ...", "未実装"),
    c("スプライト(未実装)", "SPSCALE", "SPSCALE ...", "未実装"),
    c("スプライト(未実装)", "SPROT", "SPROT ...", "未実装"),
    c("スプライト(未実装)", "SPCLR", "SPCLR ...", "未実装"),
    c("スプライト(未実装)", "SPCOL", "SPCOL ...", "未実装"),
];

/// Built-in constants (`#NAME`).
pub const CONSTS: &[(&str, &str)] = &[
    ("E_RANGE", "1 配列などの範囲外"),
    ("E_TYPE", "2 型の不一致"),
    ("E_DIV0", "3 ゼロ除算"),
    ("E_KEY", "4 辞書にキーがない"),
    ("E_IO", "5 ファイルの読み書きに失敗"),
    ("E_ARG", "6 引数が不正"),
    ("E_STACK", "7 呼び出しが深すぎる"),
    ("E_MEMORY", "8 メモリ不足"),
    ("BLACK", "色 0xFF000000"),
    ("WHITE", "色 0xFFFFFFFF"),
    ("RED", "色 0xFFFF0000"),
    ("GREEN", "色 0xFF00FF00"),
    ("BLUE", "色 0xFF0000FF"),
    ("YELLOW", "色 0xFFFFFF00"),
    ("CYAN", "色 0xFF00FFFF"),
    ("MAGENTA", "色 0xFFFF00FF"),
    ("GRAY", "色 0xFF808080"),
    ("ORANGE", "色 0xFFFFA500"),
    ("PI", "円周率 3.14159…"),
];

/// Reserved words: they cannot be used as names of variables, functions, structs or parameters.
pub const KEYWORDS: &[&str] = &[
    "VAR", "DIM", "CONST", "GLOBAL", "OPTION", "STRICT", "USE", "COMMON", "STRUCT", "ENDSTRUCT", "DEF", "END", "OUT", "REF", "AS",
    "IF", "THEN", "ELSE", "ELSEIF", "ENDIF", "FOR", "TO", "STEP", "IN", "NEXT", "WHILE", "WEND", "REPEAT", "UNTIL",
    "CASE", "WHEN", "OTHERWISE", "ENDCASE", "BREAK", "CONTINUE", "GOTO", "GOSUB", "RETURN", "TRY", "CATCH", "ENDTRY", "THROW",
    "ON", "CALL", "OFF", "PRINT", "REM", "AND", "OR", "XOR", "NOT", "DIV", "MOD", "TRUE", "FALSE",
];

pub fn is_keyword(name: &str) -> bool {
    KEYWORDS.contains(&name)
}

pub fn lookup(name: &str) -> Option<&'static Info> {
    BUILTINS.iter().find(|i| i.name == name)
}

pub fn is_builtin(name: &str) -> bool {
    lookup(name).is_some()
}

pub fn is_builtin_const(name: &str) -> bool {
    CONSTS.iter().any(|(n, _)| *n == name)
}

/// The text of docs/reference.md (generated by `pocbc doc`; a test checks the committed file is current).
pub fn reference_markdown() -> String {
    let mut s = String::new();
    s.push_str("---\nlayout: page\ntitle: 組み込み命令リファレンス\n---\n\n");
    s.push_str("# 組み込み命令リファレンス\n\n");
    s.push_str("<!-- このファイルは `pocbc doc` で生成されます。直接編集しないでください(元は src/builtin_table.rs)。 -->\n\n");
    s.push_str("**関数**は値を返し、式の中で `NAME(...)` と書けます(文として書くと値は捨てられます)。\n");
    s.push_str("**命令**は値を返さず、文としてだけ使えます(`NAME 引数, ...` でも `NAME(引数, ...)` でも書けます)。\n");
    s.push_str("関数は、引数がなくても `()` を付けて呼びます。\n\n");
    for cat in CATEGORIES {
        s.push_str(&format!("## {}\n\n| 種別 | 書式 | 説明 |\n|---|---|---|\n", cat));
        for i in BUILTINS.iter().filter(|i| i.cat == *cat) {
            let kind = if i.kind == Kind::Func { "関数" } else { "命令" };
            s.push_str(&format!("| {} | `{}` | {} |\n", kind, i.sig, i.doc.replace('|', "\\|")));
        }
        s.push('\n');
    }
    s.push_str("## 予約語\n\n次の語は変数・関数・構造体・引数の名前に使えません(大文字小文字は区別されません)。\n\n");
    s.push_str(&KEYWORDS.iter().map(|k| format!("`{}`", k)).collect::<Vec<_>>().join(" "));
    s.push_str("\n\n組み込み命令・関数の名前(上の表)も同様に予約されています。\n\n");
    s.push_str("## 組み込み定数\n\n| 定数 | 内容 |\n|---|---|\n");
    for (n, d) in CONSTS {
        s.push_str(&format!("| `#{}` | {} |\n", n, d));
    }
    s.push('\n');
    s
}

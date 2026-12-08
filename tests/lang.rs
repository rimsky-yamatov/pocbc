//! Language consistency rules (docs/spec.md): naming, commands vs functions, equality, callbacks.
use pocbc_core::interp::{Bundle, Interp, Options, SourceFile};
use pocbc_core::SharedBuf;

fn run_with(src: &str, script: Option<&str>, frames: Option<u64>) -> Result<String, String> {
    let (src, script) = (src.to_string(), script.map(|s| s.to_string()));
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || {
            let buf = SharedBuf::default();
            let opts = Options { fast: true, max_frames: frames, script, data_dir: std::env::temp_dir().join("pocbc-lang-test"), ..Options::default() };
            let bundle = Bundle::from_sources(vec![SourceFile { path: "main.pbas".into(), source: src }]);
            let mut it = Interp::new(bundle, opts, Box::new(buf.clone()))?;
            let r = it.run();
            let out = String::from_utf8_lossy(&buf.0.borrow()).to_string();
            r.map(|_| out)
        })
        .unwrap()
        .join()
        .unwrap()
}

fn run(src: &str) -> Result<String, String> {
    run_with(src, None, None)
}

fn err(src: &str) -> String {
    run(src).expect_err("expected an error")
}

// ---------- names ----------
#[test]
fn builtin_names_are_reserved() {
    for (src, name) in [
        ("DEF MAIN\n VAR LEN = 1\nEND\n", "LEN"),
        ("DEF MAIN\n DIM PUSH[3]\nEND\n", "PUSH"),
        ("DEF PUSH\nEND\nDEF MAIN\nEND\n", "PUSH"),
        ("DEF F(MIN)\nEND\nDEF MAIN\nEND\n", "MIN"),
        ("DEF MAIN\n ABS = 3\nEND\n", "ABS"),
        ("DEF MAIN\n FOR GCLS = 0 TO 1 : NEXT\nEND\n", "GCLS"),
        ("STRUCT RGB\n R\nENDSTRUCT\nDEF MAIN\nEND\n", "RGB"),
        ("DEF F OUT TIME$\nEND\nDEF MAIN\nEND\n", "TIME$"),
    ] {
        let e = err(src);
        assert!(e.contains("組み込みの名前") && e.contains(name), "{}: {}", name, e);
    }
    let e = err("CONST #PI = 3\nDEF MAIN\nEND\n");
    assert!(e.contains("組み込みの定数"), "{}", e);
    // similar but different names are fine
    assert!(run("DEF MAIN\n VAR LEN% = 1, LENGTH = 2, PUSHED$ = \"x\"\n PRINT LEN%, LENGTH, PUSHED$\nEND\n").is_ok());
}

#[test]
fn out_and_return_value_cannot_be_mixed() {
    let e = err("DEF F(A%) OUT R%\n R% = A%\n RETURN 5\nEND\nDEF MAIN\nEND\n");
    assert!(e.contains("OUT") && e.contains("RETURN"), "{}", e);
    // a bare RETURN is fine in a function with OUT
    assert_eq!(run("DEF F(A%) OUT R%\n R% = A%\n IF A% > 1 THEN RETURN\n R% = 0\nEND\nDEF MAIN\n PRINT F(5), F(1)\nEND\n").unwrap(), "5\t0\n");
}

// ---------- commands vs functions ----------
#[test]
fn commands_cannot_be_used_in_expressions() {
    let e = err("DEF MAIN\n X = GCLS()\nEND\n");
    assert!(e.contains("GCLS は命令"), "{}", e);
    let e = err("DEF HIT(A%)\n PRINT A%\nEND\nDEF MAIN\n X = HIT(1)\nEND\n");
    assert!(e.contains("HIT は命令"), "{}", e);
    // functions: a type suffix, one OUT, or RETURN expr -- all fine in expressions, and as statements
    let src = "DEF A%(X%)\n RETURN X% + 1\nEND\nDEF B(X) OUT R\n R = X * 2\nEND\nDEF C(X)\n RETURN X / 2\nEND\nDEF D$()\n RETURN \"d\"\nEND\nDEF MAIN\n PRINT A%(1), B(2), C(9), D$()\n A%(1)\n B(1)\n POP([1])\nEND\n";
    assert_eq!(run(src).unwrap(), "2\t4\t4.5\td\n");
}

#[test]
fn functions_need_parentheses_even_without_arguments() {
    for name in ["MAINCNT", "TIME$", "RNDF", "KEYBOARD", "TOUCHCOUNT"] {
        let e = err(&format!("DEF MAIN\n X = {}\nEND\n", name));
        assert!(e.contains("()"), "{}: {}", name, e);
    }
    assert!(run("DEF MAIN\n X = MAINCNT() + RNDF() + TOUCHCOUNT()\n S$ = TIME$() + KEYBOARD()\nEND\n").is_ok());
    // user functions follow the same rule
    assert!(run("DEF F%()\n RETURN 1\nEND\nDEF MAIN\n PRINT F%()\nEND\n").is_ok());
}

// ---------- equality ----------
#[test]
fn arrays_dicts_and_structs_compare_by_value() {
    let src = "STRUCT P\n X\n NAME$\n TAGS$[]\nENDSTRUCT
DEF MAIN
  VAR A% = [1, 2, [3, 4]], B% = [1, 2, [3, 4]], C% = [1, 2]
  PRINT A% == B%, A% != B%, A% == C%, COPY(A%) == A%
  DIM D%{} = {\"X\": 1, \"Y\": 2}
  DIM E%{} = {\"Y\": 2, \"X\": 1}
  DIM F%{} = {\"X\": 1}
  PRINT D% == E%, D% == F%
  VAR P1 AS P, P2 AS P
  P1 = P(1, \"A\", [\"t\"])
  P2 = P1
  PRINT P1 == P2
  P2.TAGS$[0] = \"u\"
  PRINT P1 == P2, P1 != P2
  PRINT A% == 1, [1] == \"x\"
END
";
    assert_eq!(run(src).unwrap(), "1\t0\t0\t1\n1\t0\n1\n0\t1\n0\t0\n");
    // ordering is still only for numbers and strings
    assert!(err("DEF MAIN\n PRINT [1] < [2]\nEND\n").contains("大小を比較できません"));
}

// ---------- ON: registration ----------
#[test]
fn on_validates_its_handler() {
    let e = err("DEF MAIN\n ON PAUSE CALL NOPE\nEND\n");
    assert!(e.contains("NOPE") && e.contains("定義されていません"), "{}", e);
    let e = err("DEF H(A, B)\nEND\nDEF MAIN\n ON CLICK 1 CALL H\nEND\n");
    assert!(e.contains("引数は1個まで"), "{}", e);
    let e = err("DEF H(A)\nEND\nDEF MAIN\n ON PAUSE CALL H\nEND\n");
    assert!(e.contains("引数なし"), "{}", e);
    // syntax: events and ids are checked while parsing
    assert!(err("DEF MAIN\n ON NOPE CALL F\nEND\n").contains("未対応のイベント"));
    assert!(err("DEF H\nEND\nDEF MAIN\n ON CLICK CALL H\nEND\n").contains("id が必要"));
    assert!(run("DEF H\nEND\nDEF MAIN\n ON PAUSE CALL H\n ON PAUSE OFF\n ON CLICK 3 CALL H\n ON CLICK 3 OFF\nEND\n").is_ok());
}

// ---------- ON: callbacks ----------
const CALLBACKS: &str = "DEF ONCLICK(ID%)
  PRINT \"CLICK\", ID%
END
DEF ONCHANGE(ID%)
  PRINT \"CHANGE\", ID%, UIVALUE$(ID%)
END
DEF ONSUBMIT(ID%)
  PRINT \"SUBMIT\", UIVALUE$(ID%)
END
DEF NOARGS
  PRINT \"NOARGS\"
END
DEF MAIN
  UIBUTTON 1, 10, 10, 100, 40, \"A\"
  UIBUTTON 2, 10, 60, 100, 40, \"B\"
  UIINPUT 3, 10, 110, 200, 30
  ON CLICK 1 CALL ONCLICK
  ON CLICK 2 CALL NOARGS
  ON CHANGE 3 CALL ONCHANGE
  ON SUBMIT 3 CALL ONSUBMIT
  WHILE TRUE
    IF UIPRESSED(1) THEN PRINT \"POLLED\"
    VSYNC 1
  WEND
END
";

#[test]
fn ui_callbacks_run_inside_vsync() {
    let script = "1 down 0 50 30\n2 up 0\n3 down 0 50 80\n4 up 0\n5 down 0 50 120\n6 up 0\n7 key hi\n8 key BACKSPACE\n9 key ENTER\n";
    let out = run_with(CALLBACKS, Some(script), Some(12)).unwrap();
    // the callback fires when the click happens; polling UIPRESSED keeps working next to it
    assert_eq!(out, "CLICK\t1\nPOLLED\nNOARGS\nCHANGE\t3\thi\nCHANGE\t3\th\nSUBMIT\th\n");
}

#[test]
fn callbacks_can_be_removed_and_follow_uiclr() {
    let src = "DEF H(ID%)\n PRINT \"H\", ID%\nEND
DEF MAIN
  UIBUTTON 1, 10, 10, 100, 40, \"A\"
  UIBUTTON 2, 10, 60, 100, 40, \"B\"
  ON CLICK 1 CALL H
  ON CLICK 2 CALL H
  WHILE TRUE
    VSYNC 1
    IF TOUCHDOWN(0) THEN
      ON CLICK 1 OFF
      UICLR 2
      UIBUTTON 2, 10, 60, 100, 40, \"B\"
    ENDIF
  WEND
END
";
    // 1st: click A -> H 1; a tap outside (frame 4) removes handler 1 and clears 2; later clicks do nothing
    let script = "1 down 0 50 30\n2 up 0\n4 down 0 300 300\n5 up 0\n6 down 0 50 30\n7 up 0\n8 down 0 50 80\n9 up 0\n";
    assert_eq!(run_with(src, Some(script), Some(12)).unwrap(), "H\t1\n");
}

#[test]
fn callbacks_must_not_call_vsync_and_errors_propagate() {
    let src = "DEF BAD\n VSYNC 1\nEND\nDEF MAIN\n UIBUTTON 1, 0, 0, 50, 50, \"A\"\n ON CLICK 1 CALL BAD\n WHILE TRUE\n VSYNC 1\n WEND\nEND\n";
    let e = run_with(src, Some("1 down 0 10 10\n2 up 0\n"), Some(6)).unwrap_err();
    assert!(e.contains("コールバックの中では VSYNC"), "{}", e);
    // a TRY around VSYNC catches an error raised by a callback
    let src = "DEF BAD\n PRINT 1 / 0\nEND\nDEF MAIN\n UIBUTTON 1, 0, 0, 50, 50, \"A\"\n ON CLICK 1 CALL BAD\n TRY\n WHILE TRUE\n VSYNC 1\n WEND\n CATCH M$, C%\n PRINT \"CAUGHT\", C%\n ENDTRY\nEND\n";
    assert_eq!(run_with(src, Some("1 down 0 10 10\n2 up 0\n"), Some(6)).unwrap(), "CAUGHT\t3\n");
}

#[test]
fn lifecycle_handlers_use_the_same_on_syntax() {
    let src = "DEF P\n PRINT \"PAUSE\"\nEND\nDEF R\n PRINT \"RESUME\"\nEND\nDEF B%()\n PRINT \"BACK\"\n RETURN TRUE\nEND\nON PAUSE CALL P\nON RESUME CALL R\nON BACK CALL B%\nDEF MAIN\n WHILE TRUE\n VSYNC 1\n WEND\nEND\n";
    assert_eq!(run_with(src, Some("1 pause\n2 resume\n3 back\n"), Some(6)).unwrap(), "PAUSE\nRESUME\nBACK\n");
}

// ---------- the builtin table is the single source of truth ----------
#[test]
fn builtin_table_matches_the_implementation() {
    use std::collections::BTreeSet;
    let code = include_str!("../src/builtins.rs");
    let mut arms = BTreeSet::new();
    for line in code.lines() {
        let l = line.trim_start();
        if line.len() - l.len() != 12 || !l.starts_with('"') || !l.contains(" =>") {
            continue;
        }
        for part in l.split(" =>").next().unwrap().split(" | ") {
            arms.insert(part.trim_matches('"').to_string());
        }
    }
    let table: BTreeSet<String> = pocbc_core::builtin_table::BUILTINS.iter().map(|i| i.name.to_string()).collect();
    assert_eq!(arms, table, "builtins.rs arms and builtin_table.rs must list the same names");
    assert_eq!(table.len(), pocbc_core::builtin_table::BUILTINS.len(), "duplicate names in the table");
    // constants
    let interp = include_str!("../src/interp.rs");
    let from = interp.find("pub fn builtin_const").unwrap();
    let body = &interp[from..from + interp[from..].find("\n}\n").unwrap()];
    let consts: BTreeSet<String> = body.lines().filter_map(|l| l.trim().strip_prefix('"').and_then(|r| r.split('"').next()).map(|s| s.to_string())).collect();
    let tab: BTreeSet<String> = pocbc_core::builtin_table::CONSTS.iter().map(|(n, _)| n.to_string()).collect();
    assert_eq!(consts, tab, "builtin_const() and CONSTS must list the same names");
}

#[test]
fn reference_page_is_generated_from_the_table() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/reference.md");
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(committed, pocbc_core::builtin_table::reference_markdown(), "docs/reference.md is stale: run `pocbc doc > docs/reference.md`");
}

#[test]
fn keywords_are_reserved_names() {
    for (src, name) in [
        ("DEF MAIN\n VAR STEP = 1\nEND\n", "STEP"),
        ("DEF MAIN\n VAR OFF% = 1\nEND\n", "OFF%"), // not a keyword: `OFF%` is a different name
        ("DEF F(IN)\nEND\nDEF MAIN\nEND\n", "IN"),
        ("STRUCT CALL\n X\nENDSTRUCT\nDEF MAIN\nEND\n", "CALL"),
    ] {
        let r = run(src);
        if name == "OFF%" {
            assert!(r.is_ok(), "{:?}", r);
        } else {
            let e = r.unwrap_err();
            assert!(e.contains("予約語") && e.contains(name), "{}: {}", name, e);
        }
    }
    // every keyword the parser treats specially is in the list
    for k in ["PRINT", "OFF", "CALL", "OUT", "REF", "STEP", "WEND", "ENDCASE"] {
        assert!(pocbc_core::builtin_table::is_keyword(k), "{}", k);
    }
}

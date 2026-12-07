//! UI widgets: buttons, labels, input boxes, dialogs (src/ui.rs).
use pocbc_core::interp::{Bundle, Interp, Options, SourceFile};
use pocbc_core::SharedBuf;

/// Run `src` with an input script; returns (stdout, composed last frame as RGB getter).
fn run(src: &str, script: &str, frames: u64) -> (String, Vec<u32>, i64) {
    let (src, script) = (src.to_string(), script.to_string());
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || {
            let buf = SharedBuf::default();
            let opts = Options { fast: true, max_frames: Some(frames), script: Some(script), data_dir: std::env::temp_dir().join("pocbc-ui-test"), ..Options::default() };
            let bundle = Bundle::from_sources(vec![SourceFile { path: "main.pbas".into(), source: src }]);
            let mut it = Interp::new(bundle, opts, Box::new(buf.clone())).unwrap();
            it.run().unwrap_or_else(|e| panic!("{}", e));
            let f = it.composed_frame();
            let out = String::from_utf8_lossy(&buf.0.borrow()).to_string();
            (out, f.px, f.w)
        })
        .unwrap()
        .join()
        .unwrap()
}

fn rgb(px: &[u32], w: i64, x: i64, y: i64) -> (u32, u32, u32) {
    let p = px[(y * w + x) as usize];
    ((p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF)
}

const APP: &str = "DEF MAIN
  UIBUTTON 1, 10, 10, 100, 40, \"GO\"
  UIINPUT 2, 10, 60, 200, 30
  UITEXT 3, 10, 110, \"HELLO\"
  WHILE TRUE
    IF UIPRESSED(1) THEN PRINT \"PRESSED\"
    IF UISUBMIT(2) THEN PRINT \"SUBMIT\", UIVALUE$(2)
    IF TOUCHDOWN(0) THEN PRINT \"GAMETOUCH\"
    VSYNC 1
  WEND
END
";

#[test]
fn buttons_inputs_and_touch_routing() {
    // tap the button (consumed by the UI) -> tap empty space (reaches the game) -> type into the input box
    let script = "1 down 0 50 30\n2 up 0 \n3 down 0 300 300\n4 up 0\n5 down 0 50 70\n6 up 0\n7 key abc def\n8 key BACKSPACE\n9 key ENTER\n";
    let (out, _, _) = run(APP, script, 14);
    assert_eq!(out, "PRESSED\nGAMETOUCH\nSUBMIT\tabc de\n");
}

#[test]
fn keys_go_to_keyboard_unless_an_input_has_focus() {
    let src = "DEF MAIN\n UIINPUT 1, 10, 10, 200, 30\n WHILE TRUE\n K$ = KEYBOARD()\n IF K$ != \"\" THEN PRINT \"KEY\", K$\n VSYNC 1\n WEND\nEND\n";
    // 'a' before focus -> KEYBOARD() (upper-cased); after tapping the box the text goes into the box
    let script = "1 key a\n3 down 0 20 20\n4 up 0\n5 key b\n7 down 0 300 500\n8 up 0\n9 key c\n";
    let (out, _, _) = run(src, script, 12);
    assert_eq!(out, "KEY\tA\nKEY\tC\n");
}

#[test]
fn widgets_are_drawn_on_top_and_show_pressed_state() {
    let src = "DEF MAIN\n GCLS RGB(0, 0, 0)\n UIBUTTON 1, 10, 10, 100, 40, \"GO\"\n UITEXT 2, 10, 100, \"HI\", #RED, 2\n WHILE TRUE\n VSYNC 1\n WEND\nEND\n";
    let (_, px, w) = run(src, "", 3);
    assert_eq!(rgb(&px, w, 14, 14), (60, 90, 160)); // button face
    assert_eq!(rgb(&px, w, 200, 200), (0, 0, 0)); // untouched background
    assert!((10..30).any(|x| rgb(&px, w, x, 104) == (255, 0, 0)) || (10..30).any(|x| (100..114).any(|y| rgb(&px, w, x, y) == (255, 0, 0)))); // label text
    // while the finger is down the button is highlighted
    let (_, px, w) = run(src, "2 down 0 50 30\n", 4);
    assert_eq!(rgb(&px, w, 14, 14), (140, 180, 240));
    // sliding off the button and releasing does not click it
    let src2 = "DEF MAIN\n UIBUTTON 1, 10, 10, 100, 40, \"GO\"\n WHILE TRUE\n IF UIPRESSED(1) THEN PRINT \"CLICK\"\n VSYNC 1\n WEND\nEND\n";
    let (out, _, _) = run(src2, "1 down 0 50 30\n2 move 0 300 300\n3 up 0\n5 down 0 50 30\n6 up 0\n", 9);
    assert_eq!(out, "CLICK\n");
}

#[test]
fn dialog_blocks_the_game_until_ok() {
    let src = "DEF MAIN\n DIALOG \"HELLO\\nWORLD\"\n SHOWN% = UIDIALOG()\n PRINT \"OPEN\", SHOWN%\n WHILE TRUE\n IF TOUCHDOWN(0) THEN PRINT \"GAMETOUCH\"\n IF NOT UIDIALOG() AND SHOWN% THEN PRINT \"CLOSED\" : SHOWN% = 0\n VSYNC 1\n WEND\nEND\n";
    // the dialog box is centred; its OK button for 2 text lines is centred at (180, 352)
    let script = "2 down 0 20 20\n3 up 0\n4 down 0 180 100\n5 up 0\n6 down 0 180 352\n7 up 0\n9 down 0 20 20\n10 up 0\n";
    let (out, _, _) = run(src, script, 12);
    assert_eq!(out, "OPEN\t1\nCLOSED\nGAMETOUCH\n");
}

#[test]
fn clearing_and_updating_widgets() {
    let src = "DEF MAIN
  UIBUTTON 1, 0, 0, 50, 50, \"A\"
  UIINPUT 2, 0, 60, 100, 30, \"start\"
  UITEXT 3, 0, 100, \"x\"
  UISET 2, \"changed\"
  UISET 3, \"abc\"
  PRINT UIVALUE$(2), UIVALUE$(3)
  UIENABLE 1, FALSE
  VSYNC 1
  UICLR 1
  TRY
    PRINT UIVALUE$(1)
  CATCH M$, C%
    PRINT \"GONE\", C%
  ENDTRY
  UICLR
  TRY
    PRINT UIVALUE$(2)
  CATCH M$, C%
    PRINT \"ALL GONE\"
  ENDTRY
  UIBUTTON 1, 0, 0, 50, 50, \"A\"
  UIBUTTON 1, 5, 5, 60, 60, \"B\"
  PRINT UIVALUE$(1)
END
";
    let (out, _, _) = run(src, "", 3);
    assert_eq!(out, "changed\tabc\nGONE\t6\nALL GONE\nB\n");
}

//! Drives the C ABI exactly like the Android host does (worker thread, ticks, input, frame readback).
use pocbc_core::bytecode;
use pocbc_core::ffi::*;
use std::time::{Duration, Instant};

fn pbc(src: &str) -> Vec<u8> {
    let ast = pocbc_core::parser::parse(src).unwrap();
    bytecode::encode(&[("main.pbas".to_string(), ast)], "name=t")
}

struct App {
    h: *mut Handle,
}

impl App {
    fn start(src: &str, w: i32, h: i32) -> App {
        let img = pbc(src);
        let dir = std::env::temp_dir().join(format!("pocbc-ffi-{}", std::process::id()));
        let d = dir.to_string_lossy().to_string();
        let h = unsafe { pocbc_start(img.as_ptr(), img.len(), d.as_ptr(), d.len(), w, h) };
        assert!(!h.is_null());
        App { h }
    }
    /// Pump display ticks until `f` is true or the timeout hits.
    fn wait(&self, what: &str, mut f: impl FnMut(&App) -> bool) {
        let t0 = Instant::now();
        while !f(self) {
            pocbc_tick(self.h);
            std::thread::sleep(Duration::from_millis(2));
            assert!(t0.elapsed() < Duration::from_secs(20), "timeout waiting for {}", what);
        }
    }
    fn log(&self) -> String {
        let mut buf = vec![0u8; 4096];
        let n = unsafe { pocbc_read_log(self.h, buf.as_mut_ptr(), buf.len()) };
        String::from_utf8_lossy(&buf[..n]).to_string()
    }
    fn error(&self) -> String {
        let mut buf = vec![0u8; 4096];
        let n = unsafe { pocbc_read_error(self.h, buf.as_mut_ptr(), buf.len()) };
        String::from_utf8_lossy(&buf[..n]).to_string()
    }
    fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let sz = pocbc_frame_size(self.h);
        let (w, h) = ((sz >> 32) as usize, (sz & 0xFFFF_FFFF) as usize);
        let mut buf = vec![0u8; w * h * 4];
        let g = unsafe { pocbc_frame_copy_rgba(self.h, buf.as_mut_ptr(), buf.len()) };
        assert!(g > 0);
        let o = (y * w + x) * 4;
        [buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]
    }
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe { pocbc_free(self.h) };
    }
}

const TAP: &str = "DEF MAIN
  VAR T%, X%, Y%
  WHILE TRUE
    IF TOUCHDOWN(0) THEN
      TOUCH 0 OUT T%, X%, Y%
      PRINT \"TAP\", X%, Y%
      GFILL X%-2, Y%-2, X%+2, Y%+2, #RED
    ENDIF
    VSYNC 1
  WEND
END
";

#[test]
fn touch_draws_and_frame_is_readable() {
    let app = App::start(TAP, 100, 120);
    assert_eq!(pocbc_frame_size(app.h), (100u64 << 32) | 120);
    app.wait("first frame", |a| pocbc_frame_gen(a.h) > 0);
    pocbc_touch(app.h, 0, 0, 50.0, 60.0);
    let mut log = String::new();
    app.wait("tap log", |a| {
        log.push_str(&a.log());
        log.contains("TAP")
    });
    assert_eq!(log, "TAP\t50\t60\n");
    app.wait("red pixel", |a| a.pixel(50, 60) == [255, 0, 0, 255]);
    assert_eq!(app.pixel(10, 10), [0, 0, 0, 255]);
    assert_eq!(pocbc_status(app.h), STATUS_RUNNING);
    pocbc_touch(app.h, 2, 0, 50.0, 60.0);
}

#[test]
fn unconsumed_back_exits_and_consumed_back_does_not() {
    let app = App::start("DEF MAIN\n WHILE TRUE\n VSYNC 1\n WEND\nEND\n", 64, 64);
    pocbc_event(app.h, 2);
    app.wait("back exit", |a| pocbc_status(a.h) != STATUS_RUNNING);
    assert_eq!(pocbc_status(app.h), STATUS_BACK_EXIT);

    let src = "DEF ASK%()\n PRINT \"ASKED\"\n RETURN TRUE\nEND\nON BACK CALL ASK%\nDEF ON_P\n PRINT \"PAUSED\"\nEND\nDEF ON_R\n PRINT \"RESUMED\"\nEND\nON PAUSE CALL ON_P\nON RESUME CALL ON_R\nDEF MAIN\n WHILE TRUE\n VSYNC 1\n WEND\nEND\n";
    let app = App::start(src, 64, 64);
    pocbc_event(app.h, 0);
    pocbc_event(app.h, 1);
    pocbc_event(app.h, 2);
    let mut log = String::new();
    app.wait("lifecycle log", |a| {
        log.push_str(&a.log());
        log.contains("ASKED")
    });
    assert_eq!(log, "PAUSED\nRESUMED\nASKED\n");
    assert_eq!(pocbc_status(app.h), STATUS_RUNNING);
}

#[test]
fn errors_stop_and_commands() {
    let app = App::start("DEF MAIN\n VSYNC 1\n PRINT 1 DIV 0\nEND\n", 64, 64);
    app.wait("error", |a| pocbc_status(a.h) != STATUS_RUNNING);
    assert_eq!(pocbc_status(app.h), STATUS_ERROR);
    assert_eq!(app.error(), "3: ゼロ除算です");

    let app = App::start("DEF MAIN\n SAFEAREA OUT L, T, R, B\n BEEP 3\n DIALOG \"HI\"\n PRINT L, T, R, B\n WHILE TRUE\n VSYNC 1\n WEND\nEND\n", 64, 64);
    pocbc_safe_area(app.h, 1, 24, 2, 48);
    let mut log = String::new();
    app.wait("safe area log", |a| {
        log.push_str(&a.log());
        log.contains('\n')
    });
    // the program may start before the insets arrive; both are valid, but commands must be queued
    assert!(log == "1\t24\t2\t48\n" || log == "0\t0\t0\t0\n", "{:?}", log);
    let mut buf = vec![0u8; 256];
    let n = unsafe { pocbc_poll_command(app.h, buf.as_mut_ptr(), buf.len()) };
    assert_eq!(&buf[..n], b"BEEP\t3");
    // DIALOG is drawn by the runtime's UI layer now, so the host gets no command for it
    let n = unsafe { pocbc_poll_command(app.h, buf.as_mut_ptr(), buf.len()) };
    assert_eq!(n, 0);
    pocbc_stop(app.h);
    assert_eq!(pocbc_status(app.h), STATUS_STOPPED);
}

#[test]
fn bad_image_reports_error() {
    let junk = b"not a pbc";
    let d = "x";
    let h = unsafe { pocbc_start(junk.as_ptr(), junk.len(), d.as_ptr(), d.len(), 32, 32) };
    let app = App { h };
    app.wait("decode error", |a| pocbc_status(a.h) != STATUS_RUNNING);
    assert_eq!(pocbc_status(app.h), STATUS_ERROR);
    assert!(app.error().contains("PBC1"));
}

#[test]
fn tapping_an_input_box_asks_the_host_for_the_keyboard() {
    let app = App::start("DEF MAIN\n UIINPUT 1, 10, 10, 200, 30\n WHILE TRUE\n IF UISUBMIT(1) THEN PRINT \"GOT\", UIVALUE$(1)\n VSYNC 1\n WEND\nEND\n", 360, 640);
    app.wait("first frame", |a| pocbc_frame_gen(a.h) > 0);
    pocbc_touch(app.h, 0, 0, 50.0, 20.0);
    pocbc_touch(app.h, 2, 0, 50.0, 20.0);
    let mut buf = vec![0u8; 256];
    let mut cmd = Vec::new();
    app.wait("UIFOCUS", |a| {
        let n = unsafe { pocbc_poll_command(a.h, buf.as_mut_ptr(), buf.len()) };
        cmd = buf[..n].to_vec();
        n > 0
    });
    assert_eq!(cmd, b"UIFOCUS\t1");
    for k in ["hi", "BACKSPACE", "!", "ENTER"] {
        unsafe { pocbc_key(app.h, k.as_ptr(), k.len()) };
        std::thread::sleep(Duration::from_millis(40));
    }
    let mut log = String::new();
    app.wait("submit", |a| {
        log.push_str(&a.log());
        log.contains("GOT")
    });
    assert_eq!(log, "GOT\th!\n");
    // Enter drops the focus, so the host is told to hide the keyboard
    let n = unsafe { pocbc_poll_command(app.h, buf.as_mut_ptr(), buf.len()) };
    assert_eq!(&buf[..n], b"UIFOCUS\t0");
}

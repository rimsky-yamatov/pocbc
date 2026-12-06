//! `pocbc run --web`: drives the browser host over real HTTP on an ephemeral port.
use pocbc_core::bytecode;
use pocbc_core::ffi::{STATUS_BACK_EXIT, STATUS_RUNNING};
use pocbc_core::web::{spawn, Server};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

fn start(src: &str, w: i32, h: i32) -> Server {
    let ast = pocbc_core::parser::parse(src).unwrap();
    let img = bytecode::encode(&[("main.pbas".to_string(), ast)], "name=t");
    let dir = std::env::temp_dir().join(format!("pocbc-web-{}", std::process::id()));
    spawn(&img, &dir.to_string_lossy(), w, h, 0).unwrap()
}

/// Minimal HTTP/1.1 client: returns (status line, headers, body).
fn http(port: u16, method: &str, path: &str) -> (String, String, Vec<u8>) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(s, "{} {} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n", method, path).unwrap();
    let mut data = Vec::new();
    s.read_to_end(&mut data).unwrap();
    let at = data.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&data[..at]).to_string();
    let (status, headers) = head.split_once("\r\n").unwrap_or((&head, ""));
    (status.to_string(), headers.to_string(), data[at + 4..].to_vec())
}

fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    let t0 = Instant::now();
    while !f() {
        std::thread::sleep(Duration::from_millis(5));
        assert!(t0.elapsed() < Duration::from_secs(20), "timeout waiting for {}", what);
    }
}

const TAP: &str = "DEF MAIN
  VAR T%, X%, Y%, K$
  WHILE TRUE
    K$ = KEYBOARD()
    IF K$ != \"\" THEN PRINT \"KEY\", K$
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
fn serves_page_frames_and_rejects_bad_requests() {
    let srv = start(TAP, 100, 120);
    let (st, h, body) = http(srv.port, "GET", "/");
    assert!(st.contains("200") && h.contains("text/html"));
    assert!(String::from_utf8_lossy(&body).contains("<canvas"));
    let (st, h, body) = http(srv.port, "GET", "/frame");
    assert!(st.contains("200") && h.contains("X-W: 100") && h.contains("X-H: 120"));
    assert_eq!(body.len(), 100 * 120 * 4);
    let (_, _, info) = http(srv.port, "GET", "/info");
    assert!(String::from_utf8_lossy(&info).starts_with("{\"w\":100,\"h\":120,"));
    assert!(http(srv.port, "GET", "/nope").0.contains("404"));
    assert!(http(srv.port, "POST", "/touch").0.contains("405"));
    srv.shutdown();
}

#[test]
fn touch_and_keys_reach_the_program() {
    let srv = start(TAP, 100, 120);
    assert!(http(srv.port, "GET", "/touch?k=0&id=0&x=50&y=60").0.contains("204"));
    let mut log = String::new();
    wait_for("tap log", || {
        log.push_str(&srv.take_log());
        log.contains("TAP")
    });
    assert_eq!(log, "TAP\t50\t60\n");
    http(srv.port, "GET", "/touch?k=2&id=0&x=50&y=60");
    // the red square shows up in the frame served over HTTP (RGBA)
    wait_for("red pixel", || {
        let (_, _, f) = http(srv.port, "GET", "/frame");
        let o = (60 * 100 + 50) * 4;
        f[o..o + 4] == [255, 0, 0, 255]
    });
    // keyboard: names and url-encoded text
    http(srv.port, "GET", "/key?s=LEFT");
    let mut log = String::new();
    wait_for("key log", || {
        log.push_str(&srv.take_log());
        log.contains("KEY")
    });
    assert_eq!(log, "KEY\tLEFT\n");
    http(srv.port, "GET", "/key?s=%E3%81%82");
    let mut log = String::new();
    wait_for("utf8 key", || {
        log.push_str(&srv.take_log());
        log.contains("KEY")
    });
    assert_eq!(log, "KEY\tあ\n");
    assert_eq!(srv.status(), STATUS_RUNNING);
    srv.shutdown();
}

#[test]
fn back_event_ends_the_program() {
    let srv = start("DEF MAIN\n WHILE TRUE\n VSYNC 1\n WEND\nEND\n", 64, 64);
    http(srv.port, "GET", "/event?c=2");
    wait_for("back exit", || srv.status() != STATUS_RUNNING);
    assert_eq!(srv.status(), STATUS_BACK_EXIT);
    srv.shutdown();
}

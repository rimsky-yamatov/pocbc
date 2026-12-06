//! `pocbc run --web`: play a program in the browser (canvas + mouse/touch/keyboard), no extra crates.
//!
//! A tiny HTTP server on 127.0.0.1 drives the same C-ABI host layer as the Android app (see ffi.rs):
//!   GET /            the page          GET /frame   RGBA frame (headers X-W, X-H, X-Gen)
//!   GET /touch?k=&id=&x=&y=            GET /event?c=0|1|2 (pause / resume / back)
//!   GET /key?s=NAME                    GET /info    {"w","h","gen","status"}
use crate::ffi::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

#[derive(Clone, Copy)]
struct H(*mut Handle);
// the handle is an opaque pointer whose operations are internally synchronised (see ffi.rs)
unsafe impl Send for H {}
unsafe impl Sync for H {}

pub struct Server {
    pub port: u16,
    h: H,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

const PAGE: &str = include_str!("web_page.html");

/// Start the program and the HTTP server. `port` 0 picks a free port.
pub fn spawn(img: &[u8], data_dir: &str, w: i32, h: i32, port: u16) -> std::io::Result<Server> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let handle = unsafe { pocbc_start(img.as_ptr(), img.len(), data_dir.as_ptr(), data_dir.len(), w, h) };
    if handle.is_null() {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "ランタイムを起動できません"));
    }
    let h = H(handle);
    let stop = Arc::new(AtomicBool::new(false));
    let mut threads = Vec::new();
    // display clock: one tick per 1/60 s paces VSYNC
    {
        let stop = stop.clone();
        threads.push(std::thread::spawn(move || {
            let h = h;
            while !stop.load(Ordering::SeqCst) {
                pocbc_tick(h.0);
                std::thread::sleep(Duration::from_micros(16_667));
            }
        }));
    }
    {
        let stop = stop.clone();
        threads.push(std::thread::spawn(move || {
            let h = h;
            while !stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((s, _)) => {
                        let _ = s.set_nonblocking(false);
                        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
                        std::thread::spawn(move || {
                            let h = h;
                            let _ = handle_conn(s, h);
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(2)),
                }
            }
        }));
    }
    Ok(Server { port, h, stop, threads })
}

impl Server {
    pub fn status(&self) -> i32 {
        pocbc_status(self.h.0)
    }
    /// Text printed by the program since the last call.
    pub fn take_log(&self) -> String {
        let mut out = Vec::new();
        let mut buf = vec![0u8; 4096];
        loop {
            let n = unsafe { pocbc_read_log(self.h.0, buf.as_mut_ptr(), buf.len()) };
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
        }
        String::from_utf8_lossy(&out).to_string()
    }
    pub fn error(&self) -> String {
        let mut buf = vec![0u8; 4096];
        let n = unsafe { pocbc_read_error(self.h.0, buf.as_mut_ptr(), buf.len()) };
        String::from_utf8_lossy(&buf[..n]).to_string()
    }
    pub fn shutdown(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        pocbc_stop(self.h.0);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        unsafe { pocbc_free(self.h.0) };
    }
}

fn query(q: &str, key: &str) -> Option<String> {
    q.split('&').find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v.to_string()))
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn respond(s: &mut TcpStream, code: &str, ctype: &str, extra: &str, body: &[u8]) -> std::io::Result<()> {
    write!(s, "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{}\r\n", code, ctype, body.len(), extra)?;
    s.write_all(body)?;
    s.flush()
}

fn handle_conn(mut s: TcpStream, h: H) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = s.read(&mut tmp)?;
        if n == 0 || buf.len() > 16 * 1024 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let head = String::from_utf8_lossy(&buf).to_string();
    let line = head.lines().next().unwrap_or("");
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    if method != "GET" {
        return respond(&mut s, "405 Method Not Allowed", "text/plain", "", b"GET only");
    }
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    let num = |k: &str| query(q, k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    match path {
        "/" => respond(&mut s, "200 OK", "text/html; charset=utf-8", "", PAGE.as_bytes()),
        "/info" => {
            let sz = pocbc_frame_size(h.0);
            let body = format!("{{\"w\":{},\"h\":{},\"gen\":{},\"status\":{}}}", sz >> 32, sz & 0xFFFF_FFFF, pocbc_frame_gen(h.0), pocbc_status(h.0));
            respond(&mut s, "200 OK", "application/json", "", body.as_bytes())
        }
        "/frame" => {
            let sz = pocbc_frame_size(h.0);
            let (w, hh) = (sz >> 32, sz & 0xFFFF_FFFF);
            let mut px = vec![0u8; (w * hh * 4) as usize];
            let gen = unsafe { pocbc_frame_copy_rgba(h.0, px.as_mut_ptr(), px.len()) };
            let extra = format!("X-W: {}\r\nX-H: {}\r\nX-Gen: {}\r\nAccess-Control-Expose-Headers: X-W, X-H, X-Gen\r\n", w, hh, gen);
            respond(&mut s, "200 OK", "application/octet-stream", &extra, &px)
        }
        "/touch" => {
            pocbc_touch(h.0, num("k") as i32, num("id") as i32, num("x") as f32, num("y") as f32);
            respond(&mut s, "204 No Content", "text/plain", "", b"")
        }
        "/event" => {
            pocbc_event(h.0, num("c") as i32);
            respond(&mut s, "204 No Content", "text/plain", "", b"")
        }
        "/key" => {
            let k = url_decode(&query(q, "s").unwrap_or_default());
            unsafe { pocbc_key(h.0, k.as_ptr(), k.len()) };
            respond(&mut s, "204 No Content", "text/plain", "", b"")
        }
        _ => respond(&mut s, "404 Not Found", "text/plain", "", b"not found"),
    }
}

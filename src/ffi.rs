//! C ABI (`pocbc_*`) and JNI entry points for embedding the runtime in a mobile app.
//!
//! The Android app (android/) calls the `Java_dev_pocbc_runtime_NativeBridge_*` functions. They
//! are thin wrappers over the `pocbc_*` C functions, which a Swift host can call as well.
//! Buffers cross the boundary as direct `ByteBuffer`s so no JNI array copies or extra crates are needed.
// The `*mut Handle` arguments are opaque handles owned by the host (created by pocbc_start, freed by
// pocbc_free); marking every accessor `unsafe` would only push the same contract onto each caller.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use crate::gfx::Framebuffer;
use crate::host::{Host, HostEvent, TouchKind};
use crate::interp::{Interp, Options};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

pub const STATUS_RUNNING: i32 = 0;
pub const STATUS_FINISHED: i32 = 1;
pub const STATUS_ERROR: i32 = 2;
/// ended because BACK was not consumed by the program
pub const STATUS_BACK_EXIT: i32 = 3;
pub const STATUS_STOPPED: i32 = 4;

#[derive(Default)]
struct FrameBuf {
    w: i64,
    h: i64,
    px: Vec<u32>,
    gen: u64,
}

struct Shared {
    frame: Mutex<FrameBuf>,
    ticks: Mutex<u64>,
    cv: Condvar,
    events: Mutex<VecDeque<HostEvent>>,
    stop: AtomicBool,
    status: AtomicI32,
    error: Mutex<String>,
    log: Mutex<Vec<u8>>,
    safe: Mutex<(i64, i64, i64, i64)>,
    commands: Mutex<VecDeque<String>>,
    back_exit: AtomicBool,
}

struct AppHost(Arc<Shared>);

impl Host for AppHost {
    fn present(&mut self, fb: &Framebuffer, frames: u64) -> Vec<HostEvent> {
        {
            let mut f = self.0.frame.lock().unwrap();
            f.w = fb.w;
            f.h = fb.h;
            f.px.clear();
            f.px.extend_from_slice(&fb.px);
            f.gen += 1;
        }
        // wait for `frames` display ticks (the app calls pocbc_tick once per screen refresh)
        let mut need = frames.max(1);
        let mut t = self.0.ticks.lock().unwrap();
        while need > 0 {
            if self.0.stop.load(Ordering::SeqCst) {
                break;
            }
            if *t > 0 {
                *t -= 1;
                need -= 1;
                continue;
            }
            let (g, _) = self.0.cv.wait_timeout(t, Duration::from_millis(50)).unwrap();
            t = g;
        }
        drop(t);
        let mut evs: Vec<HostEvent> = self.0.events.lock().unwrap().drain(..).collect();
        if self.0.stop.load(Ordering::SeqCst) {
            evs.push(HostEvent::Stop);
        }
        evs
    }
    fn safe_area(&self) -> (i64, i64, i64, i64) {
        *self.0.safe.lock().unwrap()
    }
    fn command(&mut self, name: &str, args: &[String]) {
        let mut q = self.0.commands.lock().unwrap();
        if q.len() < 256 {
            q.push_back(format!("{}\t{}", name, args.join("\t")));
        }
    }
    fn back_unconsumed(&mut self) {
        self.0.back_exit.store(true, Ordering::SeqCst);
    }
}

struct LogWriter(Arc<Shared>);

impl Write for LogWriter {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let mut l = self.0.log.lock().unwrap();
        if l.len() < 1 << 20 {
            l.extend_from_slice(b);
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub struct Handle {
    sh: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

fn worker(sh: Arc<Shared>, pbc: Vec<u8>, data_dir: String, w: i64, h: i64) {
    let result: Result<(), String> = (|| {
        let bundle = crate::project::decode_pbc(&pbc)?;
        let opts = Options { fast: true, data_dir: data_dir.into(), screen: (w, h), ..Options::default() };
        let mut it = Interp::new(bundle, opts, Box::new(LogWriter(sh.clone())))?;
        it.host = Some(Box::new(AppHost(sh.clone())));
        it.run()
    })();
    let status = match result {
        Ok(()) if sh.back_exit.load(Ordering::SeqCst) => STATUS_BACK_EXIT,
        Ok(()) if sh.stop.load(Ordering::SeqCst) => STATUS_STOPPED,
        Ok(()) => STATUS_FINISHED,
        Err(e) => {
            *sh.error.lock().unwrap() = e;
            STATUS_ERROR
        }
    };
    sh.status.store(status, Ordering::SeqCst);
}

// ---------- C ABI ----------

/// Start the program in a worker thread. `pbc` is a `.pbc` image; `dir` the writable app directory (UTF-8).
///
/// # Safety
/// `pbc` / `dir` must point to `pbc_len` / `dir_len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn pocbc_start(pbc: *const u8, pbc_len: usize, dir: *const u8, dir_len: usize, w: i32, h: i32) -> *mut Handle {
    let pbc = std::slice::from_raw_parts(pbc, pbc_len).to_vec();
    let dir = String::from_utf8_lossy(std::slice::from_raw_parts(dir, dir_len)).to_string();
    let (w, h) = (w.clamp(1, 4096) as i64, h.clamp(1, 4096) as i64);
    let fb = Framebuffer::new(w, h);
    let sh = Arc::new(Shared {
        frame: Mutex::new(FrameBuf { w, h, px: fb.px, gen: 0 }),
        ticks: Mutex::new(0),
        cv: Condvar::new(),
        events: Mutex::new(VecDeque::new()),
        stop: AtomicBool::new(false),
        status: AtomicI32::new(STATUS_RUNNING),
        error: Mutex::new(String::new()),
        log: Mutex::new(Vec::new()),
        safe: Mutex::new((0, 0, 0, 0)),
        commands: Mutex::new(VecDeque::new()),
        back_exit: AtomicBool::new(false),
    });
    let sh2 = sh.clone();
    // 64-bit devices get a deep stack for recursion up to the spec limit; 32-bit ones a smaller one
    let stack = if cfg!(target_pointer_width = "64") { 256 << 20 } else { 64 << 20 };
    let t = std::thread::Builder::new().stack_size(stack).spawn(move || worker(sh2, pbc, dir, w, h));
    match t {
        Ok(t) => Box::into_raw(Box::new(Handle { sh, thread: Some(t) })),
        Err(_) => std::ptr::null_mut(),
    }
}

fn hd<'a>(h: *mut Handle) -> Option<&'a Handle> {
    unsafe { h.as_ref() }
}

#[no_mangle]
pub extern "C" fn pocbc_tick(h: *mut Handle) {
    if let Some(h) = hd(h) {
        let mut t = h.sh.ticks.lock().unwrap();
        *t = (*t + 1).min(8);
        h.sh.cv.notify_all();
    }
}

#[no_mangle]
pub extern "C" fn pocbc_status(h: *mut Handle) -> i32 {
    hd(h).map(|h| h.sh.status.load(Ordering::SeqCst)).unwrap_or(STATUS_ERROR)
}

/// Frame generation counter (increments at every VSYNC).
#[no_mangle]
pub extern "C" fn pocbc_frame_gen(h: *mut Handle) -> u64 {
    hd(h).map(|h| h.sh.frame.lock().unwrap().gen).unwrap_or(0)
}

/// Current framebuffer size, packed as `(w << 32) | h`.
#[no_mangle]
pub extern "C" fn pocbc_frame_size(h: *mut Handle) -> u64 {
    hd(h).map(|h| {
        let f = h.sh.frame.lock().unwrap();
        ((f.w as u64) << 32) | f.h as u64
    }).unwrap_or(0)
}

/// Copy the framebuffer as RGBA bytes (Android `ARGB_8888` memory order). Returns the generation, or 0 if
/// `cap` bytes are not enough.
///
/// # Safety
/// `dst` must point to `cap` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn pocbc_frame_copy_rgba(h: *mut Handle, dst: *mut u8, cap: usize) -> u64 {
    let Some(h) = hd(h) else { return 0 };
    let f = h.sh.frame.lock().unwrap();
    if f.px.len() * 4 > cap {
        return 0;
    }
    let out = std::slice::from_raw_parts_mut(dst, f.px.len() * 4);
    for (i, p) in f.px.iter().enumerate() {
        out[i * 4] = (p >> 16) as u8;
        out[i * 4 + 1] = (p >> 8) as u8;
        out[i * 4 + 2] = *p as u8;
        out[i * 4 + 3] = 255;
    }
    f.gen
}

fn push(h: *mut Handle, ev: HostEvent) {
    if let Some(h) = hd(h) {
        let mut q = h.sh.events.lock().unwrap();
        if q.len() < 1024 {
            q.push_back(ev);
        }
    }
}

/// kind: 0 = down, 1 = move, 2 = up. Coordinates are logical (framebuffer) pixels.
#[no_mangle]
pub extern "C" fn pocbc_touch(h: *mut Handle, kind: i32, id: i32, x: f32, y: f32) {
    let kind = match kind {
        0 => TouchKind::Down,
        1 => TouchKind::Move,
        _ => TouchKind::Up,
    };
    if (0..10).contains(&id) {
        push(h, HostEvent::Touch { kind, id: id as usize, x: x as f64, y: y as f64 });
    }
}

/// code: 0 = pause, 1 = resume, 2 = back.
#[no_mangle]
pub extern "C" fn pocbc_event(h: *mut Handle, code: i32) {
    match code {
        0 => push(h, HostEvent::Pause),
        1 => push(h, HostEvent::Resume),
        2 => push(h, HostEvent::Back),
        _ => {}
    }
}

/// # Safety
/// `s` must point to `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn pocbc_key(h: *mut Handle, s: *const u8, len: usize) {
    push(h, HostEvent::Key(String::from_utf8_lossy(std::slice::from_raw_parts(s, len)).to_string()));
}

#[no_mangle]
pub extern "C" fn pocbc_accel(h: *mut Handle, x: f32, y: f32, z: f32) {
    push(h, HostEvent::Accel(x as f64, y as f64, z as f64));
}

#[no_mangle]
pub extern "C" fn pocbc_safe_area(h: *mut Handle, l: i32, t: i32, r: i32, b: i32) {
    if let Some(h) = hd(h) {
        *h.sh.safe.lock().unwrap() = (l as i64, t as i64, r as i64, b as i64);
    }
}

unsafe fn drain_into(src: &mut Vec<u8>, dst: *mut u8, cap: usize) -> usize {
    let n = src.len().min(cap);
    std::ptr::copy_nonoverlapping(src.as_ptr(), dst, n);
    src.drain(..n);
    n
}

/// Drain text printed by `PRINT`. Returns the number of bytes written.
///
/// # Safety
/// `dst` must point to `cap` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn pocbc_read_log(h: *mut Handle, dst: *mut u8, cap: usize) -> usize {
    match hd(h) {
        Some(h) => drain_into(&mut h.sh.log.lock().unwrap(), dst, cap),
        None => 0,
    }
}

/// Error message (`行番号: メッセージ`) of a failed run.
///
/// # Safety
/// `dst` must point to `cap` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn pocbc_read_error(h: *mut Handle, dst: *mut u8, cap: usize) -> usize {
    match hd(h) {
        Some(h) => {
            let e = h.sh.error.lock().unwrap();
            let n = e.len().min(cap);
            std::ptr::copy_nonoverlapping(e.as_ptr(), dst, n);
            n
        }
        None => 0,
    }
}

/// Pop one pending sound/UI command (`NAME\targ\targ...`). Returns 0 when none is queued.
///
/// # Safety
/// `dst` must point to `cap` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn pocbc_poll_command(h: *mut Handle, dst: *mut u8, cap: usize) -> usize {
    let Some(h) = hd(h) else { return 0 };
    let Some(c) = h.sh.commands.lock().unwrap().pop_front() else { return 0 };
    let n = c.len().min(cap);
    std::ptr::copy_nonoverlapping(c.as_ptr(), dst, n);
    n
}

/// Stop the program and wait for the worker thread.
#[no_mangle]
pub extern "C" fn pocbc_stop(h: *mut Handle) {
    if let Some(h) = unsafe { h.as_mut() } {
        h.sh.stop.store(true, Ordering::SeqCst);
        h.sh.cv.notify_all();
        if let Some(t) = h.thread.take() {
            let _ = t.join();
        }
    }
}

/// Stop (if needed) and free the handle.
///
/// # Safety
/// `h` must come from `pocbc_start` and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn pocbc_free(h: *mut Handle) {
    if h.is_null() {
        return;
    }
    pocbc_stop(h);
    drop(Box::from_raw(h));
}

// ---------- JNI ----------
// JNIEnv function table indices (JNI spec): GetDirectBufferAddress = 230, GetDirectBufferCapacity = 231.
type JEnv = *mut *const *const c_void;

unsafe fn direct(env: JEnv, buf: *mut c_void) -> (*mut u8, usize) {
    if buf.is_null() {
        return (std::ptr::null_mut(), 0);
    }
    let table = *env;
    let addr: extern "system" fn(JEnv, *mut c_void) -> *mut c_void = std::mem::transmute(*table.add(230));
    let cap: extern "system" fn(JEnv, *mut c_void) -> i64 = std::mem::transmute(*table.add(231));
    (addr(env, buf) as *mut u8, cap(env, buf).max(0) as usize)
}

macro_rules! jni {
    ($name:ident, ($env:ident, $cls:ident $(, $a:ident : $t:ty)*) -> $ret:ty $body:block) => {
        #[no_mangle]
        #[allow(non_snake_case, unused_variables, clippy::missing_safety_doc)]
        pub unsafe extern "system" fn $name($env: JEnv, $cls: *mut c_void $(, $a: $t)*) -> $ret $body
    };
}

jni!(Java_dev_pocbc_runtime_NativeBridge_start, (env, cls, pbc: *mut c_void, pbc_len: i32, dir: *mut c_void, dir_len: i32, w: i32, h: i32) -> i64 {
    let (p, pc) = direct(env, pbc);
    let (d, dc) = direct(env, dir);
    if p.is_null() || d.is_null() || pbc_len < 0 || dir_len < 0 || pbc_len as usize > pc || dir_len as usize > dc {
        return 0;
    }
    pocbc_start(p, pbc_len as usize, d, dir_len as usize, w, h) as i64
});
jni!(Java_dev_pocbc_runtime_NativeBridge_tick, (env, cls, h: i64) -> () { pocbc_tick(h as *mut Handle) });
jni!(Java_dev_pocbc_runtime_NativeBridge_status, (env, cls, h: i64) -> i32 { pocbc_status(h as *mut Handle) });
jni!(Java_dev_pocbc_runtime_NativeBridge_frameGen, (env, cls, h: i64) -> i64 { pocbc_frame_gen(h as *mut Handle) as i64 });
jni!(Java_dev_pocbc_runtime_NativeBridge_frameSize, (env, cls, h: i64) -> i64 { pocbc_frame_size(h as *mut Handle) as i64 });
jni!(Java_dev_pocbc_runtime_NativeBridge_copyFrame, (env, cls, h: i64, buf: *mut c_void) -> i64 {
    let (p, cap) = direct(env, buf);
    if p.is_null() { return 0; }
    pocbc_frame_copy_rgba(h as *mut Handle, p, cap) as i64
});
jni!(Java_dev_pocbc_runtime_NativeBridge_touch, (env, cls, h: i64, kind: i32, id: i32, x: f32, y: f32) -> () { pocbc_touch(h as *mut Handle, kind, id, x, y) });
jni!(Java_dev_pocbc_runtime_NativeBridge_event, (env, cls, h: i64, code: i32) -> () { pocbc_event(h as *mut Handle, code) });
jni!(Java_dev_pocbc_runtime_NativeBridge_key, (env, cls, h: i64, buf: *mut c_void, len: i32) -> () {
    let (p, cap) = direct(env, buf);
    if !p.is_null() && len >= 0 && len as usize <= cap { pocbc_key(h as *mut Handle, p, len as usize) }
});
jni!(Java_dev_pocbc_runtime_NativeBridge_accel, (env, cls, h: i64, x: f32, y: f32, z: f32) -> () { pocbc_accel(h as *mut Handle, x, y, z) });
jni!(Java_dev_pocbc_runtime_NativeBridge_safeArea, (env, cls, h: i64, l: i32, t: i32, r: i32, b: i32) -> () { pocbc_safe_area(h as *mut Handle, l, t, r, b) });
jni!(Java_dev_pocbc_runtime_NativeBridge_readLog, (env, cls, h: i64, buf: *mut c_void) -> i32 {
    let (p, cap) = direct(env, buf);
    if p.is_null() { return 0; }
    pocbc_read_log(h as *mut Handle, p, cap) as i32
});
jni!(Java_dev_pocbc_runtime_NativeBridge_readError, (env, cls, h: i64, buf: *mut c_void) -> i32 {
    let (p, cap) = direct(env, buf);
    if p.is_null() { return 0; }
    pocbc_read_error(h as *mut Handle, p, cap) as i32
});
jni!(Java_dev_pocbc_runtime_NativeBridge_pollCommand, (env, cls, h: i64, buf: *mut c_void) -> i32 {
    let (p, cap) = direct(env, buf);
    if p.is_null() { return 0; }
    pocbc_poll_command(h as *mut Handle, p, cap) as i32
});
jni!(Java_dev_pocbc_runtime_NativeBridge_stop, (env, cls, h: i64) -> () { pocbc_stop(h as *mut Handle) });
jni!(Java_dev_pocbc_runtime_NativeBridge_free, (env, cls, h: i64) -> () { pocbc_free(h as *mut Handle) });

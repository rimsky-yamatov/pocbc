//! Host abstraction: lets an embedder (Android / iOS) drive the interpreter frame by frame.
//!
//! The interpreter runs on its own thread. At every `VSYNC` it hands the current framebuffer to
//! the host, which blocks until the display has advanced and returns the input events that
//! arrived in the meantime.
use crate::gfx::Framebuffer;

#[derive(Debug, Clone, PartialEq)]
pub enum TouchKind {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostEvent {
    Touch { kind: TouchKind, id: usize, x: f64, y: f64 },
    Pause,
    Resume,
    Back,
    Key(String),
    Accel(f64, f64, f64),
    /// The app is being torn down: the interpreter stops cleanly.
    Stop,
}

pub trait Host {
    /// Called by `VSYNC n`. Publish `fb`, block for `frames` display frames, return pending input.
    fn present(&mut self, fb: &Framebuffer, frames: u64) -> Vec<HostEvent>;
    /// Notch / system bar insets (left, top, right, bottom) in logical pixels.
    fn safe_area(&self) -> (i64, i64, i64, i64) {
        (0, 0, 0, 0)
    }
    /// Sound / UI commands (BEEP, SEPLAY, BGMPLAY, BGMSTOP, VOLUME, DIALOG, UIBUTTON, UITEXT, UIINPUT).
    fn command(&mut self, _name: &str, _args: &[String]) {}
    /// BACK was not consumed by the program's `ON BACK` handler (Android: the app should close).
    fn back_unconsumed(&mut self) {}
}

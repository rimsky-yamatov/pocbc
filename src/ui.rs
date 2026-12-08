//! UI widgets drawn by the runtime on top of the program's frame: buttons, labels, text input boxes
//! and a message dialog. They behave the same on every host (CLI screenshots, browser, Android).
//!
//! Touches that start on a widget belong to the UI and are not delivered to the program's `TOUCH`;
//! keyboard text goes to the focused input box instead of `KEYBOARD()`.
use crate::gfx::Framebuffer;
use crate::host::TouchKind;

pub const MAX_WIDGETS: usize = 256;
pub const MAX_INPUT_LEN: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Button,
    Text { color: u32, scale: i64 },
    Input,
}

#[derive(Debug, Clone)]
pub struct Widget {
    pub id: i64,
    pub kind: Kind,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub text: String,
    pub enabled: bool,
    pub down: bool,
    pub clicked: bool,
    pub submitted: bool,
}

#[derive(Debug, Clone)]
struct Dialog {
    lines: Vec<String>,
    ok_down: bool,
}

#[derive(Default)]
pub struct Ui {
    pub widgets: Vec<Widget>,
    dialog: Option<Dialog>,
    /// touch slot -> widget id that owns the touch (-1 = the dialog)
    owned: [Option<i64>; 10],
    pub focus: Option<i64>,
    /// set when the focus changed: Some(true) = show the on-screen keyboard, Some(false) = hide it
    pub keyboard_request: Option<bool>,
    /// events for `ON CLICK / CHANGE / SUBMIT` handlers, delivered at the next VSYNC
    pub events: Vec<(&'static str, i64)>,
    pub blink: u64,
}

fn inside(w: &Widget, x: f64, y: f64) -> bool {
    x >= w.x as f64 && x < (w.x + w.w) as f64 && y >= w.y as f64 && y < (w.y + w.h) as f64
}

impl Ui {
    pub fn is_empty(&self) -> bool {
        self.widgets.is_empty() && self.dialog.is_none()
    }

    fn find(&mut self, id: i64) -> Option<&mut Widget> {
        self.widgets.iter_mut().find(|w| w.id == id)
    }

    fn upsert(&mut self, id: i64, kind: Kind, x: i64, y: i64, w: i64, h: i64, text: &str) -> Result<(), String> {
        if let Some(wd) = self.find(id) {
            let (was_input, same) = (wd.kind == Kind::Input, std::mem::discriminant(&wd.kind) == std::mem::discriminant(&kind));
            wd.x = x;
            wd.y = y;
            wd.w = w;
            wd.h = h;
            if !same {
                wd.kind = kind;
                wd.text = text.to_string();
            } else if let Kind::Text { .. } = kind {
                wd.kind = kind;
                wd.text = text.to_string();
            } else if !was_input {
                wd.text = text.to_string(); // buttons take their label; inputs keep what the user typed
            }
            return Ok(());
        }
        if self.widgets.len() >= MAX_WIDGETS {
            return Err("UI 部品が多すぎます(最大 256)".into());
        }
        self.widgets.push(Widget { id, kind, x, y, w, h, text: text.to_string(), enabled: true, down: false, clicked: false, submitted: false });
        Ok(())
    }

    pub fn button(&mut self, id: i64, x: i64, y: i64, w: i64, h: i64, label: &str) -> Result<(), String> {
        self.upsert(id, Kind::Button, x, y, w.max(1), h.max(1), label)
    }
    pub fn label(&mut self, id: i64, x: i64, y: i64, text: &str, color: u32, scale: i64) -> Result<(), String> {
        let scale = scale.clamp(1, 16);
        let w = text.chars().count() as i64 * 6 * scale;
        self.upsert(id, Kind::Text { color, scale }, x, y, w.max(1), 7 * scale, text)
    }
    pub fn input(&mut self, id: i64, x: i64, y: i64, w: i64, h: i64, initial: &str) -> Result<(), String> {
        self.upsert(id, Kind::Input, x, y, w.max(1), h.max(1), initial)
    }

    pub fn text_of(&self, id: i64) -> Option<String> {
        self.widgets.iter().find(|w| w.id == id).map(|w| w.text.clone())
    }
    pub fn set_text(&mut self, id: i64, text: &str) -> bool {
        let t: String = text.chars().take(MAX_INPUT_LEN).collect();
        match self.find(id) {
            Some(w) => {
                if let Kind::Text { scale, .. } = w.kind {
                    w.w = (t.chars().count() as i64 * 6 * scale).max(1);
                }
                w.text = t;
                true
            }
            None => false,
        }
    }
    pub fn pressed(&self, id: i64) -> bool {
        self.widgets.iter().any(|w| w.id == id && w.clicked)
    }
    pub fn submitted(&self, id: i64) -> bool {
        self.widgets.iter().any(|w| w.id == id && w.submitted)
    }
    pub fn set_enabled(&mut self, id: i64, on: bool) -> bool {
        match self.find(id) {
            Some(w) => {
                w.enabled = on;
                if !on {
                    w.down = false;
                }
                true
            }
            None => false,
        }
    }
    pub fn clear(&mut self, id: Option<i64>) {
        match id {
            Some(i) => self.widgets.retain(|w| w.id != i),
            None => {
                self.widgets.clear();
                self.dialog = None;
            }
        }
        if let Some(f) = self.focus {
            if !self.widgets.iter().any(|w| w.id == f) {
                self.set_focus(None);
            }
        }
        for o in self.owned.iter_mut() {
            if let Some(i) = *o {
                if i >= 0 && !self.widgets.iter().any(|w| w.id == i) {
                    *o = None;
                }
            }
        }
    }
    pub fn set_focus(&mut self, id: Option<i64>) {
        if self.focus == id {
            return;
        }
        self.focus = id;
        self.keyboard_request = Some(id.is_some());
    }

    pub fn show_dialog(&mut self, message: &str) {
        // word-wrap at 22 characters (the dialog text is drawn 2x); over-long words are split
        let mut lines: Vec<String> = Vec::new();
        for para in message.split('\n') {
            let mut cur = String::new();
            let mut empty = true;
            for word in para.split(' ') {
                let mut word: Vec<char> = word.chars().collect();
                while word.len() > 22 {
                    if !cur.is_empty() {
                        lines.push(std::mem::take(&mut cur));
                    }
                    lines.push(word.drain(..22).collect());
                }
                let w: String = word.into_iter().collect();
                let sep = if cur.is_empty() { 0 } else { 1 };
                if cur.chars().count() + sep + w.chars().count() > 22 {
                    lines.push(std::mem::take(&mut cur));
                }
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(&w);
                empty = false;
            }
            if !cur.is_empty() || empty {
                lines.push(cur);
            }
        }
        lines.truncate(12);
        self.dialog = Some(Dialog { lines, ok_down: false });
        self.set_focus(None);
    }
    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }

    /// Called once per frame before the new frame's input is applied.
    pub fn new_frame(&mut self) {
        for w in self.widgets.iter_mut() {
            w.clicked = false;
            w.submitted = false;
        }
    }

    fn dialog_rect(&self, fb_w: i64, fb_h: i64) -> (i64, i64, i64, i64, (i64, i64, i64, i64)) {
        let lines = self.dialog.as_ref().map(|d| d.lines.len()).unwrap_or(1) as i64;
        let w = (fb_w - 20).min(300).max(120);
        let h = 30 + lines * 18 + 56;
        let (x, y) = ((fb_w - w) / 2, ((fb_h - h) / 2).max(0));
        let ok = (x + (w - 110) / 2, y + h - 46, 110, 34);
        (x, y, w, h, ok)
    }

    /// Returns true when the UI took the touch (the program must not see it).
    pub fn touch(&mut self, kind: &TouchKind, id: usize, x: f64, y: f64, fb_w: i64, fb_h: i64) -> bool {
        if id >= 10 {
            return false;
        }
        if self.dialog.is_some() {
            let (_, _, _, _, ok) = self.dialog_rect(fb_w, fb_h);
            let hit = x >= ok.0 as f64 && x < (ok.0 + ok.2) as f64 && y >= ok.1 as f64 && y < (ok.1 + ok.3) as f64;
            match kind {
                TouchKind::Down => {
                    self.owned[id] = Some(-1);
                    if let Some(d) = self.dialog.as_mut() {
                        d.ok_down = hit;
                    }
                }
                TouchKind::Move => {
                    if let Some(d) = self.dialog.as_mut() {
                        d.ok_down = hit && self.owned[id] == Some(-1);
                    }
                }
                TouchKind::Up => {
                    if self.owned[id] == Some(-1) && hit {
                        self.dialog = None;
                    } else if let Some(d) = self.dialog.as_mut() {
                        d.ok_down = false;
                    }
                    self.owned[id] = None;
                }
            }
            return true;
        }
        match kind {
            TouchKind::Down => {
                let hit = self.widgets.iter().rev().find(|w| w.enabled && !matches!(w.kind, Kind::Text { .. }) && inside(w, x, y)).map(|w| (w.id, w.kind.clone()));
                match hit {
                    Some((wid, Kind::Input)) => {
                        self.owned[id] = Some(wid);
                        self.set_focus(Some(wid));
                        true
                    }
                    Some((wid, _)) => {
                        self.owned[id] = Some(wid);
                        if let Some(w) = self.find(wid) {
                            w.down = true;
                        }
                        self.set_focus(None);
                        true
                    }
                    None => {
                        self.set_focus(None); // tapping elsewhere closes the keyboard
                        false
                    }
                }
            }
            TouchKind::Move => match self.owned[id] {
                Some(wid) => {
                    if let Some(w) = self.widgets.iter_mut().find(|w| w.id == wid) {
                        if w.kind == Kind::Button {
                            w.down = inside(w, x, y);
                        }
                    }
                    true
                }
                None => false,
            },
            TouchKind::Up => match self.owned[id].take() {
                Some(wid) => {
                    if let Some(w) = self.widgets.iter_mut().find(|w| w.id == wid) {
                        if w.kind == Kind::Button && w.down && inside(w, x, y) {
                            w.clicked = true;
                            self.events.push(("CLICK", wid));
                        }
                        w.down = false;
                    }
                    true
                }
                None => false,
            },
        }
    }

    /// Keyboard text from the host. Returns true when the UI consumed it.
    /// Names: BACKSPACE, ENTER, SPACE; any other text is inserted as typed.
    pub fn key(&mut self, k: &str) -> bool {
        if let Some(d) = self.dialog.as_mut() {
            let _ = d;
            if k == "ENTER" || k == "SPACE" || k == "ESC" {
                self.dialog = None;
            }
            return true;
        }
        let Some(fid) = self.focus else { return false };
        let Some(w) = self.widgets.iter_mut().find(|w| w.id == fid) else { return false };
        match k {
            "BACKSPACE" | "DELETE" => {
                if w.text.pop().is_some() {
                    self.events.push(("CHANGE", fid));
                }
            }
            "ENTER" => {
                w.submitted = true;
                self.events.push(("SUBMIT", fid));
                self.set_focus(None);
            }
            "SPACE" => {
                if w.text.chars().count() < MAX_INPUT_LEN {
                    w.text.push(' ');
                    self.events.push(("CHANGE", fid));
                }
            }
            "LEFT" | "RIGHT" | "UP" | "DOWN" | "ESC" | "TAB" => return false,
            t => {
                let mut changed = false;
                for c in t.chars().filter(|c| !c.is_control()) {
                    if w.text.chars().count() < MAX_INPUT_LEN {
                        w.text.push(c);
                        changed = true;
                    }
                }
                if changed {
                    self.events.push(("CHANGE", fid));
                }
            }
        }
        true
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        for w in &self.widgets {
            match &w.kind {
                Kind::Text { color, scale } => fb.text_scaled(w.x, w.y, &w.text, *scale, *color),
                Kind::Button => {
                    let bg = if !w.enabled {
                        0xFF50_5058
                    } else if w.down {
                        0xFF8C_B4F0
                    } else {
                        0xFF3C_5AA0
                    };
                    fb.fill(w.x, w.y, w.x + w.w - 1, w.y + w.h - 1, bg);
                    fb.rect(w.x, w.y, w.x + w.w - 1, w.y + w.h - 1, 0xFFC8_D2F0);
                    let scale = if w.w >= w.text.chars().count() as i64 * 12 + 8 && w.h >= 22 { 2 } else { 1 };
                    let tw = w.text.chars().count() as i64 * 6 * scale - scale;
                    let (tx, ty) = (w.x + (w.w - tw) / 2, w.y + (w.h - 7 * scale) / 2);
                    let fg = if w.down { 0xFF10_1828 } else if w.enabled { 0xFFFF_FFFF } else { 0xFFA0_A0A8 };
                    fb.text_scaled(tx, ty, &w.text, scale, fg);
                }
                Kind::Input => {
                    let focused = self.focus == Some(w.id);
                    fb.fill(w.x, w.y, w.x + w.w - 1, w.y + w.h - 1, 0xFF1E_1E28);
                    fb.rect(w.x, w.y, w.x + w.w - 1, w.y + w.h - 1, if focused { 0xFF40_E0FF } else { 0xFF80_8090 });
                    let scale = if w.h >= 26 { 2 } else { 1 };
                    let adv = 6 * scale;
                    let fit = ((w.w - 8) / adv - 1).max(1) as usize; // leave room for the caret
                    let chars: Vec<char> = w.text.chars().collect();
                    let shown: String = if chars.len() > fit { chars[chars.len() - fit..].iter().collect() } else { w.text.clone() };
                    let ty = w.y + (w.h - 7 * scale) / 2;
                    fb.text_scaled(w.x + 4, ty, &shown, scale, 0xFFFF_FFFF);
                    if focused && (self.blink / 30) % 2 == 0 {
                        let cx = w.x + 4 + shown.chars().count() as i64 * adv;
                        fb.fill(cx, ty, cx + scale, ty + 7 * scale - 1, 0xFF40_E0FF);
                    }
                }
            }
        }
        if let Some(d) = &self.dialog {
            // dim everything behind the dialog
            for p in fb.px.iter_mut() {
                let (r, g, b) = ((*p >> 16) & 0xFF, (*p >> 8) & 0xFF, *p & 0xFF);
                *p = 0xFF00_0000 | ((r / 3) << 16) | ((g / 3) << 8) | (b / 3);
            }
            let (x, y, w, h, ok) = self.dialog_rect(fb.w, fb.h);
            fb.fill(x, y, x + w - 1, y + h - 1, 0xFF28_2C3C);
            fb.rect(x, y, x + w - 1, y + h - 1, 0xFFC8_D2F0);
            for (i, l) in d.lines.iter().enumerate() {
                fb.text_scaled(x + 12, y + 18 + i as i64 * 18, l, 2, 0xFFFF_FFFF);
            }
            let bg = if d.ok_down { 0xFF8C_B4F0 } else { 0xFF3C_5AA0 };
            fb.fill(ok.0, ok.1, ok.0 + ok.2 - 1, ok.1 + ok.3 - 1, bg);
            fb.rect(ok.0, ok.1, ok.0 + ok.2 - 1, ok.1 + ok.3 - 1, 0xFFC8_D2F0);
            fb.text_scaled(ok.0 + (ok.2 - 22) / 2, ok.1 + (ok.3 - 14) / 2, "OK", 2, if d.ok_down { 0xFF10_1828 } else { 0xFFFF_FFFF });
        }
    }
}

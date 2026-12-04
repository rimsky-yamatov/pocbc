//! Input script for the headless host. One event per line:
//!   <frame> down <id> <x> <y>   finger placed
//!   <frame> move <id> <x> <y>   finger moved
//!   <frame> up <id>             finger released
//!   <frame> pause | resume | back
//!   <frame> key <text>          KEYBOARD$ input
//!   <frame> accel <x> <y> <z>
//! `frame` is the number of VSYNC frames already completed (0 = before the first frame).
//! Lines starting with ' or # are comments.

#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    Down(usize, f64, f64),
    Move(usize, f64, f64),
    Up(usize),
    Pause,
    Resume,
    Back,
    Key(String),
    Accel(f64, f64, f64),
}

pub fn parse(text: &str) -> Result<Vec<(u64, Cmd)>, String> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('\'') || line.starts_with('#') {
            continue;
        }
        let err = |m: &str| format!("スクリプト {} 行目: {}", i + 1, m);
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            return Err(err("フレーム番号とコマンドが必要です"));
        }
        let frame: u64 = parts[0].parse().map_err(|_| err("フレーム番号が数値ではありません"))?;
        let num = |k: usize| -> Result<f64, String> { parts.get(k).ok_or_else(|| err("引数が足りません"))?.parse::<f64>().map_err(|_| err("数値が不正です")) };
        let id = |k: usize| -> Result<usize, String> {
            let v = num(k)? as i64;
            if (0..10).contains(&v) {
                Ok(v as usize)
            } else {
                Err(err("タッチIDは 0〜9 です"))
            }
        };
        let cmd = match parts[1].to_lowercase().as_str() {
            "down" => Cmd::Down(id(2)?, num(3)?, num(4)?),
            "move" => Cmd::Move(id(2)?, num(3)?, num(4)?),
            "up" => Cmd::Up(id(2)?),
            "pause" => Cmd::Pause,
            "resume" => Cmd::Resume,
            "back" => Cmd::Back,
            "key" => Cmd::Key(parts[2..].join(" ")),
            "accel" => Cmd::Accel(num(2)?, num(3)?, num(4)?),
            other => return Err(err(&format!("不明なコマンド {}", other))),
        };
        out.push((frame, cmd));
    }
    out.sort_by_key(|(f, _)| *f);
    Ok(out)
}

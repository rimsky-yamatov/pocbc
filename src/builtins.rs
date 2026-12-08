//! Standard library (headless host: drawing / sound / UI are no-ops, input is idle).
use crate::interp::*;
use crate::value::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

fn num(a: &[Value], i: usize, f: &str) -> R<f64> {
    match a.get(i) {
        Some(Value::Int(x)) => Ok(*x as f64),
        Some(Value::Real(x)) => Ok(*x),
        Some(v) => rt(E_TYPE, format!("{} の引数{}には数値が必要です({})", f, i + 1, v.type_name())),
        None => rt(E_ARG, format!("{} の引数が足りません", f)),
    }
}
fn int(a: &[Value], i: usize, f: &str) -> R<i64> {
    match a.get(i) {
        Some(Value::Int(x)) => Ok(*x),
        Some(Value::Real(x)) => real_to_int(*x),
        Some(v) => rt(E_TYPE, format!("{} の引数{}には数値が必要です({})", f, i + 1, v.type_name())),
        None => rt(E_ARG, format!("{} の引数が足りません", f)),
    }
}
fn string(a: &[Value], i: usize, f: &str) -> R<Rc<str>> {
    match a.get(i) {
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(v) => rt(E_TYPE, format!("{} の引数{}には文字列が必要です({})", f, i + 1, v.type_name())),
        None => rt(E_ARG, format!("{} の引数が足りません", f)),
    }
}
fn arr(a: &[Value], i: usize, f: &str) -> R<Rc<RefCell<Vec<Value>>>> {
    match a.get(i) {
        Some(Value::Array(x)) => Ok(x.clone()),
        Some(v) => rt(E_TYPE, format!("{} の引数{}には配列が必要です({})", f, i + 1, v.type_name())),
        None => rt(E_ARG, format!("{} の引数が足りません", f)),
    }
}
fn dict(a: &[Value], i: usize, f: &str) -> R<Rc<RefCell<OMap>>> {
    match a.get(i) {
        Some(Value::Dict(x)) => Ok(x.clone()),
        Some(v) => rt(E_TYPE, format!("{} の引数{}には辞書が必要です({})", f, i + 1, v.type_name())),
        None => rt(E_ARG, format!("{} の引数が足りません", f)),
    }
}
fn argc(a: &[Value], min: usize, max: usize, f: &str) -> R<()> {
    if a.len() < min || a.len() > max {
        return rt(E_ARG, format!("{} の引数の数が正しくありません", f));
    }
    Ok(())
}

fn cmp_values(a: &Value, b: &Value) -> R<std::cmp::Ordering> {
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => Ok(x.cmp(y)),
        (Value::Int(x), Value::Int(y)) => Ok(x.cmp(y)),
        (Value::Int(_) | Value::Real(_), Value::Int(_) | Value::Real(_)) => {
            let (x, y) = (num(&[a.clone()], 0, "SORT")?, num(&[b.clone()], 0, "SORT")?);
            Ok(x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal))
        }
        _ => rt(E_TYPE, "SORT できない値が混ざっています"),
    }
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn format_one(spec: &str, conv: char, v: &Value) -> R<String> {
    // spec: flags/width/precision text between % and conv
    let mut left = false;
    let mut zero = false;
    let mut plus = false;
    let mut chars = spec.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            '-' => left = true,
            '0' => zero = true,
            '+' => plus = true,
            ' ' => {}
            _ => break,
        }
        chars.next();
    }
    let rest: String = chars.collect();
    let (w, p) = match rest.split_once('.') {
        Some((w, p)) => (w.parse::<usize>().unwrap_or(0), p.parse::<usize>().ok()),
        None => (rest.parse::<usize>().unwrap_or(0), None),
    };
    let mut body = match conv {
        'd' | 'i' => {
            let n = int(&[v.clone()], 0, "FORMAT$")?;
            if plus && n >= 0 { format!("+{}", n) } else { n.to_string() }
        }
        'f' => {
            let x = num(&[v.clone()], 0, "FORMAT$")?;
            let s = format!("{:.*}", p.unwrap_or(6), x);
            if plus && x >= 0.0 { format!("+{}", s) } else { s }
        }
        'x' => format!("{:x}", int(&[v.clone()], 0, "FORMAT$")?),
        'X' => format!("{:X}", int(&[v.clone()], 0, "FORMAT$")?),
        'b' => format!("{:b}", int(&[v.clone()], 0, "FORMAT$")?),
        's' => {
            let s = v.to_display();
            match p {
                Some(p) => s.chars().take(p).collect(),
                None => s,
            }
        }
        _ => return rt(E_ARG, format!("FORMAT$ の書式 %{} は未対応です", conv)),
    };
    let len = body.chars().count();
    if len < w {
        let pad = w - len;
        if left {
            body.push_str(&" ".repeat(pad));
        } else if zero && conv != 's' {
            let (sign, digits) = if body.starts_with('-') || body.starts_with('+') { body.split_at(1) } else { ("", body.as_str()) };
            body = format!("{}{}{}", sign, "0".repeat(pad), digits);
        } else {
            body = format!("{}{}", " ".repeat(pad), body);
        }
    }
    Ok(body)
}

fn safe_path(base: &PathBuf, name: &str) -> R<PathBuf> {
    if name.is_empty() || name.starts_with('/') || name.starts_with('\\') || name.contains(':') || name.contains('\\') || name.split('/').any(|c| c == ".." || c == ".") {
        return rt(E_ARG, "ファイル名が不正です(アプリ専用領域の外には触れません)");
    }
    Ok(base.join("save").join(name))
}

impl Interp {
    fn pref_path(&self) -> PathBuf {
        self.opts.data_dir.join("pref.txt")
    }

    fn prefs_load(&mut self) {
        if self.prefs.is_some() {
            return;
        }
        let mut v: Vec<(String, Value)> = Vec::new();
        if let Ok(text) = std::fs::read_to_string(self.pref_path()) {
            for line in text.lines() {
                let parts: Vec<&str> = line.splitn(3, '\t').collect();
                if parts.len() == 3 {
                    let key = unescape(parts[0]);
                    let val = match parts[1] {
                        "I" => parts[2].parse::<i64>().map(Value::Int).ok(),
                        "R" => parts[2].parse::<f64>().map(Value::Real).ok(),
                        "S" => Some(Value::str(&unescape(parts[2]))),
                        _ => None,
                    };
                    if let Some(val) = val {
                        v.push((key, val));
                    }
                }
            }
        }
        self.prefs = Some(v);
    }

    fn prefs_save(&mut self) -> R<()> {
        let mut text = String::new();
        for (k, v) in self.prefs.as_ref().unwrap() {
            let (t, s) = match v {
                Value::Int(i) => ("I", i.to_string()),
                Value::Real(r) => ("R", format!("{:?}", r)),
                Value::Str(s) => ("S", escape(s)),
                _ => continue,
            };
            text.push_str(&format!("{}\t{}\t{}\n", escape(k), t, s));
        }
        std::fs::create_dir_all(&self.opts.data_dir).and_then(|_| std::fs::write(self.pref_path(), text)).or_else(|e| rt(E_IO, format!("PREF を保存できません: {}", e)))
    }

    pub fn pref_set(&mut self, a: &[Value]) -> R<()> {
        let key = string(a, 0, "PREF")?.to_string();
        if !matches!(a[1], Value::Int(_) | Value::Real(_) | Value::Str(_)) {
            return rt(E_TYPE, "PREF の値は数値か文字列だけです");
        }
        self.prefs_load();
        let p = self.prefs.as_mut().unwrap();
        match p.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e.1 = a[1].clone(),
            None => p.push((key, a[1].clone())),
        }
        self.prefs_save()
    }

    fn gfx(&mut self, name: &str, a: &[Value]) {
        if self.opts.gfx_log {
            let args: Vec<String> = a.iter().map(|v| v.to_display()).collect();
            eprintln!("[gfx] {} {}", name, args.join(", "));
        }
    }

    pub fn builtin(&mut self, name: &str, a: Vec<Value>, is_stmt: bool) -> R<Option<Value>> {
        let ok = |v: Value| Ok(Some(v));
        match name {
            // ---- strings ----
            "LEN" => {
                argc(&a, 1, 1, name)?;
                match &a[0] {
                    Value::Str(s) => ok(Value::Int(s.chars().count() as i64)),
                    Value::Array(x) => ok(Value::Int(x.borrow().len() as i64)),
                    Value::Dict(x) => ok(Value::Int(x.borrow().len() as i64)),
                    v => rt(E_TYPE, format!("LEN に{}は使えません", v.type_name())),
                }
            }
            "LEFT$" | "RIGHT$" => {
                argc(&a, 2, 2, name)?;
                let s: Vec<char> = string(&a, 0, name)?.chars().collect();
                let n = int(&a, 1, name)?;
                if n < 0 {
                    return rt(E_ARG, "長さに負の値は使えません");
                }
                let n = (n as usize).min(s.len());
                let r: String = if name == "LEFT$" { s[..n].iter().collect() } else { s[s.len() - n..].iter().collect() };
                ok(Value::str(&r))
            }
            "MID$" => {
                argc(&a, 2, 3, name)?;
                let s: Vec<char> = string(&a, 0, name)?.chars().collect();
                let p = int(&a, 1, name)?;
                if p < 0 {
                    return rt(E_ARG, "位置に負の値は使えません");
                }
                let p = (p as usize).min(s.len());
                let n = if a.len() == 3 { int(&a, 2, name)? } else { (s.len() - p) as i64 };
                if n < 0 {
                    return rt(E_ARG, "長さに負の値は使えません");
                }
                let e = (p + n as usize).min(s.len());
                ok(Value::str(&s[p..e].iter().collect::<String>()))
            }
            "INSTR" => {
                argc(&a, 2, 3, name)?;
                let s: Vec<char> = string(&a, 0, name)?.chars().collect();
                let t: Vec<char> = string(&a, 1, name)?.chars().collect();
                let st = if a.len() == 3 { int(&a, 2, name)?.max(0) as usize } else { 0 };
                let mut r = -1i64;
                if t.len() <= s.len() {
                    for i in st..=(s.len() - t.len()) {
                        if s[i..i + t.len()] == t[..] {
                            r = i as i64;
                            break;
                        }
                    }
                }
                ok(Value::Int(r))
            }
            "UPPER$" => { argc(&a, 1, 1, name)?; ok(Value::str(&string(&a, 0, name)?.to_uppercase())) }
            "LOWER$" => { argc(&a, 1, 1, name)?; ok(Value::str(&string(&a, 0, name)?.to_lowercase())) }
            "CHR$" => {
                argc(&a, 1, 1, name)?;
                match char::from_u32(int(&a, 0, name)? as u32) {
                    Some(c) => ok(Value::str(&c.to_string())),
                    None => rt(E_ARG, "CHR$ のコードが不正です"),
                }
            }
            "ASC" => {
                argc(&a, 1, 1, name)?;
                match string(&a, 0, name)?.chars().next() {
                    Some(c) => ok(Value::Int(c as i64)),
                    None => rt(E_ARG, "ASC に空文字列は使えません"),
                }
            }
            "STR$" => {
                argc(&a, 1, 1, name)?;
                ok(Value::str(&a[0].to_display()))
            }
            "VAL" => {
                argc(&a, 1, 1, name)?;
                let s = string(&a, 0, name)?;
                let t = s.trim();
                let up = t.to_uppercase();
                let v = if let Some(h) = up.strip_prefix("&H") {
                    i64::from_str_radix(h, 16).map(Value::Int).unwrap_or(Value::Int(0))
                } else if let Some(b) = up.strip_prefix("&B") {
                    i64::from_str_radix(b, 2).map(Value::Int).unwrap_or(Value::Int(0))
                } else if let Ok(i) = t.parse::<i64>() {
                    Value::Int(i)
                } else if let Ok(r) = t.parse::<f64>() {
                    Value::Real(r)
                } else {
                    Value::Int(0)
                };
                ok(v)
            }
            "SPLIT" => {
                argc(&a, 2, 2, name)?;
                let s = string(&a, 0, name)?;
                let sep = string(&a, 1, name)?;
                let parts: Vec<Value> = if sep.is_empty() {
                    s.chars().map(|c| Value::str(&c.to_string())).collect()
                } else {
                    s.split(&*sep).map(Value::str).collect()
                };
                ok(Value::array(parts))
            }
            "JOIN$" => {
                argc(&a, 2, 2, name)?;
                let x = arr(&a, 0, name)?;
                let sep = string(&a, 1, name)?;
                let parts: Vec<String> = x.borrow().iter().map(|v| v.to_display()).collect();
                ok(Value::str(&parts.join(&sep)))
            }
            "FORMAT$" => {
                if a.is_empty() {
                    return rt(E_ARG, "FORMAT$ に書式が必要です");
                }
                let f: Vec<char> = string(&a, 0, name)?.chars().collect();
                let mut out = String::new();
                let mut ai = 1;
                let mut i = 0;
                while i < f.len() {
                    if f[i] != '%' {
                        out.push(f[i]);
                        i += 1;
                        continue;
                    }
                    i += 1;
                    if i < f.len() && f[i] == '%' {
                        out.push('%');
                        i += 1;
                        continue;
                    }
                    let st = i;
                    while i < f.len() && !f[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    if i >= f.len() {
                        return rt(E_ARG, "FORMAT$ の書式が不完全です");
                    }
                    let spec: String = f[st..i].iter().collect();
                    let conv = f[i];
                    i += 1;
                    let v = match a.get(ai) {
                        Some(v) => v.clone(),
                        None => return rt(E_ARG, "FORMAT$ の引数が足りません"),
                    };
                    ai += 1;
                    out.push_str(&format_one(&spec, conv, &v)?);
                }
                ok(Value::str(&out))
            }
            // ---- math ----
            "SIN" => { argc(&a, 1, 1, name)?; ok(Value::Real(num(&a, 0, name)?.sin())) }
            "COS" => { argc(&a, 1, 1, name)?; ok(Value::Real(num(&a, 0, name)?.cos())) }
            "TAN" => { argc(&a, 1, 1, name)?; ok(Value::Real(num(&a, 0, name)?.tan())) }
            "ATAN" => {
                argc(&a, 1, 2, name)?;
                if a.len() == 2 { ok(Value::Real(num(&a, 0, name)?.atan2(num(&a, 1, name)?))) } else { ok(Value::Real(num(&a, 0, name)?.atan())) }
            }
            "SQR" => {
                argc(&a, 1, 1, name)?;
                let x = num(&a, 0, name)?;
                if x < 0.0 {
                    return rt(E_ARG, "SQR に負の数は使えません");
                }
                ok(Value::Real(x.sqrt()))
            }
            "ABS" => {
                argc(&a, 1, 1, name)?;
                match &a[0] {
                    Value::Int(i) => ok(Value::Int(i.wrapping_abs())),
                    _ => ok(Value::Real(num(&a, 0, name)?.abs())),
                }
            }
            "FLOOR" | "ROUND" => {
                argc(&a, 1, 1, name)?;
                if let Value::Int(i) = a[0] {
                    return ok(Value::Int(i));
                }
                let x = num(&a, 0, name)?;
                ok(Value::Int(real_to_int(if name == "FLOOR" { x.floor() } else { x.round() })?))
            }
            "MIN" | "MAX" => {
                let items: Vec<Value> = if a.len() == 1 {
                    match &a[0] {
                        Value::Array(x) => x.borrow().clone(),
                        _ => return rt(E_ARG, format!("{} には2つ以上の数か配列が必要です", name)),
                    }
                } else {
                    a.clone()
                };
                if items.is_empty() {
                    return rt(E_ARG, format!("{} の対象がありません", name));
                }
                let mut best = items[0].clone();
                for v in &items[1..] {
                    let ord = cmp_values(v, &best)?;
                    if (name == "MIN" && ord == std::cmp::Ordering::Less) || (name == "MAX" && ord == std::cmp::Ordering::Greater) {
                        best = v.clone();
                    }
                }
                ok(best)
            }
            "POW" => { argc(&a, 2, 2, name)?; ok(Value::Real(num(&a, 0, name)?.powf(num(&a, 1, name)?))) }
            "RND" => {
                argc(&a, 1, 1, name)?;
                let n = int(&a, 0, name)?;
                if n <= 0 {
                    return rt(E_ARG, "RND の引数は1以上です");
                }
                ok(Value::Int((self.next_rand() % n as u64) as i64))
            }
            "RNDF" => ok(Value::Real((self.next_rand() >> 11) as f64 / (1u64 << 53) as f64)),
            "RANDOMIZE" => {
                argc(&a, 0, 1, name)?;
                let seed = if a.is_empty() { self.start.elapsed().as_nanos() as i64 } else { int(&a, 0, name)? };
                self.rng = (seed as u64) ^ 0x9E37_79B9_7F4A_7C15;
                if self.rng == 0 {
                    self.rng = 1;
                }
                ok(Value::Int(0))
            }
            // ---- time ----
            "MAINCNT" => ok(Value::Int(self.start.elapsed().as_millis() as i64)),
            "TIME$" | "DATE$" => {
                let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
                if name == "TIME$" {
                    let s = secs.rem_euclid(86400);
                    ok(Value::str(&format!("{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)))
                } else {
                    let (y, m, d) = civil_from_days(secs.div_euclid(86400));
                    ok(Value::str(&format!("{:04}/{:02}/{:02}", y, m, d)))
                }
            }
            "WAIT" => {
                argc(&a, 1, 1, name)?;
                let ms = int(&a, 0, name)?.max(0) as u64;
                if !self.opts.fast {
                    std::thread::sleep(std::time::Duration::from_millis(ms));
                }
                ok(Value::Int(0))
            }
            "VSYNC" => {
                argc(&a, 0, 1, name)?;
                if self.in_callback {
                    return rt(E_ARG, "コールバックの中では VSYNC を呼べません");
                }
                let n = if a.is_empty() { 1 } else { int(&a, 0, name)?.max(0) as u64 };
                let _ = self.out.flush();
                self.frame_count += n;
                for t in self.input.touch.iter_mut() {
                    t.down = false;
                    t.up = false;
                }
                self.ui.new_frame();
                self.ui.blink += n;
                self.apply_script()?;
                if let Some(mut h) = self.host.take() {
                    let evs = if self.ui.is_empty() { h.present(&self.fb, n) } else { h.present(&self.composed_frame(), n) };
                    self.host = Some(h);
                    self.apply_host_events(evs)?;
                }
                self.dispatch_ui_events()?;
                if self.frame_count % 60 == 0 {
                    self.check_cycles();
                }
                self.last_vsync = std::time::Instant::now();
                self.slow_warned = false;
                if !self.opts.fast && self.host.is_none() {
                    std::thread::sleep(std::time::Duration::from_micros(16_667 * n));
                    self.last_vsync = std::time::Instant::now();
                }
                if let Some(mx) = self.opts.max_frames {
                    if self.frame_count >= mx {
                        return Err(Box::new(RtErr { code: 0, msg: "frame limit".into(), line: 0, halt: true, fatal: false }));
                    }
                }
                ok(Value::Int(0))
            }
            "XSCREEN" => {
                argc(&a, 2, 2, name)?;
                let (w, h) = (int(&a, 0, name)?, int(&a, 1, name)?);
                if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
                    return rt(E_ARG, "XSCREEN の解像度は 1〜4096 です");
                }
                self.screen = (w, h);
                self.mem_check((w * h * 4) as usize)?;
                self.fb.resize(w, h);
                ok(Value::Int(0))
            }
            // ---- arrays / dicts ----
            "PUSH" | "UNSHIFT" => {
                if a.len() < 2 {
                    return rt(E_ARG, format!("{} の引数が足りません", name));
                }
                let x = arr(&a, 0, name)?;
                self.mem_check(0)?;
                let mut v = x.borrow_mut();
                if v.len() + a.len() - 1 > MAX_ARRAY {
                    return rt(E_MEMORY, "配列の要素数が上限を超えました");
                }
                if name == "PUSH" {
                    v.extend(a[1..].iter().cloned());
                } else {
                    for (i, e) in a[1..].iter().enumerate() {
                        v.insert(i, e.clone());
                    }
                }
                ok(Value::Int(0))
            }
            "POP" | "SHIFT" => {
                argc(&a, 1, 1, name)?;
                let x = arr(&a, 0, name)?;
                let mut v = x.borrow_mut();
                if v.is_empty() {
                    return rt(E_RANGE, format!("空の配列に {} は使えません", name));
                }
                ok(if name == "POP" { v.pop().unwrap() } else { v.remove(0) })
            }
            "INSERT" => {
                argc(&a, 3, 3, name)?;
                let x = arr(&a, 0, name)?;
                let i = int(&a, 1, name)?;
                let mut v = x.borrow_mut();
                if i < 0 || i as usize > v.len() {
                    return rt(E_RANGE, "INSERT の位置が範囲外です");
                }
                if v.len() >= MAX_ARRAY {
                    return rt(E_MEMORY, "配列の要素数が上限を超えました");
                }
                v.insert(i as usize, a[2].clone());
                ok(Value::Int(0))
            }
            "REMOVE" => {
                argc(&a, 2, 2, name)?;
                let x = arr(&a, 0, name)?;
                let i = int(&a, 1, name)?;
                let mut v = x.borrow_mut();
                if i < 0 || i as usize >= v.len() {
                    return rt(E_RANGE, "REMOVE の位置が範囲外です");
                }
                ok(v.remove(i as usize))
            }
            "SORT" | "REVERSE" => {
                argc(&a, 1, 1, name)?;
                let x = arr(&a, 0, name)?;
                let mut v = x.borrow_mut();
                if name == "REVERSE" {
                    v.reverse();
                } else {
                    let mut err = None;
                    v.sort_by(|p, q| match cmp_values(p, q) {
                        Ok(o) => o,
                        Err(e) => {
                            err = Some(e);
                            std::cmp::Ordering::Equal
                        }
                    });
                    if let Some(e) = err {
                        return Err(e);
                    }
                }
                ok(Value::Int(0))
            }
            "COPY" => { argc(&a, 1, 1, name)?; ok(a[0].deep()) }
            "DEL" => {
                argc(&a, 2, 2, name)?;
                let d = dict(&a, 0, name)?;
                let k = string(&a, 1, name)?;
                if !d.borrow_mut().remove(&k) {
                    return rt(E_KEY, format!("キー \"{}\" がありません", k));
                }
                ok(Value::Int(0))
            }
            "HAS" => {
                argc(&a, 2, 2, name)?;
                let d = dict(&a, 0, name)?;
                let k = string(&a, 1, name)?;
                let r = d.borrow().contains(&k);
                ok(Value::bool(r))
            }
            "GET" => {
                argc(&a, 3, 3, name)?;
                let d = dict(&a, 0, name)?;
                let k = string(&a, 1, name)?;
                let r = d.borrow().get(&k).cloned();
                ok(r.unwrap_or_else(|| a[2].clone()))
            }
            "KEYS$" => {
                argc(&a, 1, 1, name)?;
                let d = dict(&a, 0, name)?;
                let keys: Vec<Value> = d.borrow().keys().iter().map(|k| Value::str(k)).collect();
                ok(Value::array(keys))
            }
            // ---- storage ----
            "PREF" => {
                argc(&a, 2, 2, name)?;
                let key = string(&a, 0, name)?.to_string();
                self.prefs_load();
                let found = self.prefs.as_ref().unwrap().iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
                let r = match (found, &a[1]) {
                    (Some(Value::Int(i)), Value::Int(_)) => Value::Int(i),
                    (Some(Value::Real(r)), Value::Int(_)) => Value::Int(real_to_int(r)?),
                    (Some(Value::Int(i)), Value::Real(_)) => Value::Real(i as f64),
                    (Some(Value::Real(r)), Value::Real(_)) => Value::Real(r),
                    (Some(Value::Str(s)), Value::Str(_)) => Value::Str(s),
                    _ => a[1].clone(),
                };
                ok(r)
            }
            "PREFSET" => {
                argc(&a, 2, 2, name)?;
                self.pref_set(&a)?;
                ok(Value::Int(0))
            }
            "PREFDEL" => {
                argc(&a, 1, 1, name)?;
                let key = string(&a, 0, name)?.to_string();
                self.prefs_load();
                self.prefs.as_mut().unwrap().retain(|(k, _)| *k != key);
                self.prefs_save()?;
                ok(Value::Int(0))
            }
            "SAVE" => {
                argc(&a, 2, 2, name)?;
                let p = safe_path(&self.opts.data_dir, &string(&a, 0, name)?)?;
                let text = string(&a, 1, name)?;
                if let Some(dir) = p.parent() {
                    std::fs::create_dir_all(dir).or_else(|e| rt(E_IO, format!("SAVE に失敗しました: {}", e)))?;
                }
                std::fs::write(&p, text.as_bytes()).or_else(|e| rt(E_IO, format!("SAVE に失敗しました: {}", e)))?;
                ok(Value::Int(0))
            }
            "LOAD$" => {
                argc(&a, 1, 1, name)?;
                let p = safe_path(&self.opts.data_dir, &string(&a, 0, name)?)?;
                let s = std::fs::read_to_string(&p).or_else(|e| rt(E_IO, format!("LOAD$ に失敗しました: {}", e)))?;
                ok(Value::str(&s))
            }
            "EXISTS" => {
                argc(&a, 1, 1, name)?;
                let p = safe_path(&self.opts.data_dir, &string(&a, 0, name)?)?;
                ok(Value::bool(p.is_file()))
            }
            "FILEDEL" => {
                argc(&a, 1, 1, name)?;
                let p = safe_path(&self.opts.data_dir, &string(&a, 0, name)?)?;
                std::fs::remove_file(&p).or_else(|e| rt(E_IO, format!("FILEDEL に失敗しました: {}", e)))?;
                ok(Value::Int(0))
            }
            // ---- input (idle in the headless host) ----
            "TOUCH" => {
                argc(&a, 1, 1, name)?;
                let id = int(&a, 0, name)?;
                if !(0..10).contains(&id) {
                    return rt(E_ARG, "タッチIDは 0〜9 です");
                }
                let t = &self.input.touch[id as usize];
                ok(Value::array(vec![Value::Int(t.active as i64), Value::Int(t.x as i64), Value::Int(t.y as i64)]))
            }
            "TOUCHDOWN" | "TOUCHUP" => {
                argc(&a, 1, 1, name)?;
                let id = int(&a, 0, name)?;
                if !(0..10).contains(&id) {
                    return rt(E_ARG, "タッチIDは 0〜9 です");
                }
                let t = &self.input.touch[id as usize];
                ok(Value::bool(if name == "TOUCHDOWN" { t.down } else { t.up }))
            }
            "TOUCHCOUNT" => ok(Value::Int(self.input.touch.iter().filter(|t| t.active).count() as i64)),
            "BUTTON" => ok(Value::Int(0)),
            "KEYBOARD" => {
                // single letters come back upper case so programs need not care about Shift / Caps Lock
                let k = std::mem::take(&mut self.input.key);
                let k = if k.chars().count() == 1 && k.is_ascii() { k.to_ascii_uppercase() } else { k };
                ok(Value::str(&k))
            }
            // ---- UI widgets (see ui.rs) ----
            "UIBUTTON" => {
                argc(&a, 6, 6, name)?;
                let r = self.ui.button(int(&a, 0, name)?, int(&a, 1, name)?, int(&a, 2, name)?, int(&a, 3, name)?, int(&a, 4, name)?, &a[5].to_display());
                r.or_else(|e| rt(E_MEMORY, e))?;
                ok(Value::Int(0))
            }
            "UITEXT" => {
                argc(&a, 4, 6, name)?;
                let color = if a.len() > 4 { int(&a, 4, name)? as u32 } else { 0xFFFF_FFFF };
                let scale = if a.len() > 5 { int(&a, 5, name)? } else { 1 };
                let r = self.ui.label(int(&a, 0, name)?, int(&a, 1, name)?, int(&a, 2, name)?, &a[3].to_display(), color, scale);
                r.or_else(|e| rt(E_MEMORY, e))?;
                ok(Value::Int(0))
            }
            "UIINPUT" => {
                argc(&a, 5, 6, name)?;
                let initial = if a.len() > 5 { a[5].to_display() } else { String::new() };
                let r = self.ui.input(int(&a, 0, name)?, int(&a, 1, name)?, int(&a, 2, name)?, int(&a, 3, name)?, int(&a, 4, name)?, &initial);
                r.or_else(|e| rt(E_MEMORY, e))?;
                ok(Value::Int(0))
            }
            "UIPRESSED" => { argc(&a, 1, 1, name)?; ok(Value::bool(self.ui.pressed(int(&a, 0, name)?))) }
            "UISUBMIT" => { argc(&a, 1, 1, name)?; ok(Value::bool(self.ui.submitted(int(&a, 0, name)?))) }
            "UIVALUE$" => {
                argc(&a, 1, 1, name)?;
                let id = int(&a, 0, name)?;
                match self.ui.text_of(id) {
                    Some(t) => ok(Value::str(&t)),
                    None => rt(E_ARG, format!("UI 部品 {} がありません", id)),
                }
            }
            "UISET" => {
                argc(&a, 2, 2, name)?;
                let id = int(&a, 0, name)?;
                if !self.ui.set_text(id, &a[1].to_display()) {
                    return rt(E_ARG, format!("UI 部品 {} がありません", id));
                }
                ok(Value::Int(0))
            }
            "UIENABLE" => {
                argc(&a, 2, 2, name)?;
                let id = int(&a, 0, name)?;
                if !self.ui.set_enabled(id, truthy(&a[1])?) {
                    return rt(E_ARG, format!("UI 部品 {} がありません", id));
                }
                ok(Value::Int(0))
            }
            "UIFOCUS" => {
                argc(&a, 1, 1, name)?;
                let id = int(&a, 0, name)?;
                if self.ui.widgets.iter().any(|w| w.id == id && w.kind == crate::ui::Kind::Input) {
                    self.ui.set_focus(Some(id));
                } else {
                    return rt(E_ARG, format!("入力ボックス {} がありません", id));
                }
                self.flush_ui_requests();
                ok(Value::Int(0))
            }
            "UICLR" => {
                argc(&a, 0, 1, name)?;
                let id = if a.is_empty() { None } else { Some(int(&a, 0, name)?) };
                self.ui.clear(id);
                match id {
                    Some(i) => self.ui_handlers.retain(|(_, w), _| *w != i),
                    None => self.ui_handlers.clear(),
                }
                self.flush_ui_requests();
                ok(Value::Int(0))
            }
            "DIALOG" => {
                argc(&a, 1, 1, name)?;
                self.ui.show_dialog(&a[0].to_display());
                self.flush_ui_requests();
                ok(Value::Int(0))
            }
            "UIDIALOG" => ok(Value::bool(self.ui.dialog_open())),
            "ACCEL" | "GYRO" => {
                let (x, y, z) = if name == "ACCEL" { self.input.accel } else { (0.0, 0.0, 0.0) };
                ok(Value::array(vec![Value::Real(x), Value::Real(y), Value::Real(z)]))
            }
            "SAFEAREA" => {
                let (l, t, r, b) = self.host.as_ref().map(|h| h.safe_area()).unwrap_or((0, 0, 0, 0));
                ok(Value::array(vec![Value::Int(l), Value::Int(t), Value::Int(r), Value::Int(b)]))
            }
            "RGB" => {
                argc(&a, 3, 4, name)?;
                let (al, o) = if a.len() == 4 { (int(&a, 0, name)?, 1) } else { (255, 0) };
                let c = |i: usize| -> R<i64> { Ok(int(&a, i + o, name)?.clamp(0, 255)) };
                ok(Value::Int((al.clamp(0, 255) << 24) | (c(0)? << 16) | (c(1)? << 8) | c(2)?))
            }
            // ---- drawing / sprites / sound / UI: no-ops on the CLI host ----
            "GCLS" | "GCOLOR" | "GPSET" | "GLINE" | "GBOX" | "GFILL" | "GCIRCLE" | "GPRINT" => {
                self.gfx(name, &a);
                let col = |i: usize, dflt: u32| -> R<u32> { if a.len() > i { Ok(int(&a, i, name)? as u32) } else { Ok(dflt) } };
                let cur = self.fb.color;
                match name {
                    "GCLS" => {
                        argc(&a, 0, 1, name)?;
                        let c = col(0, crate::gfx::BLACK)?;
                        self.fb.clear(c);
                    }
                    "GCOLOR" => {
                        argc(&a, 1, 1, name)?;
                        self.fb.color = col(0, cur)?;
                    }
                    "GPSET" => {
                        argc(&a, 2, 3, name)?;
                        let c = col(2, cur)?;
                        self.fb.pset(int(&a, 0, name)?, int(&a, 1, name)?, c);
                    }
                    "GLINE" | "GBOX" | "GFILL" => {
                        argc(&a, 4, 5, name)?;
                        let c = col(4, cur)?;
                        let (x0, y0, x1, y1) = (int(&a, 0, name)?, int(&a, 1, name)?, int(&a, 2, name)?, int(&a, 3, name)?);
                        match name {
                            "GLINE" => self.fb.line(x0, y0, x1, y1, c),
                            "GBOX" => self.fb.rect(x0, y0, x1, y1, c),
                            _ => self.fb.fill(x0, y0, x1, y1, c),
                        }
                    }
                    "GCIRCLE" => {
                        argc(&a, 3, 4, name)?;
                        let c = col(3, cur)?;
                        self.fb.circle(int(&a, 0, name)?, int(&a, 1, name)?, int(&a, 2, name)?, c);
                    }
                    _ => {
                        // GPRINT x, y, text [, color [, scale]]  (scale 1〜16: each font pixel becomes scale×scale)
                        argc(&a, 3, 5, name)?;
                        let c = col(3, cur)?;
                        let scale = if a.len() > 4 { int(&a, 4, name)?.clamp(1, 16) } else { 1 };
                        let text = a[2].to_display();
                        let (x, y) = (int(&a, 0, name)?, int(&a, 1, name)?);
                        if scale == 1 {
                            self.fb.text(x, y, &text, c);
                        } else {
                            self.fb.text_scaled(x, y, &text, scale, c);
                        }
                    }
                }
                ok(Value::Int(0))
            }
            "SPSET" | "SPOFS" | "SPCHR" | "SPSCALE" | "SPROT" | "SPCLR" | "BEEP" | "SEPLAY" | "BGMPLAY" | "BGMSTOP" | "VOLUME" => {
                self.gfx(name, &a);
                if matches!(name, "BEEP" | "SEPLAY" | "BGMPLAY" | "BGMSTOP" | "VOLUME") {
                    self.host_command(name, &a);
                }
                ok(Value::Int(0))
            }
            "SPCOL" => {
                self.gfx(name, &a);
                ok(Value::Int(0))
            }
            _ => {
                let _ = is_stmt;
                Ok(None)
            }
        }
    }
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n")
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

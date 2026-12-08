//! Interpreter core: modules, scopes, statements and expressions.
use crate::ast::*;
use crate::parser;
use crate::value::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

pub const E_RANGE: i64 = 1;
pub const E_TYPE: i64 = 2;
pub const E_DIV0: i64 = 3;
pub const E_KEY: i64 = 4;
pub const E_IO: i64 = 5;
pub const E_ARG: i64 = 6;
pub const E_STACK: i64 = 7;
pub const E_MEMORY: i64 = 8;

pub const MAX_ARRAY: usize = 10_000_000;
pub const MAX_DICT: usize = 1_000_000;
pub const MAX_STR: usize = 16_000_000;
pub const MAX_DEPTH: usize = 2000;

#[derive(Debug)]
pub struct RtErr {
    pub code: i64,
    pub msg: String,
    pub line: u32,
    /// clean stop requested by the host (e.g. --frames reached)
    pub halt: bool,
    /// not catchable by TRY (forced stop)
    pub fatal: bool,
}
pub type R<T> = Result<T, Box<RtErr>>;

pub fn rt<T>(code: i64, msg: impl Into<String>) -> R<T> {
    Err(Box::new(RtErr { code, msg: msg.into(), line: 0, halt: false, fatal: false }))
}

#[derive(Clone)]
pub struct Options {
    pub max_frames: Option<u64>,
    pub fast: bool,
    pub gfx_log: bool,
    pub watchdog: bool,
    pub warn_cycles: bool,
    pub data_dir: PathBuf,
    /// input script text (see script.rs)
    pub script: Option<String>,
    /// initial logical resolution (pocketbasic.toml `screen`; XSCREEN overrides it)
    pub screen: (i64, i64),
    /// heap limit in bytes (spec: 128MB); exceeding it raises #E_MEMORY
    pub memory_limit: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options { max_frames: None, fast: false, gfx_log: false, watchdog: true, warn_cycles: false, data_dir: PathBuf::from(".pocbc"), script: None, screen: (360, 640), memory_limit: 128 * 1024 * 1024 }
    }
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    pub path: String,
    pub source: String,
}

#[derive(Clone, Debug)]
pub struct Bundle {
    /// files[0] is the entry point. Paths are relative to src/.
    pub files: Vec<SourceFile>,
    /// Pre-parsed modules (loaded from a .pbc); these take precedence over `files[..].source`.
    pub asts: HashMap<String, Vec<Stmt>>,
}

impl Bundle {
    pub fn from_sources(files: Vec<SourceFile>) -> Bundle {
        Bundle { files, asts: HashMap::new() }
    }
}

pub struct Func {
    pub def: FuncDef,
    pub module: usize,
}

#[derive(Default)]
pub struct Module {
    pub path: String,
    pub funcs: HashMap<String, Rc<Func>>,
    pub structs: HashMap<String, Rc<StructDef>>,
    pub consts: HashMap<String, Value>,
    pub common_consts: HashSet<String>,
    pub aliases: HashMap<String, usize>,
    pub globals: HashMap<String, Value>,
    pub origin: HashMap<String, String>,
    pub strict: bool,
    pub stmts: Rc<Vec<Stmt>>,
}

#[derive(Default, Clone)]
pub struct Touch {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub down: bool,
    pub up: bool,
}

#[derive(Default)]
pub struct Input {
    pub touch: [Touch; 10],
    /// last reported position per touch slot (also for touches owned by the UI)
    pub last: [(f64, f64); 10],
    pub key: String,
    pub accel: (f64, f64, f64),
}

pub struct Frame {
    pub locals: HashMap<String, Value>,
    pub gdecl: HashSet<String>,
    pub module: usize,
    pub top: bool,
}

pub enum Flow {
    Normal,
    Break,
    Continue,
    Return(Option<Value>),
    Goto(String),
    Gosub(String),
}

pub struct Interp {
    pub modules: Vec<Module>,
    pub order: Vec<usize>,
    pub frames: Vec<Frame>,
    pub out: Box<dyn Write>,
    pub opts: Options,
    pub rng: u64,
    pub start: Instant,
    pub last_vsync: Instant,
    pub frame_count: u64,
    pub steps: u64,
    pub handlers: HashMap<String, (usize, String)>,
    /// `ON CLICK/CHANGE/SUBMIT id CALL f`: (event, widget id) -> (module, function)
    pub ui_handlers: HashMap<(String, i64), (usize, String)>,
    /// true while a callback runs (callbacks must not call VSYNC)
    pub in_callback: bool,
    pub screen: (i64, i64),
    pub prefs: Option<Vec<(String, Value)>>,
    pub slow_warned: bool,
    pub cycle_warned: bool,
    pub input: Input,
    pub host: Option<Box<dyn crate::host::Host>>,
    pub ui: crate::ui::Ui,
    pub fb: crate::gfx::Framebuffer,
    pub script: Vec<(u64, crate::script::Cmd)>,
    pub script_pos: usize,
    sources: HashMap<String, String>,
    asts: HashMap<String, Vec<Stmt>>,
    loaded: HashMap<String, usize>,
}

pub fn is_place(e: &Expr) -> bool {
    matches!(e, Expr::Var(_) | Expr::Index(..) | Expr::DictIdx(..) | Expr::Field(..))
}

fn place_name(e: &Expr) -> &str {
    match e {
        Expr::Var(n) => n,
        Expr::Index(b, _) | Expr::DictIdx(b, _) => place_name(b),
        Expr::Field(_, f) => f,
        _ => "",
    }
}

pub fn real_to_int(r: f64) -> R<i64> {
    if r.is_nan() || r.is_infinite() {
        return rt(E_ARG, "数値が整数に変換できません");
    }
    Ok(r.floor() as i64)
}

pub fn coerce(name: &str, v: Value) -> R<Value> {
    match (name.chars().last(), &v) {
        (Some('%'), Value::Real(r)) => Ok(Value::Int(real_to_int(*r)?)),
        (Some('%'), Value::Str(_)) => rt(E_TYPE, "文字列を整数変数に代入できません"),
        (Some('$'), Value::Int(_)) | (Some('$'), Value::Real(_)) => rt(E_TYPE, "数値を文字列変数に代入できません"),
        (Some('%'), _) | (Some('$'), _) => Ok(v),
        (_, Value::Int(i)) => Ok(Value::Real(*i as f64)),
        (_, Value::Str(_)) if !name.is_empty() => rt(E_TYPE, "文字列を実数変数に代入できません(変数名に $ を付けてください)"),
        _ => Ok(v),
    }
}

pub fn to_index(v: &Value) -> R<i64> {
    match v {
        Value::Int(i) => Ok(*i),
        Value::Real(r) => real_to_int(*r),
        _ => rt(E_TYPE, format!("添字に{}は使えません", v.type_name())),
    }
}

pub fn truthy(v: &Value) -> R<bool> {
    match v {
        Value::Int(i) => Ok(*i != 0),
        Value::Real(r) => Ok(*r != 0.0),
        _ => rt(E_TYPE, format!("条件に{}は使えません", v.type_name())),
    }
}

fn as_f64(v: &Value) -> R<f64> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Real(r) => Ok(*r),
        _ => rt(E_TYPE, format!("数値が必要ですが{}が渡されました", v.type_name())),
    }
}

fn as_i64(v: &Value) -> R<i64> {
    match v {
        Value::Int(i) => Ok(*i),
        Value::Real(r) => real_to_int(*r),
        _ => rt(E_TYPE, format!("数値が必要ですが{}が渡されました", v.type_name())),
    }
}

/// Structural equality of arrays, dictionaries and structs (never an error: different shapes are just unequal).
pub fn deep_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Int(_) | Value::Real(_), Value::Int(_) | Value::Real(_)) => as_f64(a).ok() == as_f64(b).ok(),
        (Value::Array(x), Value::Array(y)) => {
            let (x, y) = (x.borrow(), y.borrow());
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| deep_eq(p, q))
        }
        (Value::Dict(x), Value::Dict(y)) => {
            let (x, y) = (x.borrow(), y.borrow());
            x.len() == y.len() && x.items.iter().all(|(k, v)| y.get(k).map_or(false, |w| deep_eq(v, w)))
        }
        (Value::Struct(x), Value::Struct(y)) => x.def.name == y.def.name && x.fields.iter().zip(y.fields.iter()).all(|(p, q)| deep_eq(p, q)),
        _ => false,
    }
}

fn is_composite(v: &Value) -> bool {
    matches!(v, Value::Array(_) | Value::Dict(_) | Value::Struct(_))
}

pub fn values_equal(a: &Value, b: &Value) -> R<bool> {
    if is_composite(a) || is_composite(b) {
        return Ok(deep_eq(a, b));
    }
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(x == y),
        (Value::Str(x), Value::Str(y)) => Ok(x == y),
        (Value::Str(_), _) | (_, Value::Str(_)) => rt(E_TYPE, "数値と文字列は比較できません"),
        _ => Ok(as_f64(a)? == as_f64(b)?),
    }
}

pub fn arith(op: BinOp, a: &Value, b: &Value) -> R<Value> {
    use BinOp::*;
    match op {
        Add => match (a, b) {
            (Value::Str(x), Value::Str(y)) => {
                let mut s = String::with_capacity(x.len() + y.len());
                s.push_str(x);
                s.push_str(y);
                if s.len() > MAX_STR && s.chars().count() > MAX_STR {
                    return rt(E_MEMORY, "文字列が長すぎます");
                }
                Ok(Value::Str(Rc::from(s)))
            }
            (Value::Int(x), Value::Int(y)) => Ok(Value::Int(x.wrapping_add(*y))),
            (Value::Str(_), _) | (_, Value::Str(_)) => rt(E_TYPE, "数値と文字列は + で結合できません(STR$ / VAL を使ってください)"),
            _ => Ok(Value::Real(as_f64(a)? + as_f64(b)?)),
        },
        Sub | Mul => match (a, b) {
            (Value::Int(x), Value::Int(y)) => Ok(Value::Int(if op == Sub { x.wrapping_sub(*y) } else { x.wrapping_mul(*y) })),
            _ => {
                let (x, y) = (as_f64(a)?, as_f64(b)?);
                Ok(Value::Real(if op == Sub { x - y } else { x * y }))
            }
        },
        Div => {
            let (x, y) = (as_f64(a)?, as_f64(b)?);
            if y == 0.0 {
                return rt(E_DIV0, "ゼロ除算です");
            }
            Ok(Value::Real(x / y))
        }
        IDiv | Mod => {
            let (x, y) = (as_i64(a)?, as_i64(b)?);
            if y == 0 {
                return rt(E_DIV0, "ゼロ除算です");
            }
            Ok(Value::Int(if op == IDiv { x.wrapping_div(y) } else { x.wrapping_rem(y) }))
        }
        Shl | Shr => {
            let (x, y) = (as_i64(a)?, as_i64(b)?);
            if !(0..64).contains(&y) {
                return rt(E_ARG, "シフト量が範囲外です");
            }
            Ok(Value::Int(if op == Shl { x.wrapping_shl(y as u32) } else { x >> y }))
        }
        Eq => Ok(Value::bool(values_equal(a, b)?)),
        Ne => Ok(Value::bool(!values_equal(a, b)?)),
        Lt | Gt | Le | Ge => {
            let ord = match (a, b) {
                (Value::Int(x), Value::Int(y)) => x.cmp(y),
                (Value::Str(x), Value::Str(y)) => x.cmp(y),
                (Value::Str(_), _) | (_, Value::Str(_)) => return rt(E_TYPE, "数値と文字列は比較できません"),
                (Value::Int(_) | Value::Real(_), Value::Int(_) | Value::Real(_)) => as_f64(a)?.partial_cmp(&as_f64(b)?).unwrap_or(std::cmp::Ordering::Equal),
                _ => return rt(E_TYPE, format!("{}と{}は大小を比較できません(数値どうし、文字列どうしだけ。== と != は配列・辞書・構造体にも使えます)", a.type_name(), b.type_name())),
            };
            use std::cmp::Ordering::*;
            Ok(Value::bool(match op {
                Lt => ord == Less,
                Gt => ord == Greater,
                Le => ord != Greater,
                _ => ord != Less,
            }))
        }
        And | Or | Xor => {
            let (x, y) = (as_i64(a)?, as_i64(b)?);
            Ok(Value::Int(match op {
                And => x & y,
                Or => x | y,
                _ => x ^ y,
            }))
        }
    }
}

fn index_apply(bv: &mut Value, ix: &[i64], f: &mut dyn FnMut(&mut Value) -> R<()>) -> R<()> {
    let tn = bv.type_name();
    match bv {
        Value::Array(rc) => {
            let mut a = rc.borrow_mut();
            descend(&mut a, ix, f)
        }
        _ => rt(E_TYPE, format!("{}に添字は使えません", tn)),
    }
}

fn descend(v: &mut Vec<Value>, ix: &[i64], f: &mut dyn FnMut(&mut Value) -> R<()>) -> R<()> {
    let i = ix[0];
    if i < 0 || i as usize >= v.len() {
        return rt(E_RANGE, format!("添字 {} が範囲外です(要素数 {})", i, v.len()));
    }
    let slot = &mut v[i as usize];
    if ix.len() == 1 {
        f(slot)
    } else {
        match slot {
            Value::Array(rc) => {
                let mut a = rc.borrow_mut();
                descend(&mut a, &ix[1..], f)
            }
            _ => rt(E_TYPE, "添字の次元が多すぎます"),
        }
    }
}

fn find_label(stmts: &[Stmt], l: &str) -> Option<usize> {
    stmts.iter().position(|s| matches!(&s.kind, StmtKind::Label(n) if n == l))
}

macro_rules! loop_flow {
    ($self:ident, $body:expr) => {
        match $self.exec_block($body)? {
            Flow::Normal | Flow::Continue => {}
            Flow::Break => break,
            f => return Ok(f),
        }
    };
}

impl Interp {
    pub fn new(bundle: Bundle, opts: Options, out: Box<dyn Write>) -> Result<Interp, String> {
        let (sw, sh) = (opts.screen.0.clamp(1, 4096), opts.screen.1.clamp(1, 4096));
        let mut it = Interp {
            modules: Vec::new(),
            order: Vec::new(),
            frames: Vec::new(),
            out,
            opts,
            rng: 0x9E37_79B9_7F4A_7C15 ^ (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)),
            start: Instant::now(),
            last_vsync: Instant::now(),
            frame_count: 0,
            steps: 0,
            handlers: HashMap::new(),
            ui_handlers: HashMap::new(),
            in_callback: false,
            screen: (sw, sh),
            prefs: None,
            slow_warned: false,
            cycle_warned: false,
            input: Input::default(),
            host: None,
            ui: crate::ui::Ui::default(),
            fb: crate::gfx::Framebuffer::new(sw, sh),
            script: Vec::new(),
            script_pos: 0,
            sources: bundle.files.iter().map(|f| (f.path.clone(), f.source.clone())).collect(),
            asts: bundle.asts,
            loaded: HashMap::new(),
        };
        if let Some(t) = &it.opts.script {
            it.script = crate::script::parse(t)?;
        }
        let entry = bundle.files.first().ok_or("ソースファイルがありません")?.path.clone();
        let mut stack = Vec::new();
        it.load_module(&entry, &mut stack)?;
        Ok(it)
    }

    fn fmt_err(&self, path: &str, e: &RtErr) -> String {
        format!("{}:{}: {}", path, e.line, e.msg)
    }

    fn load_module(&mut self, path: &str, stack: &mut Vec<String>) -> Result<usize, String> {
        if let Some(&i) = self.loaded.get(path) {
            return Ok(i);
        }
        if stack.iter().any(|p| p == path) {
            return Err(format!("循環する USE です: {} -> {}", stack.join(" -> "), path));
        }
        let stmts = match self.asts.get(path) {
            Some(a) => a.clone(),
            None => {
                let src = self.sources.get(path).cloned().ok_or_else(|| format!("USE したファイルが見つかりません: {}", path))?;
                parser::parse(&src).map_err(|e| format!("{}:{}", path, e))?
            }
        };
        crate::check::check_module(&stmts).map_err(|e| format!("{}:{}", path, e))?;
        if stmts.iter().any(|s| matches!(s.kind, StmtKind::OptionStrict)) {
            crate::strict::check(&stmts).map_err(|e| format!("{}:{}", path, e))?;
        }
        let idx = self.modules.len();
        self.modules.push(Module { path: path.to_string(), stmts: Rc::new(stmts), ..Default::default() });
        stack.push(path.to_string());
        let stmts = self.modules[idx].stmts.clone();
        // 1. USE
        for s in stmts.iter() {
            if let StmtKind::Use { path: up, alias } = &s.kind {
                let dep = self.load_module(up, stack).map_err(|e| if e.contains(':') { e } else { format!("{}:{}: {}", path, s.line, e) })?;
                match alias {
                    Some(a) => {
                        self.modules[idx].aliases.insert(a.clone(), dep);
                    }
                    None => self.merge_commons(idx, dep, path, s.line)?,
                }
            }
        }
        // 2. hoist definitions
        for s in stmts.iter() {
            let here = format!("{}:{}", path, s.line);
            match &s.kind {
                StmtKind::OptionStrict => self.modules[idx].strict = true,
                StmtKind::Def(d) => {
                    self.check_dup(idx, &d.name, &here)?;
                    let m = &mut self.modules[idx];
                    m.funcs.insert(d.name.clone(), Rc::new(Func { def: d.clone(), module: idx }));
                    m.origin.insert(d.name.clone(), here);
                }
                StmtKind::Struct(sd) => {
                    self.check_dup(idx, &sd.name, &here)?;
                    let m = &mut self.modules[idx];
                    m.structs.insert(sd.name.clone(), Rc::new(sd.clone()));
                    m.origin.insert(sd.name.clone(), here);
                }
                _ => {}
            }
        }
        for s in stmts.iter() {
            if let StmtKind::Const { name, value, common } = &s.kind {
                let here = format!("{}:{}", path, s.line);
                self.check_dup(idx, &format!("#{}", name), &here)?;
                self.frames.push(Frame { locals: HashMap::new(), gdecl: HashSet::new(), module: idx, top: true });
                let r = self.eval(value);
                self.frames.pop();
                let v = r.map_err(|mut e| {
                    e.line = s.line;
                    self.fmt_err(path, &e)
                })?;
                let m = &mut self.modules[idx];
                m.consts.insert(name.clone(), v);
                m.origin.insert(format!("#{}", name), here);
                if *common {
                    m.common_consts.insert(name.clone());
                }
            }
        }
        stack.pop();
        self.loaded.insert(path.to_string(), idx);
        self.order.push(idx);
        Ok(idx)
    }

    fn check_dup(&self, idx: usize, name: &str, here: &str) -> Result<(), String> {
        if let Some(prev) = self.modules[idx].origin.get(name) {
            return Err(format!("名前 {} が重複して定義されています: {} と {}", name, prev, here));
        }
        Ok(())
    }

    fn merge_commons(&mut self, idx: usize, dep: usize, path: &str, line: u32) -> Result<(), String> {
        let here = format!("{}:{}", path, line);
        let mut funcs = Vec::new();
        let mut structs = Vec::new();
        let mut consts = Vec::new();
        {
            let d = &self.modules[dep];
            for (n, f) in &d.funcs {
                if f.def.common {
                    funcs.push((n.clone(), f.clone(), d.origin.get(n).cloned().unwrap_or_default()));
                }
            }
            for (n, s) in &d.structs {
                if s.common {
                    structs.push((n.clone(), s.clone(), d.origin.get(n).cloned().unwrap_or_default()));
                }
            }
            for n in &d.common_consts {
                consts.push((n.clone(), d.consts[n].clone(), d.origin.get(&format!("#{}", n)).cloned().unwrap_or_default()));
            }
        }
        for (n, f, o) in funcs {
            self.check_dup(idx, &n, &o).map_err(|e| format!("{} (USE {})", e, here))?;
            let m = &mut self.modules[idx];
            m.funcs.insert(n.clone(), f);
            m.origin.insert(n, o);
        }
        for (n, s, o) in structs {
            self.check_dup(idx, &n, &o).map_err(|e| format!("{} (USE {})", e, here))?;
            let m = &mut self.modules[idx];
            m.structs.insert(n.clone(), s);
            m.origin.insert(n, o);
        }
        for (n, v, o) in consts {
            let key = format!("#{}", n);
            self.check_dup(idx, &key, &o).map_err(|e| format!("{} (USE {})", e, here))?;
            let m = &mut self.modules[idx];
            m.consts.insert(n.clone(), v);
            m.common_consts.insert(n);
            m.origin.insert(key, o);
        }
        Ok(())
    }

    /// Run top-level statements of every module, then MAIN.
    pub fn run(&mut self) -> Result<(), String> {
        if let Err(e) = self.apply_script() {
            return self.finish_err(0, e);
        }
        let order = self.order.clone();
        for m in order {
            let stmts = self.modules[m].stmts.clone();
            self.frames.push(Frame { locals: HashMap::new(), gdecl: HashSet::new(), module: m, top: true });
            let r = self.exec_body(&stmts);
            self.frames.pop();
            if let Err(e) = r {
                return self.finish_err(m, e);
            }
        }
        let main = self.modules[0].funcs.get("MAIN").cloned();
        if let Some(f) = main {
            if let Err(e) = self.call_user(&f, &[]) {
                return self.finish_err(0, e);
            }
        }
        self.check_cycles();
        let _ = self.out.flush();
        Ok(())
    }

    fn finish_err(&mut self, _m: usize, e: Box<RtErr>) -> Result<(), String> {
        let _ = self.out.flush();
        if e.halt {
            return Ok(());
        }
        Err(format!("{}: {}", e.line, e.msg))
    }

    // ---------- lookup ----------
    pub fn cur_module(&self) -> usize {
        self.frames.last().map(|f| f.module).unwrap_or(0)
    }

    pub fn find_func(&self, m: usize, name: &str) -> Option<Rc<Func>> {
        if let Some((a, n)) = name.split_once('.') {
            let t = *self.modules[m].aliases.get(a)?;
            let f = self.modules[t].funcs.get(n)?;
            if f.def.common { Some(f.clone()) } else { None }
        } else {
            self.modules[m].funcs.get(name).cloned()
        }
    }

    pub fn find_struct(&self, m: usize, name: &str) -> Option<Rc<StructDef>> {
        if let Some((a, n)) = name.split_once('.') {
            let t = *self.modules[m].aliases.get(a)?;
            let s = self.modules[t].structs.get(n)?;
            if s.common { Some(s.clone()) } else { None }
        } else {
            self.modules[m].structs.get(name).cloned()
        }
    }

    pub fn default_typed(&mut self, ty: &str) -> R<Value> {
        let m = self.cur_module();
        match self.find_struct(m, ty) {
            Some(sd) => self.make_struct(&sd),
            None => rt(E_ARG, format!("型 {} が定義されていません", ty)),
        }
    }

    pub fn make_struct(&mut self, sd: &Rc<StructDef>) -> R<Value> {
        let mut fields = Vec::with_capacity(sd.fields.len());
        for (n, k) in &sd.fields {
            match field_default(k, n) {
                Some(v) => fields.push(v),
                None => {
                    if let FKind::Typed(t) = k {
                        fields.push(self.default_typed(t)?);
                    }
                }
            }
        }
        Ok(Value::Struct(Box::new(StructVal { def: sd.clone(), fields })))
    }

    fn get_const(&self, name: &str) -> R<Value> {
        let m = self.cur_module();
        if let Some((a, n)) = name.split_once('.') {
            if let Some(&t) = self.modules[m].aliases.get(a) {
                if self.modules[t].common_consts.contains(n) {
                    return Ok(self.modules[t].consts[n].clone());
                }
            }
            return rt(E_ARG, format!("定数 #{} は公開されていません", name));
        }
        if let Some(v) = self.modules[m].consts.get(name) {
            return Ok(v.clone());
        }
        match builtin_const(name) {
            Some(v) => Ok(v),
            None => rt(E_ARG, format!("定数 #{} が定義されていません", name)),
        }
    }

    // ---------- variables ----------
    fn scope_flags(&self, name: &str) -> (bool, usize) {
        let fr = self.frames.last().expect("no frame");
        (fr.top || fr.gdecl.contains(name), fr.module)
    }

    pub fn declare(&mut self, name: &str, v: Value) {
        let (g, m) = self.scope_flags(name);
        if g {
            self.modules[m].globals.insert(name.to_string(), v);
        } else {
            self.frames.last_mut().unwrap().locals.insert(name.to_string(), v);
        }
    }

    fn var_slot(&mut self, name: &str) -> R<&mut Value> {
        let (g, m) = self.scope_flags(name);
        let strict = self.modules[m].strict;
        let map = if g { &mut self.modules[m].globals } else { &mut self.frames.last_mut().unwrap().locals };
        if !map.contains_key(name) {
            if strict {
                return rt(E_ARG, format!("変数 {} は宣言されていません(OPTION STRICT)", name));
            }
            map.insert(name.to_string(), default_for(name));
        }
        Ok(map.get_mut(name).unwrap())
    }

    fn read_var(&mut self, name: &str) -> R<Value> {
        let (g, m) = self.scope_flags(name);
        let found = if g { self.modules[m].globals.get(name).cloned() } else { self.frames.last().unwrap().locals.get(name).cloned() };
        if let Some(v) = found {
            return Ok(v);
        }
        if crate::builtin_table::is_builtin(name) {
            return rt(E_ARG, format!("{} は組み込みの関数・命令です。関数は {}() のように () を付けて呼びます", name, name));
        }
        if self.modules[m].strict {
            return rt(E_ARG, format!("変数 {} は宣言されていません(OPTION STRICT)", name));
        }
        Ok(default_for(name))
    }

    // ---------- places ----------
    fn modify(&mut self, e: &Expr, f: &mut dyn FnMut(&mut Value) -> R<()>) -> R<()> {
        match e {
            Expr::Var(n) => {
                let v = self.var_slot(n)?;
                f(v)
            }
            Expr::Index(b, idx) => {
                let mut ix = Vec::with_capacity(idx.len());
                for i in idx {
                    let v = self.eval(i)?;
                    ix.push(to_index(&v)?);
                }
                self.modify(b, &mut |bv: &mut Value| index_apply(bv, &ix, &mut *f))
            }
            Expr::DictIdx(b, k) => {
                let key = self.eval_key(k)?;
                self.modify(b, &mut |bv: &mut Value| match bv {
                    Value::Dict(rc) => match rc.borrow_mut().get_mut(&key) {
                        Some(v) => f(v),
                        None => rt(E_KEY, format!("キー \"{}\" がありません", key)),
                    },
                    _ => rt(E_TYPE, "辞書ではない値に {} は使えません"),
                })
            }
            Expr::Field(b, name) => self.modify(b, &mut |bv: &mut Value| match bv {
                Value::Struct(s) => match s.def.fields.iter().position(|(n, _)| n == name) {
                    Some(i) => f(&mut s.fields[i]),
                    None => rt(E_ARG, format!("構造体 {} にフィールド {} がありません", s.def.name, name)),
                },
                _ => rt(E_TYPE, format!("構造体ではない値に .{} は使えません", name)),
            }),
            _ => {
                let mut v = self.eval(e)?;
                f(&mut v)
            }
        }
    }

    fn eval_key(&mut self, k: &Expr) -> R<String> {
        match self.eval(k)? {
            Value::Str(s) => Ok(s.to_string()),
            _ => rt(E_TYPE, "辞書のキーは文字列だけです"),
        }
    }

    pub fn assign(&mut self, t: &Expr, v: Value) -> R<()> {
        let v = coerce(place_name(t), v)?;
        match t {
            Expr::DictIdx(b, k) => {
                let key = self.eval_key(k)?;
                let mut slot = Some(v);
                self.modify(b, &mut |bv: &mut Value| match bv {
                    Value::Dict(rc) => {
                        let mut d = rc.borrow_mut();
                        if d.len() >= MAX_DICT && !d.contains(&key) {
                            return rt(E_MEMORY, "辞書の要素数の上限を超えました");
                        }
                        d.insert(key.clone(), slot.take().unwrap());
                        Ok(())
                    }
                    _ => rt(E_TYPE, "辞書ではない値に {} は使えません"),
                })
            }
            Expr::Var(_) | Expr::Index(..) | Expr::Field(..) => {
                let mut slot = Some(v);
                self.modify(t, &mut |s: &mut Value| {
                    *s = slot.take().unwrap();
                    Ok(())
                })
            }
            _ => rt(E_ARG, "代入できない式です"),
        }
    }

    fn assign_decl(&mut self, t: &Expr, v: Value) -> R<()> {
        if let Expr::Var(n) = t {
            let v = coerce(n, v)?;
            self.declare(n, v);
            Ok(())
        } else {
            self.assign(t, v)
        }
    }

    // ---------- expressions ----------
    pub fn eval(&mut self, e: &Expr) -> R<Value> {
        match e {
            Expr::Int(i) => Ok(Value::Int(*i)),
            Expr::Real(r) => Ok(Value::Real(*r)),
            Expr::Str(s) => Ok(Value::str(s)),
            Expr::Var(n) => self.read_var(n),
            Expr::Const(n) => self.get_const(n),
            Expr::Index(..) | Expr::DictIdx(..) | Expr::Field(..) => {
                let mut out = None;
                self.modify(e, &mut |v: &mut Value| {
                    out = Some(v.clone());
                    Ok(())
                })?;
                Ok(out.unwrap())
            }
            Expr::Call(name, args) => self.call_expr(name, args),
            Expr::Bin(op, a, b) => {
                let x = self.eval(a)?;
                let y = self.eval(b)?;
                arith(*op, &x, &y)
            }
            Expr::Un(UnOp::Neg, a) => match self.eval(a)? {
                Value::Int(i) => Ok(Value::Int(i.wrapping_neg())),
                Value::Real(r) => Ok(Value::Real(-r)),
                v => rt(E_TYPE, format!("{}に - は使えません", v.type_name())),
            },
            Expr::Un(UnOp::Not, a) => match self.eval(a)? {
                Value::Int(i) => Ok(Value::Int(!i)),
                Value::Real(r) => Ok(Value::Int(!real_to_int(r)?)),
                v => rt(E_TYPE, format!("{}に NOT は使えません", v.type_name())),
            },
            Expr::ArrLit(items) => {
                let mut v = Vec::with_capacity(items.len());
                for i in items {
                    v.push(self.eval(i)?);
                }
                Ok(Value::array(v))
            }
            Expr::DictLit(items) => {
                let mut m = OMap::new();
                for (k, v) in items {
                    let key = self.eval_key(k)?;
                    let val = self.eval(v)?;
                    m.insert(key, val);
                }
                Ok(Value::dict(m))
            }
        }
    }

    pub fn eval_cond(&mut self, e: &Expr) -> R<bool> {
        match e {
            Expr::Bin(BinOp::And, a, b) => Ok(self.eval_cond(a)? && self.eval_cond(b)?),
            Expr::Bin(BinOp::Or, a, b) => Ok(self.eval_cond(a)? || self.eval_cond(b)?),
            Expr::Bin(BinOp::Xor, a, b) => Ok(self.eval_cond(a)? != self.eval_cond(b)?),
            Expr::Un(UnOp::Not, a) => Ok(!self.eval_cond(a)?),
            _ => {
                let v = self.eval(e)?;
                truthy(&v)
            }
        }
    }

    fn call_expr(&mut self, name: &str, args: &[Expr]) -> R<Value> {
        let m = self.cur_module();
        if let Some(f) = self.find_func(m, name) {
            if !f.def.is_function() {
                return rt(E_ARG, format!("{} は命令なので式の中では使えません(値を返すには、名前の末尾に % か $ を付けるか、OUT / RETURN 式を使います)", name));
            }
            return self.call_user(&f, args);
        }
        if let Some(sd) = self.find_struct(m, name) {
            return self.construct(&sd, args);
        }
        if let Some(info) = crate::builtin_table::lookup(name) {
            if info.kind == crate::builtin_table::Kind::Cmd {
                return rt(E_ARG, format!("{} は命令なので式の中では使えません(文として書いてください)", name));
            }
        }
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            vals.push(self.eval(a)?);
        }
        match self.builtin(name, vals, false)? {
            Some(v) => Ok(v),
            None => rt(E_ARG, format!("関数 {} が定義されていません", name)),
        }
    }

    fn construct(&mut self, sd: &Rc<StructDef>, args: &[Expr]) -> R<Value> {
        if args.len() > sd.fields.len() {
            return rt(E_ARG, format!("{} のフィールド数({})より引数が多いです", sd.name, sd.fields.len()));
        }
        let mut sv = match self.make_struct(sd)? {
            Value::Struct(s) => s,
            _ => unreachable!(),
        };
        for (i, a) in args.iter().enumerate() {
            let v = self.eval(a)?;
            let (fname, kind) = &sd.fields[i];
            sv.fields[i] = if *kind == FKind::Scalar { coerce(fname, v)? } else { v };
        }
        Ok(Value::Struct(sv))
    }

    pub fn call_user(&mut self, f: &Rc<Func>, args: &[Expr]) -> R<Value> {
        if self.frames.len() >= MAX_DEPTH {
            return rt(E_STACK, "呼び出しが深すぎます");
        }
        let d = &f.def;
        if args.len() > d.params.len() {
            return rt(E_ARG, format!("{} の引数が多すぎます(最大 {})", d.name, d.params.len()));
        }
        let mut locals = HashMap::new();
        for (i, p) in d.params.iter().enumerate() {
            let v = if i < args.len() {
                if p.is_ref && !is_place(&args[i]) {
                    return rt(E_ARG, format!("REF 引数 {} には変数・要素・フィールドを渡してください", p.name));
                }
                self.eval(&args[i])?
            } else if let Some(dv) = &p.default {
                self.eval(dv)?
            } else {
                return rt(E_ARG, format!("{} の引数 {} が足りません", d.name, p.name));
            };
            let v = match p.kind {
                PKind::Scalar => coerce(&p.name, v)?,
                PKind::Array if !matches!(v, Value::Array(_)) => return rt(E_TYPE, format!("引数 {} には配列が必要です", p.name)),
                PKind::Dict if !matches!(v, Value::Dict(_)) => return rt(E_TYPE, format!("引数 {} には辞書が必要です", p.name)),
                _ => v,
            };
            locals.insert(p.name.clone(), v);
        }
        self.frames.push(Frame { locals, gdecl: HashSet::new(), module: f.module, top: false });
        let mut setup: R<()> = Ok(());
        for (o, ty) in &d.outs {
            let v = match ty {
                Some(t) => self.default_typed(t),
                None => Ok(default_for(o)),
            };
            match v {
                Ok(v) => {
                    self.frames.last_mut().unwrap().locals.insert(o.clone(), v);
                }
                Err(e) => {
                    setup = Err(e);
                    break;
                }
            }
        }
        let r = match setup {
            Ok(()) => self.exec_body(&d.body),
            Err(e) => Err(e),
        };
        if self.opts.warn_cycles {
            self.check_cycles(); // before the frame's locals are dropped
        }
        let fr = self.frames.pop().unwrap();
        let flow = r?;
        let ret = if d.outs.is_empty() {
            match flow {
                Flow::Return(Some(v)) => coerce(&d.name, v)?,
                _ => default_for(&d.name),
            }
        } else if d.outs.len() == 1 {
            fr.locals.get(&d.outs[0].0).cloned().unwrap_or(Value::Int(0))
        } else {
            Value::array(d.outs.iter().map(|(o, _)| fr.locals.get(o).cloned().unwrap_or(Value::Int(0))).collect())
        };
        for (i, p) in d.params.iter().enumerate() {
            if p.is_ref && i < args.len() {
                if let Some(v) = fr.locals.get(&p.name) {
                    self.assign(&args[i], v.clone())?;
                }
            }
        }
        Ok(ret)
    }

    // ---------- statements ----------
    fn tick(&mut self) -> R<()> {
        self.steps += 1;
        if self.steps & 0xFFF == 0 {
            self.mem_check(0)?;
        }
        if self.steps & 0xFFF == 0 && self.opts.watchdog {
            let el = self.last_vsync.elapsed();
            if el.as_secs() >= 5 {
                return Err(Box::new(RtErr { code: 0, msg: "VSYNC に到達しないまま5秒たったので強制停止しました".into(), line: 0, halt: false, fatal: true }));
            }
            if el.as_millis() >= 100 && !self.slow_warned {
                self.slow_warned = true;
                eprintln!("警告: 1フレームの処理が100msを超えました");
            }
        }
        Ok(())
    }

    pub fn exec_body(&mut self, stmts: &[Stmt]) -> R<Flow> {
        match self.exec_block(stmts)? {
            Flow::Goto(l) | Flow::Gosub(l) => rt(E_ARG, format!("ラベル @{} が見つかりません(同じ関数の中で閉じてください)", l)),
            f => Ok(f),
        }
    }

    pub fn exec_block(&mut self, stmts: &[Stmt]) -> R<Flow> {
        let mut pc = 0usize;
        let mut stack: Vec<usize> = Vec::new();
        while pc < stmts.len() {
            match self.exec(&stmts[pc])? {
                Flow::Normal => pc += 1,
                Flow::Goto(l) => match find_label(stmts, &l) {
                    Some(i) => pc = i,
                    None => return Ok(Flow::Goto(l)),
                },
                Flow::Gosub(l) => match find_label(stmts, &l) {
                    Some(i) => {
                        stack.push(pc + 1);
                        pc = i;
                    }
                    None => return Ok(Flow::Gosub(l)),
                },
                Flow::Return(None) if !stack.is_empty() => pc = stack.pop().unwrap(),
                f => return Ok(f),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec(&mut self, s: &Stmt) -> R<Flow> {
        self.tick()?;
        match self.exec_inner(s) {
            Ok(f) => Ok(f),
            Err(mut e) => {
                if e.line == 0 {
                    e.line = s.line;
                }
                Err(e)
            }
        }
    }

    fn exec_inner(&mut self, s: &Stmt) -> R<Flow> {
        match &s.kind {
            StmtKind::Var(decls) => {
                for d in decls {
                    let v = match (&d.init, &d.ty) {
                        (Some(e), _) => {
                            let v = self.eval(e)?;
                            coerce(&d.name, v)?
                        }
                        (None, Some(t)) => self.default_typed(t)?,
                        (None, None) => default_for(&d.name),
                    };
                    self.declare(&d.name, v);
                }
                Ok(Flow::Normal)
            }
            StmtKind::Dim(decls) => {
                for d in decls {
                    let v = self.exec_dim(d)?;
                    self.declare(&d.name, v);
                }
                Ok(Flow::Normal)
            }
            StmtKind::Assign(t, op, e) => {
                let rhs = self.eval(e)?;
                let v = match op {
                    None => rhs,
                    Some(o) => {
                        let cur = self.eval(t)?;
                        arith(*o, &cur, &rhs)?
                    }
                };
                self.assign(t, v)?;
                Ok(Flow::Normal)
            }
            StmtKind::Call { name, args, out } => {
                self.exec_call(name, args, out)?;
                Ok(Flow::Normal)
            }
            StmtKind::Print(es, seps) => {
                let mut line = String::new();
                for (i, e) in es.iter().enumerate() {
                    let v = self.eval(e)?;
                    line.push_str(&v.to_display());
                    if let Some(sep) = seps.get(i) {
                        if *sep == ',' {
                            line.push('\t');
                        }
                    }
                }
                let trailing = es.len() > 0 && seps.len() == es.len() && seps[es.len() - 1] == ';';
                if !trailing {
                    line.push('\n');
                }
                let _ = self.out.write_all(line.as_bytes());
                Ok(Flow::Normal)
            }
            StmtKind::If(clauses, els) => {
                for (c, body) in clauses {
                    if self.eval_cond(c)? {
                        return self.exec_block(body);
                    }
                }
                match els {
                    Some(b) => self.exec_block(b),
                    None => Ok(Flow::Normal),
                }
            }
            StmtKind::For { var, from, to, step, body } => {
                let f = self.eval(from)?;
                let t = self.eval(to)?;
                let st = match step {
                    Some(e) => self.eval(e)?,
                    None => Value::Int(1),
                };
                if let (Value::Int(f), Value::Int(t), Value::Int(st)) = (&f, &t, &st) {
                    let (mut i, t, st) = (*f, *t, *st);
                    if st == 0 {
                        return rt(E_ARG, "STEP に 0 は指定できません");
                    }
                    while (st > 0 && i <= t) || (st < 0 && i >= t) {
                        let v = coerce(var, Value::Int(i))?;
                        self.declare(var, v);
                        loop_flow!(self, body);
                        i = i.wrapping_add(st);
                    }
                } else {
                    let (mut i, t, st) = (as_f64(&f)?, as_f64(&t)?, as_f64(&st)?);
                    if st == 0.0 {
                        return rt(E_ARG, "STEP に 0 は指定できません");
                    }
                    while (st > 0.0 && i <= t) || (st < 0.0 && i >= t) {
                        let v = coerce(var, Value::Real(i))?;
                        self.declare(var, v);
                        loop_flow!(self, body);
                        i += st;
                    }
                }
                Ok(Flow::Normal)
            }
            StmtKind::ForIn { var, iter, body } => {
                let it = self.eval(iter)?;
                match it {
                    Value::Array(rc) => {
                        let mut i = 0usize;
                        loop {
                            let v = {
                                let a = rc.borrow();
                                if i >= a.len() {
                                    break;
                                }
                                a[i].clone()
                            };
                            self.declare(var, v);
                            loop_flow!(self, body);
                            i += 1;
                        }
                    }
                    Value::Dict(rc) => {
                        let keys = rc.borrow().keys();
                        for k in keys {
                            self.declare(var, Value::str(&k));
                            loop_flow!(self, body);
                        }
                    }
                    Value::Str(s) => {
                        for c in s.chars() {
                            self.declare(var, Value::str(&c.to_string()));
                            loop_flow!(self, body);
                        }
                    }
                    v => return rt(E_TYPE, format!("FOR IN には配列・辞書・文字列が必要です({})", v.type_name())),
                }
                Ok(Flow::Normal)
            }
            StmtKind::While(c, body) => {
                while self.eval_cond(c)? {
                    loop_flow!(self, body);
                }
                Ok(Flow::Normal)
            }
            StmtKind::Repeat(body, c) => {
                loop {
                    loop_flow!(self, body);
                    if self.eval_cond(c)? {
                        break;
                    }
                }
                Ok(Flow::Normal)
            }
            StmtKind::Case(subj, whens, other) => {
                let sv = self.eval(subj)?;
                for (vals, body) in whens {
                    for ve in vals {
                        let v = self.eval(ve)?;
                        if values_equal(&sv, &v)? {
                            return self.exec_block(body);
                        }
                    }
                }
                match other {
                    Some(b) => self.exec_block(b),
                    None => Ok(Flow::Normal),
                }
            }
            StmtKind::Break => Ok(Flow::Break),
            StmtKind::Continue => Ok(Flow::Continue),
            StmtKind::Goto(l) => Ok(Flow::Goto(l.clone())),
            StmtKind::Gosub(l) => Ok(Flow::Gosub(l.clone())),
            StmtKind::Return(e) => match e {
                Some(e) => Ok(Flow::Return(Some(self.eval(e)?))),
                None => Ok(Flow::Return(None)),
            },
            StmtKind::Label(_) => Ok(Flow::Normal),
            StmtKind::Global(names) => {
                let (_, m) = self.scope_flags("");
                for n in names {
                    if !self.modules[m].globals.contains_key(n) {
                        if self.modules[m].strict {
                            return rt(E_ARG, format!("グローバル変数 {} は宣言されていません(OPTION STRICT)", n));
                        }
                        self.modules[m].globals.insert(n.clone(), default_for(n));
                    }
                    self.frames.last_mut().unwrap().gdecl.insert(n.clone());
                }
                Ok(Flow::Normal)
            }
            StmtKind::Try { body, vars, handler } => {
                let depth = self.frames.len();
                match self.exec_block(body) {
                    Ok(f) => Ok(f),
                    Err(e) if e.halt || e.fatal => Err(e),
                    Err(e) => {
                        self.frames.truncate(depth);
                        if let Some(t) = vars.get(0) {
                            self.assign_decl(t, Value::str(&e.msg))?;
                        }
                        if let Some(t) = vars.get(1) {
                            self.assign_decl(t, Value::Int(e.code))?;
                        }
                        self.exec_block(handler)
                    }
                }
            }
            StmtKind::Throw(c, m) => {
                let code = as_i64(&self.eval(c)?)?;
                let msg = match m {
                    Some(e) => match self.eval(e)? {
                        Value::Str(s) => s.to_string(),
                        v => v.to_display(),
                    },
                    None => "ユーザー定義エラー".to_string(),
                };
                rt(code, msg)
            }
            StmtKind::On { event, id, target } => {
                let m = self.cur_module();
                let ui_event = matches!(event.as_str(), "CLICK" | "CHANGE" | "SUBMIT");
                if !ui_event && !matches!(event.as_str(), "PAUSE" | "RESUME" | "BACK") {
                    return rt(E_ARG, format!("ON {} は未対応のイベントです", event));
                }
                let wid = if ui_event {
                    match id {
                        Some(e) => Some(to_index(&self.eval(e)?)?),
                        None => return rt(E_ARG, format!("ON {} には部品の id が必要です", event)),
                    }
                } else {
                    None
                };
                match target {
                    None => {
                        match wid {
                            Some(w) => self.ui_handlers.remove(&(event.clone(), w)),
                            None => self.handlers.remove(event),
                        };
                    }
                    Some(name) => {
                        let f = match self.find_func(m, name) {
                            Some(f) => f,
                            None => return rt(E_ARG, format!("ON {} CALL {}: 関数 {} が定義されていません", event, name, name)),
                        };
                        let max = if ui_event { 1 } else { 0 };
                        if f.def.params.len() > max {
                            return rt(E_ARG, format!("ON {} CALL {}: コールバックの引数は{}個までです({})", event, name, max, if ui_event { "部品の id を受け取れます" } else { "引数なし" }));
                        }
                        match wid {
                            Some(w) => {
                                self.ui_handlers.insert((event.clone(), w), (m, name.clone()));
                            }
                            None => {
                                self.handlers.insert(event.clone(), (m, name.clone()));
                            }
                        }
                    }
                }
                Ok(Flow::Normal)
            }
            StmtKind::OptionStrict | StmtKind::Use { .. } | StmtKind::Const { .. } | StmtKind::Def(_) | StmtKind::Struct(_) => Ok(Flow::Normal),
        }
    }

    fn exec_dim(&mut self, d: &DimDecl) -> R<Value> {
        if d.is_dict {
            if let Some(e) = &d.init {
                return match self.eval(e)? {
                    v @ Value::Dict(_) => Ok(v),
                    v => rt(E_TYPE, format!("辞書の初期値に{}は使えません", v.type_name())),
                };
            }
            return Ok(Value::dict(OMap::new()));
        }
        if let Some(e) = &d.init {
            return match self.eval(e)? {
                v @ Value::Array(_) => Ok(v),
                v => rt(E_TYPE, format!("配列の初期値に{}は使えません", v.type_name())),
            };
        }
        let mut dims = Vec::new();
        let mut total: usize = 1;
        for e in &d.dims {
            let n = to_index(&self.eval(e)?)?;
            if n < 0 {
                return rt(E_ARG, "配列の要素数に負の値は使えません");
            }
            total = total.saturating_mul(n as usize);
            if total > MAX_ARRAY {
                return rt(E_MEMORY, "配列の要素数が上限(10,000,000)を超えます");
            }
            dims.push(n as usize);
        }
        self.mem_check(total.saturating_mul(std::mem::size_of::<Value>()))?;
        let template = match &d.ty {
            Some(t) => self.default_typed(t)?,
            None => default_for(&d.name),
        };
        Ok(build_array(&dims, &template))
    }

    fn exec_call(&mut self, name: &str, args: &[Expr], out: &[Expr]) -> R<()> {
        let m = self.cur_module();
        if let Some(f) = self.find_func(m, name) {
            let r = self.call_user(&f, args)?;
            if !out.is_empty() {
                self.distribute(&r, f.def.outs.len(), out)?;
            }
            return Ok(());
        }
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            vals.push(self.eval(a)?);
        }
        let r = if name == "PREF" && vals.len() == 2 {
            self.pref_set(&vals)?;
            Some(Value::Int(0))
        } else {
            self.builtin(name, vals, true)?
        };
        match r {
            Some(v) => {
                if !out.is_empty() {
                    match &v {
                        Value::Array(a) => {
                            let n = a.borrow().len();
                            self.distribute(&v, n, out)?;
                        }
                        _ => return rt(E_ARG, format!("{} は OUT を受け取れません", name)),
                    }
                }
                Ok(())
            }
            None => rt(E_ARG, format!("命令 {} が定義されていません", name)),
        }
    }

    fn distribute(&mut self, r: &Value, n: usize, out: &[Expr]) -> R<()> {
        if out.len() != n {
            return rt(E_ARG, format!("OUT の数が合いません(必要 {} / 指定 {})", n, out.len()));
        }
        if n == 1 {
            return self.assign(&out[0], r.clone());
        }
        if let Value::Array(a) = r {
            let items: Vec<Value> = a.borrow().clone();
            for (t, v) in out.iter().zip(items) {
                self.assign(t, v)?;
            }
        }
        Ok(())
    }

    /// Raise #E_MEMORY if `extra` more bytes would exceed the heap limit.
    pub fn mem_check(&self, extra: usize) -> R<()> {
        if crate::alloc::used().saturating_add(extra) > self.opts.memory_limit {
            return rt(E_MEMORY, "メモリ不足です(上限 128MB)");
        }
        Ok(())
    }

    /// Apply scripted input events due at the current frame. Called once before the program
    /// starts and after every VSYNC.
    pub fn apply_script(&mut self) -> R<()> {
        use crate::script::Cmd;
        while self.script_pos < self.script.len() && self.script[self.script_pos].0 <= self.frame_count {
            let cmd = self.script[self.script_pos].1.clone();
            self.script_pos += 1;
            match cmd {
                Cmd::Down(i, x, y) => self.route_touch(crate::host::TouchKind::Down, i, x, y),
                Cmd::Move(i, x, y) => self.route_touch(crate::host::TouchKind::Move, i, x, y),
                Cmd::Up(i) => {
                    let (x, y) = self.input.last[i];
                    self.route_touch(crate::host::TouchKind::Up, i, x, y)
                }
                Cmd::Key(k) => self.route_key(k),
                Cmd::Accel(x, y, z) => self.input.accel = (x, y, z),
                Cmd::Pause => self.fire_event("PAUSE")?,
                Cmd::Resume => self.fire_event("RESUME")?,
                Cmd::Back => self.fire_event("BACK")?,
            }
        }
        Ok(())
    }

    /// Send a touch to the UI first; what the UI does not take reaches the program's TOUCH.
    pub fn route_touch(&mut self, kind: crate::host::TouchKind, id: usize, x: f64, y: f64) {
        use crate::host::TouchKind;
        let (w, h) = (self.fb.w, self.fb.h);
        if id < 10 {
            self.input.last[id] = (x, y);
        }
        let consumed = self.ui.touch(&kind, id, x, y, w, h);
        self.flush_ui_requests();
        if consumed || id >= 10 {
            return;
        }
        let t = &mut self.input.touch[id];
        match kind {
            TouchKind::Down => {
                t.active = true;
                t.down = true;
                t.x = x;
                t.y = y;
            }
            TouchKind::Move => {
                t.x = x;
                t.y = y;
            }
            TouchKind::Up => {
                if t.active {
                    t.active = false;
                    t.up = true;
                }
            }
        }
    }

    /// Keyboard text: the focused input box (or an open dialog) takes it, otherwise KEYBOARD() returns it.
    pub fn route_key(&mut self, k: String) {
        if !self.ui.key(&k) {
            self.input.key = k;
        }
        self.flush_ui_requests();
    }

    /// Tell the host to show / hide its on-screen keyboard after a focus change.
    pub fn flush_ui_requests(&mut self) {
        if let Some(show) = self.ui.keyboard_request.take() {
            if let Some(h) = self.host.as_mut() {
                h.command("UIFOCUS", &[if show { "1".to_string() } else { "0".to_string() }]);
            }
        }
    }

    /// The program's frame with the UI drawn on top (what the player sees).
    pub fn composed_frame(&self) -> crate::gfx::Framebuffer {
        let mut f = crate::gfx::Framebuffer { w: self.fb.w, h: self.fb.h, px: self.fb.px.clone(), color: self.fb.color };
        self.ui.draw(&mut f);
        f
    }

    /// Apply input delivered by a host (see host.rs).
    pub fn apply_host_events(&mut self, evs: Vec<crate::host::HostEvent>) -> R<()> {
        use crate::host::HostEvent as H;
        for ev in evs {
            match ev {
                H::Touch { kind, id, x, y } if id < 10 => self.route_touch(kind, id, x, y),
                H::Touch { .. } => {}
                H::Pause => self.fire_event("PAUSE")?,
                H::Resume => self.fire_event("RESUME")?,
                H::Back => self.fire_event("BACK")?,
                H::Key(k) => self.route_key(k),
                H::Accel(x, y, z) => self.input.accel = (x, y, z),
                H::Stop => return Err(Box::new(RtErr { code: 0, msg: "stop".into(), line: 0, halt: true, fatal: false })),
            }
        }
        Ok(())
    }

    /// Forward a sound / UI command to the host (no-op without one).
    pub fn host_command(&mut self, name: &str, args: &[Value]) {
        if let Some(h) = self.host.as_mut() {
            let a: Vec<String> = args.iter().map(|v| v.to_display()).collect();
            h.command(name, &a);
        }
    }

    /// Run a callback (an `ON ... CALL` handler). Callbacks run synchronously inside VSYNC and must not call VSYNC.
    pub fn run_callback(&mut self, f: &Rc<Func>, args: &[Expr]) -> R<Value> {
        let was = self.in_callback;
        self.in_callback = true;
        let r = self.call_user(f, args);
        self.in_callback = was;
        r
    }

    /// Deliver the UI events (button clicks, text changes, Enter) produced since the last VSYNC to their handlers.
    pub fn dispatch_ui_events(&mut self) -> R<()> {
        let events: Vec<(&'static str, i64)> = std::mem::take(&mut self.ui.events);
        for (ev, id) in events {
            if let Some((m, name)) = self.ui_handlers.get(&(ev.to_string(), id)).cloned() {
                if let Some(f) = self.find_func(m, &name) {
                    let args: Vec<Expr> = if f.def.params.is_empty() { vec![] } else { vec![Expr::Int(id)] };
                    self.run_callback(&f, &args)?;
                }
            }
        }
        Ok(())
    }

    /// Lifecycle events (spec ch.11). Unconsumed BACK ends the app (Android behaviour).
    pub fn fire_event(&mut self, ev: &str) -> R<()> {
        let h = self.handlers.get(ev).cloned();
        let started = Instant::now();
        let mut consumed = false;
        if let Some((m, name)) = h {
            if let Some(f) = self.find_func(m, &name) {
                let v = self.run_callback(&f, &[])?;
                consumed = matches!(v, Value::Int(i) if i != 0) || matches!(v, Value::Real(r) if r != 0.0);
            }
        }
        if ev == "PAUSE" && started.elapsed().as_secs() >= 1 {
            eprintln!("警告: ON PAUSE の処理は1秒以内に終えてください");
        }
        if ev == "BACK" && !consumed {
            if let Some(h) = self.host.as_mut() {
                h.back_unconsumed();
            }
            return Err(Box::new(RtErr { code: 0, msg: "back".into(), line: 0, halt: true, fatal: false }));
        }
        Ok(())
    }

    /// `--warn-cycles`: warn once when arrays/dicts reference each other in a cycle.
    pub fn check_cycles(&mut self) {
        if !self.opts.warn_cycles || self.cycle_warned {
            return;
        }
        let mut roots: Vec<&Value> = Vec::new();
        for m in &self.modules {
            roots.extend(m.globals.values());
        }
        for f in &self.frames {
            roots.extend(f.locals.values());
        }
        if crate::cycles::has_cycle(&roots) {
            self.cycle_warned = true;
            eprintln!("警告: 配列・辞書の循環参照を検出しました(v1 では解放されません。v1.1 でサイクル回収を追加予定)");
        }
    }

    pub fn next_rand(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn build_array(dims: &[usize], template: &Value) -> Value {
    if dims.is_empty() {
        return Value::array(Vec::new());
    }
    if dims.len() == 1 {
        return Value::array((0..dims[0]).map(|_| template.clone()).collect());
    }
    Value::array((0..dims[0]).map(|_| build_array(&dims[1..], template)).collect())
}

pub fn builtin_const(name: &str) -> Option<Value> {
    let i = |v: i64| Some(Value::Int(v));
    let c = |v: u32| Some(Value::Int(v as i64));
    match name {
        "E_RANGE" => i(E_RANGE),
        "E_TYPE" => i(E_TYPE),
        "E_DIV0" => i(E_DIV0),
        "E_KEY" => i(E_KEY),
        "E_IO" => i(E_IO),
        "E_ARG" => i(E_ARG),
        "E_STACK" => i(E_STACK),
        "E_MEMORY" => i(E_MEMORY),
        "BLACK" => c(0xFF00_0000),
        "WHITE" => c(0xFFFF_FFFF),
        "RED" => c(0xFFFF_0000),
        "GREEN" => c(0xFF00_FF00),
        "BLUE" => c(0xFF00_00FF),
        "YELLOW" => c(0xFFFF_FF00),
        "CYAN" => c(0xFF00_FFFF),
        "MAGENTA" => c(0xFFFF_00FF),
        "GRAY" => c(0xFF80_8080),
        "ORANGE" => c(0xFFFF_A500),
        "PI" => Some(Value::Real(std::f64::consts::PI)),
        _ => None,
    }
}

// keep RefCell import used in other modules
pub type SharedArr = Rc<RefCell<Vec<Value>>>;

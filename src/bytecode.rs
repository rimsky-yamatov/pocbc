//! Binary `.pbc` format (spec ch.14): header, constant pool, function table, code, debug info.
//!
//! Layout (little endian):
//!   "PBC1" | u16 version | u16 flags
//!   constant pool : varint count, then (varint len, UTF-8 bytes)*
//!   metadata      : varint const index (app info text)
//!   module table  : varint count, then (path const idx, varint code length)*
//!   function table: per module: varint count, then (name const idx, top-level statement index)*
//!   code          : per module a preorder-encoded statement stream (tags + varint operands)
//!   debug info    : per module: varint count, then delta-coded source line numbers (one per statement)
//! Strings, names and numbers are never embedded in the code stream directly: names and string
//! literals are constant pool indices, integers are zig-zag varints, reals are raw f64 bits.
use crate::ast::*;
use std::collections::HashMap;

pub const MAGIC: &[u8; 4] = b"PBC1";
pub const VERSION: u16 = 3;

// ---------- writer ----------
struct W {
    consts: Vec<String>,
    map: HashMap<String, usize>,
    code: Vec<u8>,
    lines: Vec<u32>,
}

fn put_var(b: &mut Vec<u8>, mut v: u64) {
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            b.push(byte);
            break;
        }
        b.push(byte | 0x80);
    }
}

fn zig(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}
fn unzig(v: u64) -> i64 {
    ((v >> 1) as i64) ^ -((v & 1) as i64)
}

const BINOPS: [BinOp; 17] = [
    BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div, BinOp::IDiv, BinOp::Mod, BinOp::Shl, BinOp::Shr,
    BinOp::Eq, BinOp::Ne, BinOp::Lt, BinOp::Gt, BinOp::Le, BinOp::Ge, BinOp::And, BinOp::Xor, BinOp::Or,
];

impl W {
    fn k(&mut self, s: &str) -> u64 {
        if let Some(&i) = self.map.get(s) {
            return i as u64;
        }
        let i = self.consts.len();
        self.consts.push(s.to_string());
        self.map.insert(s.to_string(), i);
        i as u64
    }
    fn v(&mut self, n: u64) {
        put_var(&mut self.code, n);
    }
    fn tag(&mut self, t: u8) {
        self.code.push(t);
    }
    fn s(&mut self, s: &str) {
        let i = self.k(s);
        self.v(i);
    }
    fn opt_s(&mut self, s: &Option<String>) {
        match s {
            Some(s) => {
                self.tag(1);
                self.s(s);
            }
            None => self.tag(0),
        }
    }
    fn opt_e(&mut self, e: &Option<Expr>) {
        match e {
            Some(e) => {
                self.tag(1);
                self.expr(e);
            }
            None => self.tag(0),
        }
    }
    fn exprs(&mut self, es: &[Expr]) {
        self.v(es.len() as u64);
        for e in es {
            self.expr(e);
        }
    }
    fn block(&mut self, b: &[Stmt]) {
        self.v(b.len() as u64);
        for s in b {
            self.stmt(s);
        }
    }
    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Int(i) => {
                self.tag(0);
                self.v(zig(*i));
            }
            Expr::Real(r) => {
                self.tag(1);
                self.code.extend_from_slice(&r.to_bits().to_le_bytes());
            }
            Expr::Str(s) => {
                self.tag(2);
                self.s(s);
            }
            Expr::Var(n) => {
                self.tag(3);
                self.s(n);
            }
            Expr::Const(n) => {
                self.tag(4);
                self.s(n);
            }
            Expr::Index(b, ix) => {
                self.tag(5);
                self.expr(b);
                self.exprs(ix);
            }
            Expr::DictIdx(b, k) => {
                self.tag(6);
                self.expr(b);
                self.expr(k);
            }
            Expr::Field(b, f) => {
                self.tag(7);
                self.expr(b);
                self.s(f);
            }
            Expr::Call(n, a) => {
                self.tag(8);
                self.s(n);
                self.exprs(a);
            }
            Expr::Bin(op, a, b) => {
                self.tag(9);
                self.tag(BINOPS.iter().position(|o| o == op).unwrap() as u8);
                self.expr(a);
                self.expr(b);
            }
            Expr::Un(op, a) => {
                self.tag(10);
                self.tag(if *op == UnOp::Neg { 0 } else { 1 });
                self.expr(a);
            }
            Expr::ArrLit(a) => {
                self.tag(11);
                self.exprs(a);
            }
            Expr::DictLit(items) => {
                self.tag(12);
                self.v(items.len() as u64);
                for (k, v) in items {
                    self.expr(k);
                    self.expr(v);
                }
            }
        }
    }
    fn func(&mut self, d: &FuncDef) {
        self.s(&d.name);
        self.v(d.params.len() as u64);
        for p in &d.params {
            self.s(&p.name);
            self.opt_s(&p.ty);
            self.tag(p.is_ref as u8);
            self.tag(match p.kind {
                PKind::Scalar => 0,
                PKind::Array => 1,
                PKind::Dict => 2,
            });
            self.opt_e(&p.default);
        }
        self.v(d.outs.len() as u64);
        for (n, t) in &d.outs {
            self.s(n);
            self.opt_s(t);
        }
        self.block(&d.body);
        self.tag(d.common as u8);
    }
    fn stmt(&mut self, st: &Stmt) {
        self.lines.push(st.line);
        match &st.kind {
            StmtKind::Var(ds) => {
                self.tag(0);
                self.v(ds.len() as u64);
                for d in ds {
                    self.s(&d.name);
                    self.opt_s(&d.ty);
                    self.opt_e(&d.init);
                }
            }
            StmtKind::Dim(ds) => {
                self.tag(1);
                self.v(ds.len() as u64);
                for d in ds {
                    self.s(&d.name);
                    self.exprs(&d.dims);
                    self.tag(d.is_dict as u8);
                    self.opt_s(&d.ty);
                    self.opt_e(&d.init);
                }
            }
            StmtKind::Assign(t, op, e) => {
                self.tag(2);
                self.expr(t);
                match op {
                    Some(o) => self.tag(1 + BINOPS.iter().position(|x| x == o).unwrap() as u8),
                    None => self.tag(0),
                }
                self.expr(e);
            }
            StmtKind::Call { name, args, out } => {
                self.tag(3);
                self.s(name);
                self.exprs(args);
                self.exprs(out);
            }
            StmtKind::Print(es, seps) => {
                self.tag(4);
                self.exprs(es);
                self.v(seps.len() as u64);
                for c in seps {
                    self.tag(*c as u8);
                }
            }
            StmtKind::If(cl, els) => {
                self.tag(5);
                self.v(cl.len() as u64);
                for (c, b) in cl {
                    self.expr(c);
                    self.block(b);
                }
                match els {
                    Some(b) => {
                        self.tag(1);
                        self.block(b);
                    }
                    None => self.tag(0),
                }
            }
            StmtKind::For { var, from, to, step, body } => {
                self.tag(6);
                self.s(var);
                self.expr(from);
                self.expr(to);
                self.opt_e(step);
                self.block(body);
            }
            StmtKind::ForIn { var, iter, body } => {
                self.tag(7);
                self.s(var);
                self.expr(iter);
                self.block(body);
            }
            StmtKind::While(c, b) => {
                self.tag(8);
                self.expr(c);
                self.block(b);
            }
            StmtKind::Repeat(b, c) => {
                self.tag(9);
                self.block(b);
                self.expr(c);
            }
            StmtKind::Case(subj, whens, other) => {
                self.tag(10);
                self.expr(subj);
                self.v(whens.len() as u64);
                for (vs, b) in whens {
                    self.exprs(vs);
                    self.block(b);
                }
                match other {
                    Some(b) => {
                        self.tag(1);
                        self.block(b);
                    }
                    None => self.tag(0),
                }
            }
            StmtKind::Break => self.tag(11),
            StmtKind::Continue => self.tag(12),
            StmtKind::Goto(l) => {
                self.tag(13);
                self.s(l);
            }
            StmtKind::Gosub(l) => {
                self.tag(14);
                self.s(l);
            }
            StmtKind::Return(e) => {
                self.tag(15);
                self.opt_e(e);
            }
            StmtKind::Label(l) => {
                self.tag(16);
                self.s(l);
            }
            StmtKind::Global(ns) => {
                self.tag(17);
                self.v(ns.len() as u64);
                for n in ns {
                    self.s(n);
                }
            }
            StmtKind::Try { body, vars, handler } => {
                self.tag(18);
                self.block(body);
                self.exprs(vars);
                self.block(handler);
            }
            StmtKind::Throw(c, m) => {
                self.tag(19);
                self.expr(c);
                self.opt_e(m);
            }
            StmtKind::On { event, id, target } => {
                self.tag(20);
                self.s(event);
                self.opt_e(id);
                self.opt_s(target);
            }
            StmtKind::OptionStrict => self.tag(21),
            StmtKind::Use { path, alias } => {
                self.tag(22);
                self.s(path);
                self.opt_s(alias);
            }
            StmtKind::Const { name, value, common } => {
                self.tag(23);
                self.s(name);
                self.expr(value);
                self.tag(*common as u8);
            }
            StmtKind::Def(d) => {
                self.tag(24);
                self.func(d);
            }
            StmtKind::Struct(sd) => {
                self.tag(25);
                self.s(&sd.name);
                self.v(sd.fields.len() as u64);
                for (n, k) in &sd.fields {
                    self.s(n);
                    match k {
                        FKind::Scalar => self.tag(0),
                        FKind::Array => self.tag(1),
                        FKind::Dict => self.tag(2),
                        FKind::Typed(t) => {
                            self.tag(3);
                            self.s(t);
                        }
                    }
                }
                self.tag(sd.common as u8);
            }
        }
    }
}

/// Encode modules (entry first) into a `.pbc` image.
pub fn encode(modules: &[(String, Vec<Stmt>)], meta: &str) -> Vec<u8> {
    let mut w = W { consts: Vec::new(), map: HashMap::new(), code: Vec::new(), lines: Vec::new() };
    let meta_idx = w.k(meta);
    struct M {
        path: u64,
        code: Vec<u8>,
        lines: Vec<u32>,
        funcs: Vec<(u64, u64)>,
    }
    let mut ms = Vec::new();
    for (path, stmts) in modules {
        let path_idx = w.k(path);
        w.code.clear();
        w.lines.clear();
        let mut funcs = Vec::new();
        w.v(stmts.len() as u64);
        for (i, s) in stmts.iter().enumerate() {
            if let StmtKind::Def(d) = &s.kind {
                let n = w.k(&d.name);
                funcs.push((n, i as u64));
            }
            w.stmt(s);
        }
        ms.push(M { path: path_idx, code: std::mem::take(&mut w.code), lines: std::mem::take(&mut w.lines), funcs });
    }
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    put_var(&mut out, w.consts.len() as u64);
    for c in &w.consts {
        put_var(&mut out, c.len() as u64);
        out.extend_from_slice(c.as_bytes());
    }
    put_var(&mut out, meta_idx);
    put_var(&mut out, ms.len() as u64);
    for m in &ms {
        put_var(&mut out, m.path);
        put_var(&mut out, m.code.len() as u64);
    }
    for m in &ms {
        put_var(&mut out, m.funcs.len() as u64);
        for (n, i) in &m.funcs {
            put_var(&mut out, *n);
            put_var(&mut out, *i);
        }
    }
    for m in &ms {
        out.extend_from_slice(&m.code);
    }
    for m in &ms {
        put_var(&mut out, m.lines.len() as u64);
        let mut prev = 0i64;
        for &l in &m.lines {
            put_var(&mut out, zig(l as i64 - prev));
            prev = l as i64;
        }
    }
    out
}

// ---------- reader ----------
struct Rd<'a> {
    d: &'a [u8],
    p: usize,
    consts: Vec<String>,
    lines: Vec<u32>,
    lp: usize,
}

type DR<T> = Result<T, String>;

fn bad<T>(m: &str) -> DR<T> {
    Err(format!("壊れた .pbc です({})", m))
}

impl<'a> Rd<'a> {
    fn byte(&mut self) -> DR<u8> {
        match self.d.get(self.p) {
            Some(&b) => {
                self.p += 1;
                Ok(b)
            }
            None => bad("途中で終わっています"),
        }
    }
    fn var(&mut self) -> DR<u64> {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let b = self.byte()?;
            if shift >= 64 {
                return bad("数値が大きすぎます");
            }
            v |= ((b & 0x7F) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
        }
    }
    fn len(&mut self) -> DR<usize> {
        let n = self.var()? as usize;
        if n > self.d.len() * 8 + 1024 {
            return bad("要素数が不正です");
        }
        Ok(n)
    }
    fn s(&mut self) -> DR<String> {
        let i = self.var()? as usize;
        match self.consts.get(i) {
            Some(s) => Ok(s.clone()),
            None => bad("定数プールの範囲外です"),
        }
    }
    fn opt_s(&mut self) -> DR<Option<String>> {
        Ok(if self.byte()? == 1 { Some(self.s()?) } else { None })
    }
    fn opt_e(&mut self) -> DR<Option<Expr>> {
        Ok(if self.byte()? == 1 { Some(self.expr()?) } else { None })
    }
    fn exprs(&mut self) -> DR<Vec<Expr>> {
        let n = self.len()?;
        (0..n).map(|_| self.expr()).collect()
    }
    fn block(&mut self) -> DR<Vec<Stmt>> {
        let n = self.len()?;
        (0..n).map(|_| self.stmt()).collect()
    }
    fn bx(&mut self) -> DR<Box<Expr>> {
        Ok(Box::new(self.expr()?))
    }
    fn expr(&mut self) -> DR<Expr> {
        Ok(match self.byte()? {
            0 => Expr::Int(unzig(self.var()?)),
            1 => {
                let mut b = [0u8; 8];
                for x in b.iter_mut() {
                    *x = self.byte()?;
                }
                Expr::Real(f64::from_bits(u64::from_le_bytes(b)))
            }
            2 => Expr::Str(self.s()?),
            3 => Expr::Var(self.s()?),
            4 => Expr::Const(self.s()?),
            5 => Expr::Index(self.bx()?, self.exprs()?),
            6 => Expr::DictIdx(self.bx()?, self.bx()?),
            7 => Expr::Field(self.bx()?, self.s()?),
            8 => Expr::Call(self.s()?, self.exprs()?),
            9 => {
                let op = *BINOPS.get(self.byte()? as usize).ok_or("演算子が不正です")?;
                Expr::Bin(op, self.bx()?, self.bx()?)
            }
            10 => {
                let op = if self.byte()? == 0 { UnOp::Neg } else { UnOp::Not };
                Expr::Un(op, self.bx()?)
            }
            11 => Expr::ArrLit(self.exprs()?),
            12 => {
                let n = self.len()?;
                let mut v = Vec::new();
                for _ in 0..n {
                    v.push((self.expr()?, self.expr()?));
                }
                Expr::DictLit(v)
            }
            _ => return bad("式のタグが不正です"),
        })
    }
    fn func(&mut self) -> DR<FuncDef> {
        let name = self.s()?;
        let np = self.len()?;
        let mut params = Vec::new();
        for _ in 0..np {
            let pname = self.s()?;
            let ty = self.opt_s()?;
            let is_ref = self.byte()? == 1;
            let kind = match self.byte()? {
                0 => PKind::Scalar,
                1 => PKind::Array,
                2 => PKind::Dict,
                _ => return bad("引数の種類が不正です"),
            };
            let default = self.opt_e()?;
            params.push(Param { name: pname, ty, is_ref, kind, default });
        }
        let no = self.len()?;
        let mut outs = Vec::new();
        for _ in 0..no {
            outs.push((self.s()?, self.opt_s()?));
        }
        let body = self.block()?;
        let common = self.byte()? == 1;
        Ok(FuncDef { name, params, outs, body, common })
    }
    fn stmt(&mut self) -> DR<Stmt> {
        let line = *self.lines.get(self.lp).ok_or("デバッグ情報が足りません")?;
        self.lp += 1;
        let kind = match self.byte()? {
            0 => {
                let n = self.len()?;
                let mut v = Vec::new();
                for _ in 0..n {
                    v.push(VarDecl { name: self.s()?, ty: self.opt_s()?, init: self.opt_e()? });
                }
                StmtKind::Var(v)
            }
            1 => {
                let n = self.len()?;
                let mut v = Vec::new();
                for _ in 0..n {
                    v.push(DimDecl { name: self.s()?, dims: self.exprs()?, is_dict: self.byte()? == 1, ty: self.opt_s()?, init: self.opt_e()? });
                }
                StmtKind::Dim(v)
            }
            2 => {
                let t = self.expr()?;
                let op = match self.byte()? {
                    0 => None,
                    n => Some(*BINOPS.get(n as usize - 1).ok_or("演算子が不正です")?),
                };
                StmtKind::Assign(t, op, self.expr()?)
            }
            3 => StmtKind::Call { name: self.s()?, args: self.exprs()?, out: self.exprs()? },
            4 => {
                let es = self.exprs()?;
                let n = self.len()?;
                let mut seps = Vec::new();
                for _ in 0..n {
                    seps.push(self.byte()? as char);
                }
                StmtKind::Print(es, seps)
            }
            5 => {
                let n = self.len()?;
                let mut cl = Vec::new();
                for _ in 0..n {
                    cl.push((self.expr()?, self.block()?));
                }
                let els = if self.byte()? == 1 { Some(self.block()?) } else { None };
                StmtKind::If(cl, els)
            }
            6 => StmtKind::For { var: self.s()?, from: self.expr()?, to: self.expr()?, step: self.opt_e()?, body: self.block()? },
            7 => StmtKind::ForIn { var: self.s()?, iter: self.expr()?, body: self.block()? },
            8 => StmtKind::While(self.expr()?, self.block()?),
            9 => {
                let b = self.block()?;
                StmtKind::Repeat(b, self.expr()?)
            }
            10 => {
                let subj = self.expr()?;
                let n = self.len()?;
                let mut whens = Vec::new();
                for _ in 0..n {
                    whens.push((self.exprs()?, self.block()?));
                }
                let other = if self.byte()? == 1 { Some(self.block()?) } else { None };
                StmtKind::Case(subj, whens, other)
            }
            11 => StmtKind::Break,
            12 => StmtKind::Continue,
            13 => StmtKind::Goto(self.s()?),
            14 => StmtKind::Gosub(self.s()?),
            15 => StmtKind::Return(self.opt_e()?),
            16 => StmtKind::Label(self.s()?),
            17 => {
                let n = self.len()?;
                let mut v = Vec::new();
                for _ in 0..n {
                    v.push(self.s()?);
                }
                StmtKind::Global(v)
            }
            18 => {
                let body = self.block()?;
                let vars = self.exprs()?;
                StmtKind::Try { body, vars, handler: self.block()? }
            }
            19 => StmtKind::Throw(self.expr()?, self.opt_e()?),
            20 => StmtKind::On { event: self.s()?, id: self.opt_e()?, target: self.opt_s()? },
            21 => StmtKind::OptionStrict,
            22 => StmtKind::Use { path: self.s()?, alias: self.opt_s()? },
            23 => StmtKind::Const { name: self.s()?, value: self.expr()?, common: self.byte()? == 1 },
            24 => StmtKind::Def(self.func()?),
            25 => {
                let name = self.s()?;
                let n = self.len()?;
                let mut fields = Vec::new();
                for _ in 0..n {
                    let f = self.s()?;
                    let k = match self.byte()? {
                        0 => FKind::Scalar,
                        1 => FKind::Array,
                        2 => FKind::Dict,
                        3 => FKind::Typed(self.s()?),
                        _ => return bad("フィールドの種類が不正です"),
                    };
                    fields.push((f, k));
                }
                StmtKind::Struct(StructDef { name, fields, common: self.byte()? == 1 })
            }
            _ => return bad("文のタグが不正です"),
        };
        Ok(Stmt { line, kind })
    }
}

pub struct Image {
    pub version: u16,
    pub meta: String,
    pub modules: Vec<(String, Vec<Stmt>)>,
    pub functions: Vec<Vec<(String, u64)>>,
    pub code_sizes: Vec<usize>,
    pub n_consts: usize,
}

pub fn decode(data: &[u8]) -> DR<Image> {
    if data.len() < 8 || &data[..4] != MAGIC {
        return Err("PBC1 ではありません(マジックが一致しません)".into());
    }
    let version = u16::from_le_bytes([data[4], data[5]]);
    if version != VERSION {
        return Err(format!("未対応の .pbc バージョンです: {}(対応: {})", version, VERSION));
    }
    let mut r = Rd { d: data, p: 8, consts: Vec::new(), lines: Vec::new(), lp: 0 };
    let nc = r.len()?;
    for _ in 0..nc {
        let n = r.var()? as usize;
        if r.p + n > data.len() {
            return bad("定数プール");
        }
        let s = String::from_utf8(data[r.p..r.p + n].to_vec()).map_err(|_| "壊れた .pbc です(UTF-8)".to_string())?;
        r.p += n;
        r.consts.push(s);
    }
    let meta = r.s()?;
    let nm = r.len()?;
    let mut table = Vec::new();
    for _ in 0..nm {
        table.push((r.s()?, r.var()? as usize));
    }
    let mut functions = Vec::new();
    for _ in 0..nm {
        let n = r.len()?;
        let mut v = Vec::new();
        for _ in 0..n {
            v.push((r.s()?, r.var()?));
        }
        functions.push(v);
    }
    // locate code and debug sections
    let mut code_starts = Vec::new();
    let mut pos = r.p;
    for (_, len) in &table {
        code_starts.push(pos);
        pos += len;
        if pos > data.len() {
            return bad("コード領域");
        }
    }
    r.p = pos;
    let mut debug: Vec<Vec<u32>> = Vec::new();
    for _ in 0..nm {
        let n = r.len()?;
        let mut v = Vec::new();
        let mut prev = 0i64;
        for _ in 0..n {
            prev += unzig(r.var()?);
            v.push(prev as u32);
        }
        debug.push(v);
    }
    let mut modules = Vec::new();
    for (i, (path, len)) in table.iter().enumerate() {
        let mut cr = Rd { d: &data[..code_starts[i] + len], p: code_starts[i], consts: std::mem::take(&mut r.consts), lines: debug[i].clone(), lp: 0 };
        let n = cr.len()?;
        let stmts: Vec<Stmt> = (0..n).map(|_| cr.stmt()).collect::<DR<_>>()?;
        if cr.p != code_starts[i] + len {
            return bad("コード長が一致しません");
        }
        r.consts = std::mem::take(&mut cr.consts);
        modules.push((path.clone(), stmts));
    }
    Ok(Image { version, meta, modules, functions, code_sizes: table.iter().map(|t| t.1).collect(), n_consts: r.consts.len() })
}

/// Human-readable summary for `pocbc dump`.
pub fn dump(data: &[u8]) -> DR<String> {
    let im = decode(data)?;
    let mut s = format!("PBC1 version {}\n定数プール: {} 個\nメタ情報:\n", im.version, im.n_consts);
    for l in im.meta.lines() {
        s.push_str(&format!("  {}\n", l));
    }
    for (i, (path, stmts)) in im.modules.iter().enumerate() {
        s.push_str(&format!("モジュール {}{}: 文 {} 個 / コード {} バイト\n", path, if i == 0 { " (エントリ)" } else { "" }, stmts.len(), im.code_sizes[i]));
        for (name, idx) in &im.functions[i] {
            s.push_str(&format!("  DEF {} (文 #{}, 行 {})\n", name, idx, stmts[*idx as usize].line));
        }
    }
    Ok(s)
}

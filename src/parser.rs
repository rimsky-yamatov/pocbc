//! Recursive-descent parser for PocketBasic.
use crate::ast::*;
use crate::lexer::{lex, Tok, Token};

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
}

type PR<T> = Result<T, String>;

pub fn parse(src: &str) -> PR<Vec<Stmt>> {
    let toks = lex(src)?;
    let mut p = Parser { toks, pos: 0 };
    p.parse_program()
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos.min(self.toks.len() - 1)].tok
    }
    fn line(&self) -> u32 {
        self.toks[self.pos.min(self.toks.len() - 1)].line
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn err<T>(&self, msg: &str) -> PR<T> {
        Err(format!("{}: 構文エラー: {}", self.line(), msg))
    }
    fn is_op(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if o == s)
    }
    fn is_kw(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Ident(o) if o == s)
    }
    fn is_sep(&self) -> bool {
        matches!(self.peek(), Tok::Newline | Tok::Colon | Tok::Eof)
    }
    fn eat_op(&mut self, s: &str) -> bool {
        if self.is_op(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat_kw(&mut self, s: &str) -> bool {
        if self.is_kw(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect_op(&mut self, s: &str) -> PR<()> {
        if self.eat_op(s) {
            Ok(())
        } else {
            self.err(&format!("'{}' が必要です", s))
        }
    }
    fn expect_kw(&mut self, s: &str) -> PR<()> {
        if self.eat_kw(s) {
            Ok(())
        } else {
            self.err(&format!("{} が必要です", s))
        }
    }
    fn ident(&mut self) -> PR<String> {
        match self.next() {
            Tok::Ident(s) => Ok(s),
            _ => {
                self.pos -= 1;
                self.err("名前が必要です")
            }
        }
    }
    fn skip_seps(&mut self) {
        while matches!(self.peek(), Tok::Newline | Tok::Colon) {
            self.pos += 1;
        }
    }
    fn type_name(&mut self) -> PR<String> {
        let mut s = self.ident()?;
        while self.is_op(".") {
            self.pos += 1;
            s.push('.');
            s.push_str(&self.ident()?);
        }
        Ok(s)
    }

    fn parse_program(&mut self) -> PR<Vec<Stmt>> {
        let mut v = Vec::new();
        loop {
            self.skip_seps();
            if matches!(self.peek(), Tok::Eof) {
                break;
            }
            let s = self.parse_stmt()?;
            v.push(s);
            if !self.is_sep() {
                return self.err("文の終わりが必要です");
            }
        }
        Ok(v)
    }

    fn parse_block(&mut self, terms: &[&str]) -> PR<Vec<Stmt>> {
        let mut v = Vec::new();
        loop {
            self.skip_seps();
            match self.peek() {
                Tok::Eof => return self.err(&format!("{} が見つかりません", terms.join(" / "))),
                Tok::Ident(k) if terms.contains(&k.as_str()) => break,
                _ => {}
            }
            let s = self.parse_stmt()?;
            v.push(s);
            let at_term = matches!(self.peek(), Tok::Ident(k) if terms.contains(&k.as_str()));
            if !self.is_sep() && !at_term {
                return self.err("文の終わりが必要です");
            }
        }
        Ok(v)
    }

    fn parse_oneline(&mut self) -> PR<Vec<Stmt>> {
        let mut v = Vec::new();
        loop {
            v.push(self.parse_stmt()?);
            if matches!(self.peek(), Tok::Colon) {
                self.pos += 1;
                if matches!(self.peek(), Tok::Newline | Tok::Eof) || self.is_kw("ELSE") {
                    break;
                }
                continue;
            }
            break;
        }
        Ok(v)
    }

    fn parse_stmt(&mut self) -> PR<Stmt> {
        let line = self.line();
        let kind = self.parse_stmt_kind()?;
        Ok(Stmt { line, kind })
    }

    fn parse_stmt_kind(&mut self) -> PR<StmtKind> {
        match self.peek().clone() {
            Tok::Label(l) => {
                self.pos += 1;
                Ok(StmtKind::Label(l))
            }
            Tok::Ident(k) => match k.as_str() {
                "VAR" => self.parse_var(),
                "DIM" => self.parse_dim(),
                "IF" => self.parse_if(),
                "FOR" => self.parse_for(),
                "WHILE" => {
                    self.pos += 1;
                    let c = self.parse_expr()?;
                    let b = self.parse_block(&["WEND"])?;
                    self.pos += 1;
                    Ok(StmtKind::While(c, b))
                }
                "REPEAT" => {
                    self.pos += 1;
                    let b = self.parse_block(&["UNTIL"])?;
                    self.pos += 1;
                    let c = self.parse_expr()?;
                    Ok(StmtKind::Repeat(b, c))
                }
                "CASE" => self.parse_case(),
                "BREAK" => { self.pos += 1; Ok(StmtKind::Break) }
                "CONTINUE" => { self.pos += 1; Ok(StmtKind::Continue) }
                "GOTO" | "GOSUB" => {
                    self.pos += 1;
                    match self.next() {
                        Tok::Label(l) => Ok(if k == "GOTO" { StmtKind::Goto(l) } else { StmtKind::Gosub(l) }),
                        _ => { self.pos -= 1; self.err("ラベルが必要です") }
                    }
                }
                "RETURN" => {
                    self.pos += 1;
                    if self.is_sep() || self.is_kw("ELSE") {
                        Ok(StmtKind::Return(None))
                    } else {
                        Ok(StmtKind::Return(Some(self.parse_expr()?)))
                    }
                }
                "GLOBAL" => {
                    self.pos += 1;
                    let mut v = vec![self.ident()?];
                    while self.eat_op(",") {
                        v.push(self.ident()?);
                    }
                    Ok(StmtKind::Global(v))
                }
                "TRY" => {
                    self.pos += 1;
                    let body = self.parse_block(&["CATCH"])?;
                    self.pos += 1;
                    let mut vars = Vec::new();
                    if !self.is_sep() {
                        vars.push(self.parse_postfix()?);
                        while self.eat_op(",") {
                            vars.push(self.parse_postfix()?);
                        }
                    }
                    let handler = self.parse_block(&["ENDTRY"])?;
                    self.pos += 1;
                    Ok(StmtKind::Try { body, vars, handler })
                }
                "THROW" => {
                    self.pos += 1;
                    let c = self.parse_expr()?;
                    let m = if self.eat_op(",") { Some(self.parse_expr()?) } else { None };
                    Ok(StmtKind::Throw(c, m))
                }
                "ON" => {
                    self.pos += 1;
                    let event = self.ident()?;
                    let id = match event.as_str() {
                        "CLICK" | "CHANGE" | "SUBMIT" => {
                            if self.is_kw("CALL") || self.is_kw("OFF") || self.is_sep() {
                                return self.err(&format!("ON {} には部品の id が必要です(例: ON {} 1 CALL 関数名)", event, event));
                            }
                            Some(self.parse_expr()?)
                        }
                        "PAUSE" | "RESUME" | "BACK" => None,
                        _ => return self.err(&format!("ON {} は未対応のイベントです(PAUSE / RESUME / BACK / CLICK / CHANGE / SUBMIT)", event)),
                    };
                    if self.eat_kw("OFF") {
                        return Ok(StmtKind::On { event, id, target: None });
                    }
                    self.expect_kw("CALL")?;
                    let mut f = self.ident()?;
                    if self.is_op(".") {
                        self.pos += 1;
                        f.push('.');
                        f.push_str(&self.ident()?);
                    }
                    Ok(StmtKind::On { event, id, target: Some(f) })
                }
                "OPTION" => {
                    self.pos += 1;
                    self.expect_kw("STRICT")?;
                    Ok(StmtKind::OptionStrict)
                }
                "USE" => {
                    self.pos += 1;
                    let path = match self.next() {
                        Tok::Str(s) => s,
                        _ => { self.pos -= 1; return self.err("USE にはファイル名の文字列が必要です"); }
                    };
                    let alias = if self.eat_kw("AS") { Some(self.ident()?) } else { None };
                    Ok(StmtKind::Use { path, alias })
                }
                "CONST" => self.parse_const(false),
                "DEF" => self.parse_def(false),
                "STRUCT" => self.parse_struct(false),
                "COMMON" => {
                    self.pos += 1;
                    if self.is_kw("DEF") {
                        self.parse_def(true)
                    } else if self.is_kw("STRUCT") {
                        self.parse_struct(true)
                    } else if self.is_kw("CONST") {
                        self.parse_const(true)
                    } else {
                        self.err("COMMON の後には DEF / STRUCT / CONST が必要です")
                    }
                }
                "PRINT" => {
                    self.pos += 1;
                    let mut es = Vec::new();
                    let mut seps = Vec::new();
                    while !self.is_sep() && !self.is_kw("ELSE") {
                        es.push(self.parse_expr()?);
                        if self.eat_op(",") {
                            seps.push(',');
                        } else if self.eat_op(";") {
                            seps.push(';');
                        } else {
                            break;
                        }
                    }
                    Ok(StmtKind::Print(es, seps))
                }
                "END" | "ENDIF" | "ELSE" | "ELSEIF" | "NEXT" | "WEND" | "UNTIL" | "ENDCASE" | "ENDTRY" | "CATCH" | "ENDSTRUCT" | "WHEN" | "OTHERWISE" => {
                    self.err(&format!("対応する開始がない {} です", k))
                }
                _ => self.parse_expr_stmt(),
            },
            _ => self.parse_expr_stmt(),
        }
    }

    fn at_stmt_end(&self) -> bool {
        self.is_sep() || self.is_kw("ELSE") || self.is_kw("OUT")
    }

    fn parse_out_list(&mut self) -> PR<Vec<Expr>> {
        let mut out = Vec::new();
        if self.eat_kw("OUT") {
            out.push(self.parse_postfix()?);
            while self.eat_op(",") {
                out.push(self.parse_postfix()?);
            }
        }
        Ok(out)
    }

    fn parse_expr_stmt(&mut self) -> PR<StmtKind> {
        let start = self.pos;
        if !matches!(self.peek(), Tok::Ident(_)) {
            return self.err("文として解釈できません");
        }
        let e = self.parse_postfix()?;
        if self.is_op("=") {
            self.pos += 1;
            let rhs = self.parse_expr()?;
            return Ok(StmtKind::Assign(e, None, rhs));
        }
        for (s, op) in [("+=", BinOp::Add), ("-=", BinOp::Sub), ("*=", BinOp::Mul), ("/=", BinOp::Div)] {
            if self.is_op(s) {
                self.pos += 1;
                let rhs = self.parse_expr()?;
                return Ok(StmtKind::Assign(e, Some(op), rhs));
            }
        }
        if let Expr::Call(name, args) = &e {
            if self.at_stmt_end() {
                let out = self.parse_out_list()?;
                return Ok(StmtKind::Call { name: name.clone(), args: args.clone(), out });
            }
        }
        // command form: NAME arg, arg [OUT ...]  (NAME may be namespaced: ALIAS.NAME arg, arg)
        self.pos = start;
        let mut name = self.ident()?;
        if self.is_op(".") && matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Ident(_))) {
            self.pos += 1;
            name.push('.');
            name.push_str(&self.ident()?);
        }
        let mut args = Vec::new();
        if !self.at_stmt_end() {
            args.push(self.parse_expr()?);
            while self.eat_op(",") {
                args.push(self.parse_expr()?);
            }
        }
        let out = self.parse_out_list()?;
        Ok(StmtKind::Call { name, args, out })
    }

    fn parse_var(&mut self) -> PR<StmtKind> {
        self.pos += 1;
        let mut v = Vec::new();
        loop {
            let name = self.ident()?;
            let ty = if self.eat_kw("AS") { Some(self.type_name()?) } else { None };
            let init = if self.eat_op("=") { Some(self.parse_expr()?) } else { None };
            v.push(VarDecl { name, ty, init });
            if !self.eat_op(",") {
                break;
            }
        }
        Ok(StmtKind::Var(v))
    }

    fn parse_dim(&mut self) -> PR<StmtKind> {
        self.pos += 1;
        let mut v = Vec::new();
        loop {
            let name = self.ident()?;
            let mut dims = Vec::new();
            let mut is_dict = false;
            if self.eat_op("[") {
                if !self.is_op("]") {
                    dims.push(self.parse_expr()?);
                    while self.eat_op(",") {
                        dims.push(self.parse_expr()?);
                    }
                }
                self.expect_op("]")?;
            } else if self.eat_op("{") {
                self.expect_op("}")?;
                is_dict = true;
            } else {
                return self.err("DIM には [ ] または { } が必要です");
            }
            let ty = if self.eat_kw("AS") { Some(self.type_name()?) } else { None };
            let init = if self.eat_op("=") { Some(self.parse_expr()?) } else { None };
            v.push(DimDecl { name, dims, is_dict, ty, init });
            if !self.eat_op(",") {
                break;
            }
        }
        Ok(StmtKind::Dim(v))
    }

    fn parse_if(&mut self) -> PR<StmtKind> {
        self.pos += 1;
        let cond = self.parse_expr()?;
        self.expect_kw("THEN")?;
        if matches!(self.peek(), Tok::Newline) {
            let mut clauses = Vec::new();
            let mut els = None;
            let mut cur = cond;
            loop {
                let body = self.parse_block(&["ELSEIF", "ELSE", "ENDIF"])?;
                clauses.push((cur.clone(), body));
                if self.eat_kw("ELSEIF") {
                    cur = self.parse_expr()?;
                    self.expect_kw("THEN")?;
                } else if self.eat_kw("ELSE") {
                    els = Some(self.parse_block(&["ENDIF"])?);
                    self.pos += 1;
                    break;
                } else {
                    self.pos += 1; // ENDIF
                    break;
                }
            }
            Ok(StmtKind::If(clauses, els))
        } else {
            let then = self.parse_oneline()?;
            let els = if self.eat_kw("ELSE") { Some(self.parse_oneline()?) } else { None };
            Ok(StmtKind::If(vec![(cond, then)], els))
        }
    }

    fn parse_for(&mut self) -> PR<StmtKind> {
        self.pos += 1;
        let var = self.ident()?;
        if self.eat_kw("IN") {
            let iter = self.parse_expr()?;
            let body = self.parse_block(&["NEXT"])?;
            self.pos += 1;
            self.skip_next_var();
            return Ok(StmtKind::ForIn { var, iter, body });
        }
        self.expect_op("=")?;
        let from = self.parse_expr()?;
        self.expect_kw("TO")?;
        let to = self.parse_expr()?;
        let step = if self.eat_kw("STEP") { Some(self.parse_expr()?) } else { None };
        let body = self.parse_block(&["NEXT"])?;
        self.pos += 1;
        self.skip_next_var();
        Ok(StmtKind::For { var, from, to, step, body })
    }

    fn skip_next_var(&mut self) {
        if matches!(self.peek(), Tok::Ident(_)) && !self.is_kw("ELSE") {
            self.pos += 1;
        }
    }

    fn parse_case(&mut self) -> PR<StmtKind> {
        self.pos += 1;
        let subject = self.parse_expr()?;
        let mut whens = Vec::new();
        let mut other = None;
        loop {
            self.skip_seps();
            if self.eat_kw("WHEN") {
                let mut vals = vec![self.parse_expr()?];
                while self.eat_op(",") {
                    vals.push(self.parse_expr()?);
                }
                let body = self.parse_block(&["WHEN", "OTHERWISE", "ENDCASE"])?;
                whens.push((vals, body));
            } else if self.eat_kw("OTHERWISE") {
                other = Some(self.parse_block(&["WHEN", "OTHERWISE", "ENDCASE"])?);
            } else if self.eat_kw("ENDCASE") {
                break;
            } else {
                return self.err("WHEN / OTHERWISE / ENDCASE が必要です");
            }
        }
        Ok(StmtKind::Case(subject, whens, other))
    }

    fn parse_const(&mut self, common: bool) -> PR<StmtKind> {
        self.pos += 1;
        let name = match self.next() {
            Tok::Const(c) => c,
            _ => { self.pos -= 1; return self.err("CONST には #名前 が必要です"); }
        };
        self.expect_op("=")?;
        let value = self.parse_expr()?;
        Ok(StmtKind::Const { name, value, common })
    }

    fn parse_def(&mut self, common: bool) -> PR<StmtKind> {
        self.pos += 1;
        let name = self.ident()?;
        let mut params = Vec::new();
        if self.eat_op("(") {
            if !self.is_op(")") {
                loop {
                    let is_ref = self.eat_kw("REF");
                    let pname = self.ident()?;
                    let mut kind = PKind::Scalar;
                    if self.eat_op("[") {
                        self.expect_op("]")?;
                        kind = PKind::Array;
                    } else if self.eat_op("{") {
                        self.expect_op("}")?;
                        kind = PKind::Dict;
                    }
                    let ty = if self.eat_kw("AS") { Some(self.type_name()?) } else { None };
                    let default = if self.eat_op("=") { Some(self.parse_expr()?) } else { None };
                    params.push(Param { name: pname, ty, is_ref, kind, default });
                    if !self.eat_op(",") {
                        break;
                    }
                }
            }
            self.expect_op(")")?;
        }
        let mut outs = Vec::new();
        if self.eat_kw("OUT") {
            loop {
                let o = self.ident()?;
                let ty = if self.eat_kw("AS") { Some(self.type_name()?) } else { None };
                outs.push((o, ty));
                if !self.eat_op(",") {
                    break;
                }
            }
        }
        let body = self.parse_block(&["END"])?;
        self.pos += 1;
        let mut seen_default = false;
        for p in &params {
            if p.default.is_some() {
                seen_default = true;
            } else if seen_default {
                return Err(format!("{}: 構文エラー: 既定値は末尾の引数にだけ付けられます", self.line()));
            }
        }
        Ok(StmtKind::Def(FuncDef { name, params, outs, body, common }))
    }

    fn parse_struct(&mut self, common: bool) -> PR<StmtKind> {
        self.pos += 1;
        let name = self.ident()?;
        let mut fields = Vec::new();
        loop {
            self.skip_seps();
            if self.eat_kw("ENDSTRUCT") {
                break;
            }
            if matches!(self.peek(), Tok::Eof) {
                return self.err("ENDSTRUCT が見つかりません");
            }
            loop {
                let f = self.ident()?;
                let kind = if self.eat_op("[") {
                    self.expect_op("]")?;
                    FKind::Array
                } else if self.eat_op("{") {
                    self.expect_op("}")?;
                    FKind::Dict
                } else if self.eat_kw("AS") {
                    FKind::Typed(self.type_name()?)
                } else {
                    FKind::Scalar
                };
                fields.push((f, kind));
                if !self.eat_op(",") {
                    break;
                }
            }
        }
        Ok(StmtKind::Struct(StructDef { name, fields, common }))
    }

    // ---------- expressions ----------
    pub fn parse_expr(&mut self) -> PR<Expr> {
        self.parse_bin(0)
    }

    fn binop_at(&self, level: usize) -> Option<BinOp> {
        let t = self.peek();
        match level {
            0 => matches!(t, Tok::Ident(s) if s == "OR").then_some(BinOp::Or),
            1 => matches!(t, Tok::Ident(s) if s == "XOR").then_some(BinOp::Xor),
            2 => matches!(t, Tok::Ident(s) if s == "AND").then_some(BinOp::And),
            3 => match t {
                Tok::Op(o) => match o.as_str() {
                    "==" => Some(BinOp::Eq),
                    "!=" => Some(BinOp::Ne),
                    "<" => Some(BinOp::Lt),
                    ">" => Some(BinOp::Gt),
                    "<=" => Some(BinOp::Le),
                    ">=" => Some(BinOp::Ge),
                    _ => None,
                },
                _ => None,
            },
            4 => match t {
                Tok::Op(o) if o == "<<" => Some(BinOp::Shl),
                Tok::Op(o) if o == ">>" => Some(BinOp::Shr),
                _ => None,
            },
            5 => match t {
                Tok::Op(o) if o == "+" => Some(BinOp::Add),
                Tok::Op(o) if o == "-" => Some(BinOp::Sub),
                _ => None,
            },
            6 => match t {
                Tok::Op(o) if o == "*" => Some(BinOp::Mul),
                Tok::Op(o) if o == "/" => Some(BinOp::Div),
                Tok::Ident(s) if s == "DIV" => Some(BinOp::IDiv),
                Tok::Ident(s) if s == "MOD" => Some(BinOp::Mod),
                _ => None,
            },
            _ => None,
        }
    }

    fn parse_bin(&mut self, level: usize) -> PR<Expr> {
        if level > 6 {
            return self.parse_unary();
        }
        let mut lhs = self.parse_bin(level + 1)?;
        while let Some(op) = self.binop_at(level) {
            self.pos += 1;
            let rhs = self.parse_bin(level + 1)?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> PR<Expr> {
        if self.eat_op("-") {
            let e = self.parse_unary()?;
            return Ok(match e {
                Expr::Int(i) => Expr::Int(i.wrapping_neg()),
                Expr::Real(r) => Expr::Real(-r),
                e => Expr::Un(UnOp::Neg, Box::new(e)),
            });
        }
        if self.eat_op("+") {
            return self.parse_unary();
        }
        if self.eat_op("!") || self.eat_kw("NOT") {
            let e = self.parse_unary()?;
            return Ok(Expr::Un(UnOp::Not, Box::new(e)));
        }
        self.parse_postfix()
    }

    fn parse_args(&mut self, close: &str) -> PR<Vec<Expr>> {
        let mut v = Vec::new();
        if !self.is_op(close) {
            v.push(self.parse_expr()?);
            while self.eat_op(",") {
                v.push(self.parse_expr()?);
            }
        }
        self.expect_op(close)?;
        Ok(v)
    }

    pub fn parse_postfix(&mut self) -> PR<Expr> {
        let mut e = self.parse_primary()?;
        loop {
            if self.is_op("(") {
                if let Expr::Var(n) = &e {
                    let n = n.clone();
                    self.pos += 1;
                    let args = self.parse_args(")")?;
                    e = Expr::Call(n, args);
                    continue;
                }
                break;
            } else if self.is_op("[") {
                self.pos += 1;
                let idx = self.parse_args("]")?;
                if idx.is_empty() {
                    return self.err("添字が必要です");
                }
                e = Expr::Index(Box::new(e), idx);
            } else if self.is_op("{") {
                self.pos += 1;
                let k = self.parse_expr()?;
                self.expect_op("}")?;
                e = Expr::DictIdx(Box::new(e), Box::new(k));
            } else if self.is_op(".") {
                self.pos += 1;
                match self.next() {
                    Tok::Const(c) => {
                        if let Expr::Var(a) = &e {
                            e = Expr::Const(format!("{}.{}", a, c));
                        } else {
                            return self.err("定数の名前空間が不正です");
                        }
                    }
                    Tok::Ident(f) => {
                        if self.is_op("(") {
                            if let Expr::Var(a) = &e {
                                let full = format!("{}.{}", a, f);
                                self.pos += 1;
                                let args = self.parse_args(")")?;
                                e = Expr::Call(full, args);
                                continue;
                            }
                        }
                        e = Expr::Field(Box::new(e), f);
                    }
                    _ => {
                        self.pos -= 1;
                        return self.err("'.' の後に名前が必要です");
                    }
                }
            } else {
                break;
            }
        }
        Ok(e)
    }

    fn parse_primary(&mut self) -> PR<Expr> {
        match self.next() {
            Tok::Int(i) => Ok(Expr::Int(i)),
            Tok::Real(r) => Ok(Expr::Real(r)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Const(c) => Ok(Expr::Const(c)),
            Tok::Ident(n) => match n.as_str() {
                "TRUE" => Ok(Expr::Int(1)),
                "FALSE" => Ok(Expr::Int(0)),
                _ => Ok(Expr::Var(n)),
            },
            Tok::Op(o) if o == "(" => {
                let e = self.parse_expr()?;
                self.expect_op(")")?;
                Ok(e)
            }
            Tok::Op(o) if o == "[" => Ok(Expr::ArrLit(self.parse_args("]")?)),
            Tok::Op(o) if o == "{" => {
                let mut items = Vec::new();
                if !self.is_op("}") {
                    loop {
                        let k = self.parse_expr()?;
                        self.expect_op(":")?;
                        let v = self.parse_expr()?;
                        items.push((k, v));
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                }
                self.expect_op("}")?;
                Ok(Expr::DictLit(items))
            }
            _ => {
                self.pos -= 1;
                self.err("式が必要です")
            }
        }
    }
}

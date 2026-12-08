//! Build-time check for OPTION STRICT: every variable must be declared.
//!
//! Declarations are VAR / DIM, parameters, OUT variables, FOR / FOR IN variables and
//! CATCH variables. Inside a DEF, globals must be named with GLOBAL first (spec ch.4).
use crate::ast::*;
use std::collections::HashSet;

pub fn check(stmts: &[Stmt]) -> Result<(), String> {
    // module-level declarations (any position at top level)
    let mut globals = HashSet::new();
    collect_decls(stmts, &mut globals, false);
    // top-level code uses globals directly
    let mut top_scope = globals.clone();
    top_scope.extend(globals.iter().cloned());
    for s in stmts {
        match &s.kind {
            StmtKind::Def(d) => check_def(d, &globals)?,
            StmtKind::Struct(_) | StmtKind::Const { .. } | StmtKind::Use { .. } | StmtKind::OptionStrict => {}
            _ => check_stmt(s, &top_scope)?,
        }
    }
    Ok(())
}

fn err<T>(line: u32, name: &str) -> Result<T, String> {
    Err(format!("{}: 変数 {} は宣言されていません(OPTION STRICT)", line, name))
}

fn check_def(d: &FuncDef, globals: &HashSet<String>) -> Result<(), String> {
    let mut scope: HashSet<String> = HashSet::new();
    for p in &d.params {
        scope.insert(p.name.clone());
    }
    for (o, _) in &d.outs {
        scope.insert(o.clone());
    }
    collect_decls(&d.body, &mut scope, true);
    // GLOBAL names must exist at module level
    check_globals(&d.body, globals)?;
    for s in &d.body {
        check_stmt(s, &scope)?;
    }
    Ok(())
}

fn check_globals(body: &[Stmt], globals: &HashSet<String>) -> Result<(), String> {
    for s in body {
        match &s.kind {
            StmtKind::Global(names) => {
                for n in names {
                    if !globals.contains(n) {
                        return Err(format!("{}: グローバル変数 {} は宣言されていません(OPTION STRICT)", s.line, n));
                    }
                }
            }
            _ => for_each_block(&s.kind, &mut |b| check_globals(b, globals))?,
        }
    }
    Ok(())
}

fn for_each_block(k: &StmtKind, f: &mut dyn FnMut(&[Stmt]) -> Result<(), String>) -> Result<(), String> {
    match k {
        StmtKind::If(cl, els) => {
            for (_, b) in cl {
                f(b)?;
            }
            if let Some(b) = els {
                f(b)?;
            }
        }
        StmtKind::For { body, .. } | StmtKind::ForIn { body, .. } | StmtKind::While(_, body) | StmtKind::Repeat(body, _) => f(body)?,
        StmtKind::Case(_, whens, other) => {
            for (_, b) in whens {
                f(b)?;
            }
            if let Some(b) = other {
                f(b)?;
            }
        }
        StmtKind::Try { body, handler, .. } => {
            f(body)?;
            f(handler)?;
        }
        _ => {}
    }
    Ok(())
}

fn root_var(e: &Expr) -> Option<&str> {
    match e {
        Expr::Var(n) => Some(n),
        Expr::Index(b, _) | Expr::DictIdx(b, _) | Expr::Field(b, _) => root_var(b),
        _ => None,
    }
}

fn collect_decls(stmts: &[Stmt], out: &mut HashSet<String>, nested_only_locals: bool) {
    let _ = nested_only_locals;
    for s in stmts {
        match &s.kind {
            StmtKind::Var(ds) => out.extend(ds.iter().map(|d| d.name.clone())),
            StmtKind::Dim(ds) => out.extend(ds.iter().map(|d| d.name.clone())),
            StmtKind::Global(ns) => out.extend(ns.iter().cloned()),
            StmtKind::For { var, .. } | StmtKind::ForIn { var, .. } => {
                out.insert(var.clone());
            }
            StmtKind::Try { vars, .. } => {
                for v in vars {
                    if let Some(n) = root_var(v) {
                        out.insert(n.to_string());
                    }
                }
            }
            _ => {}
        }
        let _ = for_each_block(&s.kind, &mut |b| {
            collect_decls(b, out, nested_only_locals);
            Ok(())
        });
    }
}

fn check_stmt(s: &Stmt, scope: &HashSet<String>) -> Result<(), String> {
    let line = s.line;
    let ex = |e: &Expr| check_expr(e, scope, line);
    match &s.kind {
        StmtKind::Var(ds) => {
            for d in ds {
                if let Some(e) = &d.init {
                    ex(e)?;
                }
            }
        }
        StmtKind::Dim(ds) => {
            for d in ds {
                for e in &d.dims {
                    ex(e)?;
                }
                if let Some(e) = &d.init {
                    ex(e)?;
                }
            }
        }
        StmtKind::Assign(t, _, e) => {
            ex(t)?;
            ex(e)?;
        }
        StmtKind::Call { args, out, .. } => {
            for e in args.iter().chain(out.iter()) {
                ex(e)?;
            }
        }
        StmtKind::Print(es, _) => {
            for e in es {
                ex(e)?;
            }
        }
        StmtKind::If(cl, els) => {
            for (c, b) in cl {
                ex(c)?;
                check_block(b, scope)?;
            }
            if let Some(b) = els {
                check_block(b, scope)?;
            }
        }
        StmtKind::For { from, to, step, body, .. } => {
            ex(from)?;
            ex(to)?;
            if let Some(e) = step {
                ex(e)?;
            }
            check_block(body, scope)?;
        }
        StmtKind::ForIn { iter, body, .. } => {
            ex(iter)?;
            check_block(body, scope)?;
        }
        StmtKind::While(c, b) => {
            ex(c)?;
            check_block(b, scope)?;
        }
        StmtKind::Repeat(b, c) => {
            check_block(b, scope)?;
            ex(c)?;
        }
        StmtKind::Case(subj, whens, other) => {
            ex(subj)?;
            for (vs, b) in whens {
                for v in vs {
                    ex(v)?;
                }
                check_block(b, scope)?;
            }
            if let Some(b) = other {
                check_block(b, scope)?;
            }
        }
        StmtKind::Return(Some(e)) => ex(e)?,
        StmtKind::On { id: Some(e), .. } => ex(e)?,
        StmtKind::Try { body, vars, handler } => {
            check_block(body, scope)?;
            for v in vars {
                ex(v)?;
            }
            check_block(handler, scope)?;
        }
        StmtKind::Throw(c, m) => {
            ex(c)?;
            if let Some(m) = m {
                ex(m)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn check_block(b: &[Stmt], scope: &HashSet<String>) -> Result<(), String> {
    for s in b {
        check_stmt(s, scope)?;
    }
    Ok(())
}

fn check_expr(e: &Expr, scope: &HashSet<String>, line: u32) -> Result<(), String> {
    match e {
        Expr::Var(n) => {
            if scope.contains(n) {
                Ok(())
            } else {
                err(line, n)
            }
        }
        Expr::Index(b, idx) => {
            check_expr(b, scope, line)?;
            idx.iter().try_for_each(|i| check_expr(i, scope, line))
        }
        Expr::DictIdx(b, k) => {
            check_expr(b, scope, line)?;
            check_expr(k, scope, line)
        }
        Expr::Field(b, _) => check_expr(b, scope, line),
        Expr::Call(_, args) | Expr::ArrLit(args) => args.iter().try_for_each(|a| check_expr(a, scope, line)),
        Expr::Bin(_, a, b) => {
            check_expr(a, scope, line)?;
            check_expr(b, scope, line)
        }
        Expr::Un(_, a) => check_expr(a, scope, line),
        Expr::DictLit(items) => items.iter().try_for_each(|(k, v)| {
            check_expr(k, scope, line)?;
            check_expr(v, scope, line)
        }),
        _ => Ok(()),
    }
}

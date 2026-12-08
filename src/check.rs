//! Static checks that run for every module at load time (build errors):
//!  * names of variables, functions, structs and constants must not collide with built-in names;
//!  * a DEF with OUT variables must not also `RETURN` a value.
use crate::ast::*;
use crate::builtin_table::{is_builtin, is_builtin_const, is_keyword};

fn root_var(e: &Expr) -> Option<&str> {
    match e {
        Expr::Var(n) => Some(n),
        Expr::Index(b, _) | Expr::DictIdx(b, _) | Expr::Field(b, _) => root_var(b),
        _ => None,
    }
}

fn bad_name(line: u32, n: &str) -> String {
    if is_keyword(n) {
        format!("{}: 名前 {} は予約語なので使えません(別の名前にしてください)", line, n)
    } else {
        format!("{}: 名前 {} は組み込みの名前なので使えません(別の名前にしてください)", line, n)
    }
}

fn walk(stmts: &[Stmt], f: &mut dyn FnMut(&Stmt) -> Result<(), String>) -> Result<(), String> {
    for s in stmts {
        f(s)?;
        match &s.kind {
            StmtKind::If(cl, els) => {
                for (_, b) in cl {
                    walk(b, f)?;
                }
                if let Some(b) = els {
                    walk(b, f)?;
                }
            }
            StmtKind::For { body, .. } | StmtKind::ForIn { body, .. } | StmtKind::While(_, body) | StmtKind::Repeat(body, _) => walk(body, f)?,
            StmtKind::Case(_, whens, other) => {
                for (_, b) in whens {
                    walk(b, f)?;
                }
                if let Some(b) = other {
                    walk(b, f)?;
                }
            }
            StmtKind::Try { body, handler, .. } => {
                walk(body, f)?;
                walk(handler, f)?;
            }
            StmtKind::Def(d) => walk(&d.body, f)?,
            _ => {}
        }
    }
    Ok(())
}

pub fn check_module(stmts: &[Stmt]) -> Result<(), String> {
    walk(stmts, &mut |s| {
        let line = s.line;
        let name = |n: &str| if is_builtin(n) || is_keyword(n) { Err(bad_name(line, n)) } else { Ok(()) };
        match &s.kind {
            StmtKind::Var(ds) => ds.iter().try_for_each(|d| name(&d.name)),
            StmtKind::Dim(ds) => ds.iter().try_for_each(|d| name(&d.name)),
            StmtKind::Global(ns) => ns.iter().try_for_each(|n| name(n)),
            StmtKind::For { var, .. } | StmtKind::ForIn { var, .. } => name(var),
            StmtKind::Assign(t, _, _) => root_var(t).map_or(Ok(()), name),
            StmtKind::Try { vars, .. } => vars.iter().filter_map(root_var).try_for_each(name),
            StmtKind::Struct(sd) => name(&sd.name),
            StmtKind::Const { name: n, .. } => {
                if is_builtin_const(n) {
                    Err(format!("{}: 定数 #{} は組み込みの定数なので使えません", line, n))
                } else {
                    Ok(())
                }
            }
            StmtKind::Def(d) => {
                name(&d.name)?;
                for p in &d.params {
                    name(&p.name)?;
                }
                for (o, _) in &d.outs {
                    name(o)?;
                }
                if !d.outs.is_empty() && has_return_value(&d.body) {
                    return Err(format!("{}: {} は OUT を使っているので RETURN に値を付けられません(戻り値は OUT か RETURN 式のどちらか一方です)", line, d.name));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    })
}

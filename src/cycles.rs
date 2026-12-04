//! Reference-cycle detection for arrays/dicts (used by `pocbc run --warn-cycles`).
//! v1 uses plain reference counting, so cycles are never freed; this only warns.
use crate::value::Value;
use std::collections::HashSet;
use std::rc::Rc;

pub fn has_cycle(roots: &[&Value]) -> bool {
    let mut done: HashSet<usize> = HashSet::new();
    let mut path: HashSet<usize> = HashSet::new();
    roots.iter().any(|r| visit(r, &mut done, &mut path))
}

fn enter(ptr: usize, done: &mut HashSet<usize>, path: &mut HashSet<usize>) -> Option<bool> {
    if path.contains(&ptr) {
        return Some(true);
    }
    if done.contains(&ptr) {
        return Some(false);
    }
    path.insert(ptr);
    None
}

fn leave(ptr: usize, done: &mut HashSet<usize>, path: &mut HashSet<usize>) {
    path.remove(&ptr);
    done.insert(ptr);
}

fn visit(v: &Value, done: &mut HashSet<usize>, path: &mut HashSet<usize>) -> bool {
    match v {
        Value::Array(rc) => {
            let ptr = Rc::as_ptr(rc) as *const u8 as usize;
            if let Some(r) = enter(ptr, done, path) {
                return r;
            }
            let found = rc.borrow().iter().any(|c| visit(c, done, path));
            leave(ptr, done, path);
            found
        }
        Value::Dict(rc) => {
            let ptr = Rc::as_ptr(rc) as *const u8 as usize;
            if let Some(r) = enter(ptr, done, path) {
                return r;
            }
            let found = rc.borrow().items.iter().any(|(_, c)| visit(c, done, path));
            leave(ptr, done, path);
            found
        }
        // structs are values: look inside for containers
        Value::Struct(s) => s.fields.iter().any(|f| visit(f, done, path)),
        _ => false,
    }
}

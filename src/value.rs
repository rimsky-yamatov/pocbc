//! Runtime values.
use crate::ast::{FKind, StructDef};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Insertion-ordered string-keyed map.
#[derive(Debug, Default)]
pub struct OMap {
    pub items: Vec<(String, Value)>,
    index: HashMap<String, usize>,
}

impl OMap {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn get(&self, k: &str) -> Option<&Value> {
        self.index.get(k).map(|&i| &self.items[i].1)
    }
    pub fn get_mut(&mut self, k: &str) -> Option<&mut Value> {
        match self.index.get(k) {
            Some(&i) => Some(&mut self.items[i].1),
            None => None,
        }
    }
    pub fn contains(&self, k: &str) -> bool {
        self.index.contains_key(k)
    }
    pub fn insert(&mut self, k: String, v: Value) {
        if let Some(&i) = self.index.get(&k) {
            self.items[i].1 = v;
        } else {
            self.index.insert(k.clone(), self.items.len());
            self.items.push((k, v));
        }
    }
    pub fn remove(&mut self, k: &str) -> bool {
        if let Some(i) = self.index.remove(k) {
            self.items.remove(i);
            for (_, v) in self.index.iter_mut() {
                if *v > i {
                    *v -= 1;
                }
            }
            true
        } else {
            false
        }
    }
    pub fn keys(&self) -> Vec<String> {
        self.items.iter().map(|(k, _)| k.clone()).collect()
    }
}

#[derive(Debug)]
pub struct StructVal {
    pub def: Rc<StructDef>,
    pub fields: Vec<Value>,
}

#[derive(Debug)]
pub enum Value {
    Int(i64),
    Real(f64),
    Str(Rc<str>),
    Array(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<OMap>>),
    Struct(Box<StructVal>),
}

impl Clone for Value {
    /// Arrays and dicts are reference types (shared); structs are value types (deep copy).
    fn clone(&self) -> Value {
        match self {
            Value::Int(i) => Value::Int(*i),
            Value::Real(r) => Value::Real(*r),
            Value::Str(s) => Value::Str(s.clone()),
            Value::Array(a) => Value::Array(a.clone()),
            Value::Dict(d) => Value::Dict(d.clone()),
            Value::Struct(s) => Value::Struct(Box::new(StructVal {
                def: s.def.clone(),
                fields: s.fields.iter().map(|f| f.deep()).collect(),
            })),
        }
    }
}

impl Value {
    /// Fully independent copy (COPY / struct fields).
    pub fn deep(&self) -> Value {
        match self {
            Value::Array(a) => Value::Array(Rc::new(RefCell::new(a.borrow().iter().map(|v| v.deep()).collect()))),
            Value::Dict(d) => {
                let mut m = OMap::new();
                for (k, v) in d.borrow().items.iter() {
                    m.insert(k.clone(), v.deep());
                }
                Value::Dict(Rc::new(RefCell::new(m)))
            }
            v => v.clone(),
        }
    }
    pub fn str(s: &str) -> Value {
        Value::Str(Rc::from(s))
    }
    pub fn array(v: Vec<Value>) -> Value {
        Value::Array(Rc::new(RefCell::new(v)))
    }
    pub fn dict(m: OMap) -> Value {
        Value::Dict(Rc::new(RefCell::new(m)))
    }
    pub fn bool(b: bool) -> Value {
        Value::Int(b as i64)
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "整数",
            Value::Real(_) => "実数",
            Value::Str(_) => "文字列",
            Value::Array(_) => "配列",
            Value::Dict(_) => "辞書",
            Value::Struct(_) => "構造体",
        }
    }
    pub fn to_display(&self) -> String {
        match self {
            Value::Int(i) => i.to_string(),
            Value::Real(r) => fmt_real(*r),
            Value::Str(s) => s.to_string(),
            Value::Array(a) => {
                let parts: Vec<String> = a.borrow().iter().map(|v| v.to_repr()).collect();
                format!("[{}]", parts.join(","))
            }
            Value::Dict(d) => {
                let parts: Vec<String> = d.borrow().items.iter().map(|(k, v)| format!("\"{}\":{}", k, v.to_repr())).collect();
                format!("{{{}}}", parts.join(","))
            }
            Value::Struct(s) => {
                let parts: Vec<String> = s.def.fields.iter().zip(s.fields.iter()).map(|((n, _), v)| format!("{}={}", n, v.to_repr())).collect();
                format!("{}({})", s.def.name, parts.join(","))
            }
        }
    }
    fn to_repr(&self) -> String {
        match self {
            Value::Str(s) => format!("\"{}\"", s),
            v => v.to_display(),
        }
    }
}

pub fn fmt_real(r: f64) -> String {
    if r.is_nan() {
        "NaN".into()
    } else if r.is_infinite() {
        if r > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else {
        format!("{}", r)
    }
}

pub fn default_for(name: &str) -> Value {
    if name.ends_with('%') {
        Value::Int(0)
    } else if name.ends_with('$') {
        Value::str("")
    } else {
        Value::Real(0.0)
    }
}

pub fn field_default(kind: &FKind, name: &str) -> Option<Value> {
    match kind {
        FKind::Scalar => Some(default_for(name)),
        FKind::Array => Some(Value::array(Vec::new())),
        FKind::Dict => Some(Value::dict(OMap::new())),
        FKind::Typed(_) => None,
    }
}

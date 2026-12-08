//! AST definitions for PocketBasic.

#[derive(Debug, Clone)]
pub enum Expr {
    Int(i64),
    Real(f64),
    Str(String),
    Var(String),
    Const(String),
    Index(Box<Expr>, Vec<Expr>),
    DictIdx(Box<Expr>, Box<Expr>),
    Field(Box<Expr>, String),
    Call(String, Vec<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Un(UnOp, Box<Expr>),
    ArrLit(Vec<Expr>),
    DictLit(Vec<(Expr, Expr)>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add, Sub, Mul, Div, IDiv, Mod, Shl, Shr,
    Eq, Ne, Lt, Gt, Le, Ge, And, Xor, Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub line: u32,
    pub kind: StmtKind,
}

#[derive(Debug, Clone)]
pub struct VarDecl {
    pub name: String,
    pub ty: Option<String>,
    pub init: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct DimDecl {
    pub name: String,
    pub dims: Vec<Expr>,
    pub is_dict: bool,
    pub ty: Option<String>,
    pub init: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FKind {
    Scalar,
    Array,
    Dict,
    Typed(String),
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<(String, FKind)>,
    pub common: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PKind {
    Scalar,
    Array,
    Dict,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: Option<String>,
    pub is_ref: bool,
    pub kind: PKind,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct FuncDef {
    pub name: String,
    pub params: Vec<Param>,
    pub outs: Vec<(String, Option<String>)>,
    pub body: Vec<Stmt>,
    pub common: bool,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Var(Vec<VarDecl>),
    Dim(Vec<DimDecl>),
    Assign(Expr, Option<BinOp>, Expr),
    Call { name: String, args: Vec<Expr>, out: Vec<Expr> },
    Print(Vec<Expr>, Vec<char>),
    If(Vec<(Expr, Vec<Stmt>)>, Option<Vec<Stmt>>),
    For { var: String, from: Expr, to: Expr, step: Option<Expr>, body: Vec<Stmt> },
    ForIn { var: String, iter: Expr, body: Vec<Stmt> },
    While(Expr, Vec<Stmt>),
    Repeat(Vec<Stmt>, Expr),
    Case(Expr, Vec<(Vec<Expr>, Vec<Stmt>)>, Option<Vec<Stmt>>),
    Break,
    Continue,
    Goto(String),
    Gosub(String),
    Return(Option<Expr>),
    Label(String),
    Global(Vec<String>),
    Try { body: Vec<Stmt>, vars: Vec<Expr>, handler: Vec<Stmt> },
    Throw(Expr, Option<Expr>),
    /// `ON event [id] CALL name` / `ON event [id] OFF` (target None = OFF)
    On { event: String, id: Option<Expr>, target: Option<String> },
    OptionStrict,
    Use { path: String, alias: Option<String> },
    Const { name: String, value: Expr, common: bool },
    Def(FuncDef),
    Struct(StructDef),
}

/// Does the block contain `RETURN expr` (nested blocks included)?
pub fn has_return_value(body: &[Stmt]) -> bool {
    fn blocks(k: &StmtKind) -> Vec<&Vec<Stmt>> {
        match k {
            StmtKind::If(cl, els) => cl.iter().map(|(_, b)| b).chain(els.iter()).collect(),
            StmtKind::For { body, .. } | StmtKind::ForIn { body, .. } | StmtKind::While(_, body) | StmtKind::Repeat(body, _) => vec![body],
            StmtKind::Case(_, whens, other) => whens.iter().map(|(_, b)| b).chain(other.iter()).collect(),
            StmtKind::Try { body, handler, .. } => vec![body, handler],
            _ => vec![],
        }
    }
    body.iter().any(|s| matches!(&s.kind, StmtKind::Return(Some(_))) || blocks(&s.kind).into_iter().any(|b| has_return_value(b)))
}

impl FuncDef {
    /// A DEF is a *function* (usable in expressions) when it names a result type (`%` / `$` suffix),
    /// has exactly one OUT variable, or returns a value with `RETURN expr`. Otherwise it is a *command*.
    pub fn is_function(&self) -> bool {
        self.name.ends_with('%') || self.name.ends_with('$') || self.outs.len() == 1 || has_return_value(&self.body)
    }
}

//! pocbc: PocketBasic language implementation.
pub mod alloc;
pub mod androidgen;
pub mod ast;
pub mod builtin_table;
pub mod builtins;
pub mod bytecode;
pub mod check;
pub mod cycles;
pub mod ffi;
pub mod gfx;
pub mod host;
pub mod interp;
pub mod lexer;
pub mod parser;
pub mod project;
pub mod script;
pub mod strict;
pub mod ui;
pub mod value;
pub mod web;

#[global_allocator]
static GLOBAL: alloc::CountingAlloc = alloc::CountingAlloc;

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

/// Output sink shared with the caller (used by tests and embedders).
#[derive(Clone, Default)]
pub struct SharedBuf(pub Rc<RefCell<Vec<u8>>>);

impl Write for SharedBuf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Run a single-file program and return everything it printed.
/// On error the Err string is "行番号: メッセージ" (or a build error).
pub fn run_source(src: &str, opts: interp::Options) -> Result<String, (String, String)> {
    let src = src.to_string();
    // deep recursion (limit 2000) needs a large native stack
    std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || run_source_inner(&src, opts))
        .expect("spawn")
        .join()
        .unwrap_or_else(|_| Err((String::new(), "内部エラー: 実行スレッドが異常終了しました".into())))
}

fn run_source_inner(src: &str, opts: interp::Options) -> Result<String, (String, String)> {
    let buf = SharedBuf::default();
    let bundle = interp::Bundle::from_sources(vec![interp::SourceFile { path: "main.pbas".into(), source: src.into() }]);
    let mut it = interp::Interp::new(bundle, opts, Box::new(buf.clone())).map_err(|e| (String::new(), e))?;
    let r = it.run();
    let out = String::from_utf8_lossy(&buf.0.borrow()).to_string();
    match r {
        Ok(()) => Ok(out),
        Err(e) => Err((out, e)),
    }
}

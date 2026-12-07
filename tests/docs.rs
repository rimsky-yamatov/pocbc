//! The documentation must stay true: every ```basic block in the READMEs and docs/ runs, and links resolve.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const FILES: [&str; 5] = ["README.md", "README.en.md", "docs/language.md", "docs/ui.md", "CONTRIBUTING.md"];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn blocks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    for line in text.lines() {
        match &mut cur {
            None if line.trim_end() == "```basic" => cur = Some(String::new()),
            Some(b) if line.trim_end() == "```" => {
                out.push(std::mem::take(b));
                cur = None;
            }
            Some(b) => {
                b.push_str(line);
                b.push('\n');
            }
            None => {}
        }
    }
    out
}

#[test]
fn every_basic_code_block_runs() {
    let dir: PathBuf = std::env::temp_dir().join(format!("pocbc-docs-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut n = 0;
    for f in FILES {
        let text = fs::read_to_string(root().join(f)).unwrap();
        for (i, b) in blocks(&text).iter().enumerate() {
            let p = dir.join(format!("{}_{}.pbas", f.replace('/', "_"), i));
            fs::write(&p, b).unwrap();
            let o = Command::new(env!("CARGO_BIN_EXE_pocbc")).args(["run", "--fast", "--frames", "3", "--no-watchdog"]).arg(&p).current_dir(&dir).output().unwrap();
            assert!(o.status.success(), "{} block #{} failed:\n{}\n--- program ---\n{}", f, i, String::from_utf8_lossy(&o.stderr), b);
            n += 1;
        }
    }
    assert!(n >= 10, "expected the docs to contain runnable examples (found {})", n);
}

#[test]
fn relative_links_resolve() {
    let mut checked = 0;
    for f in FILES {
        let text = fs::read_to_string(root().join(f)).unwrap();
        let base = root().join(f).parent().unwrap().to_path_buf();
        let mut rest = text.as_str();
        while let Some(at) = rest.find("](") {
            rest = &rest[at + 2..];
            let end = match rest.find(')') {
                Some(e) => e,
                None => break,
            };
            let target = &rest[..end];
            if target.starts_with("http") || target.starts_with('#') || target.starts_with("mailto:") || target.is_empty() {
                continue;
            }
            let path = target.split('#').next().unwrap();
            assert!(base.join(path).exists(), "{}: broken link ({})", f, target);
            checked += 1;
        }
        // <img src="..."> tags too
        for part in text.split("src=\"").skip(1) {
            let path = part.split('"').next().unwrap();
            if !path.starts_with("http") {
                assert!(base.join(path).exists(), "{}: missing image {}", f, path);
                checked += 1;
            }
        }
    }
    assert!(checked >= 15, "only {} links checked", checked);
}

//! Project handling: pocketbasic.toml, source bundling, .pbc container, ZIP packing.
use crate::interp::{Bundle, SourceFile};
use crate::parser;
use crate::ast::StmtKind;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Manifest {
    pub name: String,
    pub id: String,
    pub version: String,
    pub orientation: String,
    pub screen: (i64, i64),
    pub entry: String,
    /// launcher icon (PNG, square) relative to the project root
    pub icon: Option<String>,
}

impl Default for Manifest {
    fn default() -> Self {
        Manifest { name: "App".into(), id: "com.example.app".into(), version: "0.1.0".into(), orientation: "portrait".into(), screen: (360, 640), entry: "src/main.pbas".into(), icon: None }
    }
}

pub const MANIFEST_NAMES: [&str; 2] = ["pocketbasic.toml", "pocbc.toml"];

pub fn find_manifest(dir: &Path) -> Option<PathBuf> {
    MANIFEST_NAMES.iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut m = Manifest::default();
    let mut section = String::new();
    for (i, raw) in text.lines().enumerate() {
        let line = match raw.find('#') {
            Some(p) if !raw[..p].contains('"') => &raw[..p],
            _ => raw,
        }
        .trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        let (k, v) = line.split_once('=').ok_or(format!("toml:{}: key = value の形式ではありません", i + 1))?;
        let (k, v) = (k.trim(), v.trim());
        if section != "app" {
            continue;
        }
        let unq = |s: &str| s.trim_matches('"').to_string();
        match k {
            "name" => m.name = unq(v),
            "id" => m.id = unq(v),
            "version" => m.version = unq(v),
            "orientation" => {
                let o = unq(v);
                if !["portrait", "landscape", "auto"].contains(&o.as_str()) {
                    return Err(format!("toml:{}: orientation は portrait / landscape / auto のどれかです", i + 1));
                }
                m.orientation = o;
            }
            "entry" => m.entry = unq(v),
            "icon" => {
                let p = unq(v);
                if p.is_empty() || p.starts_with('/') || p.contains("..") || p.contains(':') || p.contains('\\') {
                    return Err(format!("toml:{}: icon にはプロジェクト内の相対パス(例: assets/icon.png)を指定してください", i + 1));
                }
                m.icon = Some(p);
            }
            "screen" => {
                let nums: Vec<i64> = v.trim_matches(|c| c == '[' || c == ']').split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if nums.len() != 2 {
                    return Err(format!("toml:{}: screen = [幅, 高さ] の形式で指定してください", i + 1));
                }
                m.screen = (nums[0], nums[1]);
            }
            _ => {}
        }
    }
    Ok(m)
}

/// Resolve a path argument into (project root, entry file path).
pub fn resolve_entry(arg: &Path) -> Result<(PathBuf, PathBuf, Option<Manifest>), String> {
    if arg.is_dir() {
        let mf = find_manifest(arg).ok_or_else(|| format!("{} に pocketbasic.toml がありません", arg.display()))?;
        let text = fs::read_to_string(&mf).map_err(|e| format!("{}: {}", mf.display(), e))?;
        let m = parse_manifest(&text)?;
        let entry = arg.join(&m.entry);
        Ok((arg.to_path_buf(), entry, Some(m)))
    } else if arg.is_file() {
        let root = arg.parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
        Ok((root, arg.to_path_buf(), None))
    } else {
        Err(format!("{} が見つかりません", arg.display()))
    }
}

/// Collect the entry file and every file reachable through USE. Paths are relative to the entry's directory (src/).
pub fn collect_bundle(entry: &Path) -> Result<Bundle, String> {
    let base = entry.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let ename = entry.file_name().and_then(|s| s.to_str()).ok_or("エントリファイル名が不正です")?.to_string();
    let mut files: Vec<SourceFile> = Vec::new();
    let mut queue = vec![ename];
    while let Some(rel) = queue.pop() {
        if files.iter().any(|f| f.path == rel) {
            continue;
        }
        let full = base.join(&rel);
        let source = fs::read_to_string(&full).map_err(|e| format!("{} を読めません: {}", full.display(), e))?;
        let stmts = parser::parse(&source).map_err(|e| format!("{}:{}", rel, e))?;
        for s in &stmts {
            if let StmtKind::Use { path, .. } = &s.kind {
                if path.starts_with('/') || path.split('/').any(|c| c == "..") {
                    return Err(format!("{}:{}: USE のパスは src/ からの相対パスで指定してください", rel, s.line));
                }
                queue.push(path.clone());
            }
        }
        files.push(SourceFile { path: rel, source });
    }
    Ok(Bundle::from_sources(files))
}

// ---------- .pbc (binary bytecode, see bytecode.rs) ----------
pub fn encode_pbc(bundle: &Bundle, m: Option<&Manifest>) -> Result<Vec<u8>, String> {
    let mf = m.cloned().unwrap_or_default();
    let meta = format!("name={}\nid={}\nversion={}\norientation={}\nscreen={},{}", mf.name, mf.id, mf.version, mf.orientation, mf.screen.0, mf.screen.1);
    let mut modules = Vec::new();
    for f in &bundle.files {
        let stmts = match bundle.asts.get(&f.path) {
            Some(a) => a.clone(),
            None => parser::parse(&f.source).map_err(|e| format!("{}:{}", f.path, e))?,
        };
        modules.push((f.path.clone(), stmts));
    }
    Ok(crate::bytecode::encode(&modules, &meta))
}

pub fn decode_pbc(data: &[u8]) -> Result<Bundle, String> {
    let im = crate::bytecode::decode(data)?;
    let mut files = Vec::new();
    let mut asts = std::collections::HashMap::new();
    for (path, stmts) in im.modules {
        files.push(SourceFile { path: path.clone(), source: String::new() });
        asts.insert(path, stmts);
    }
    Ok(Bundle { files, asts })
}

// ---------- ZIP (stored) ----------
pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

pub fn make_zip(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let off = out.len() as u32;
        let crc = crc32(data);
        let nb = name.as_bytes();
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&[20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0]); // ver, flags(utf8), method=0, time, date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(data);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&[20, 0, 20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0]);
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0u8; 12]); // extra, comment, disk, int attr
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(nb);
    }
    let cd_off = out.len() as u32;
    let cd_len = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

pub fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir).map_err(|e| format!("{}: {}", dir.display(), e))?.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "build" || name == "target" {
            continue;
        }
        if p.is_dir() {
            collect_files(root, &p, out)?;
        } else {
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            out.push((rel, fs::read(&p).map_err(|e| format!("{}: {}", p.display(), e))?));
        }
    }
    Ok(())
}

pub const TEMPLATE_TOML: &str = "[app]\nname = \"{name}\"\nid = \"com.example.{id}\"\nversion = \"0.1.0\"\norientation = \"portrait\"\nscreen = [360, 640]\nentry = \"src/main.pbas\"\n# icon = \"assets/icon.png\"   # ランチャーアイコン(正方形の PNG)。pocbc icon で下書きを作れる\n";

pub const TEMPLATE_MAIN: &str = "OPTION STRICT\n\nDEF MAIN\n  VAR COUNT% = 0\n  XSCREEN 360, 640\n  PRINT \"HELLO, POCKETBASIC!\"\n  WHILE TRUE\n    GCLS #BLACK\n    GPRINT 8, 8, \"FRAME:\" + STR$(COUNT%)\n    COUNT% += 1\n    IF COUNT% >= 3 THEN BREAK\n    VSYNC 1\n  WEND\nEND\n";

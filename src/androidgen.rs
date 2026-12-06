//! `pocbc android`: generate the Android Gradle project (spec ch.17) from a PocketBasic project.
use crate::interp::Bundle;
use crate::project::{encode_pbc, Manifest};
use std::fs;
use std::path::{Path, PathBuf};

macro_rules! t {
    ($p:literal) => {
        ($p, include_str!(concat!("../android/template/", $p)))
    };
}

/// (relative path, template text) — `{{TOKENS}}` are replaced on generation.
const TEMPLATE: &[(&str, &str)] = &[
    t!("settings.gradle.kts"),
    t!("build.gradle.kts"),
    t!("gradle.properties"),
    t!("gradle/wrapper/gradle-wrapper.properties"),
    t!(".gitignore"),
    t!("README.md"),
    t!("app/build.gradle.kts"),
    t!("app/src/main/AndroidManifest.xml"),
    t!("app/src/main/res/values/strings.xml"),
    t!("app/src/main/res/values/pocbc.xml"),
    t!("app/src/main/kotlin/dev/pocbc/runtime/NativeBridge.kt"),
    t!("app/src/main/kotlin/dev/pocbc/runtime/Sound.kt"),
    t!("app/src/main/kotlin/dev/pocbc/runtime/PocketBasicView.kt"),
    t!("app/src/main/kotlin/dev/pocbc/runtime/MainActivity.kt"),
];

pub fn valid_application_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            let mut c = p.chars();
            matches!(c.next(), Some(f) if f.is_ascii_alphabetic()) && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
        })
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "\\\"").replace('\'', "\\'")
}

pub fn version_code(version: &str) -> Result<u32, String> {
    let nums: Vec<u32> = version.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).take(3).map(|s| s.parse::<u32>().unwrap_or(0)).collect();
    if nums.is_empty() {
        return Err(format!("version \"{}\" から versionCode を作れません(例: 0.1.0)", version));
    }
    let g = |i: usize| nums.get(i).copied().unwrap_or(0).min(99);
    Ok(g(0) * 10000 + g(1) * 100 + g(2)).map(|v| v.max(1))
}

pub fn orientation(o: &str) -> &'static str {
    match o {
        "landscape" => "landscape",
        "auto" => "fullSensor",
        _ => "portrait",
    }
}

/// Width and height from a PNG's IHDR chunk (no decoding needed).
pub fn png_size(data: &[u8]) -> Result<(u32, u32), String> {
    if data.len() < 24 || &data[..8] != b"\x89PNG\r\n\x1a\n" || &data[12..16] != b"IHDR" {
        return Err("PNG ファイルではありません".into());
    }
    let w = u32::from_be_bytes(data[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(data[20..24].try_into().unwrap());
    Ok((w, h))
}

/// The launcher icon bytes and a short description of where they came from.
pub fn icon_for(root: &Path, m: &Manifest) -> Result<(Vec<u8>, String), String> {
    match &m.icon {
        Some(rel) => {
            let p = root.join(rel);
            let data = fs::read(&p).map_err(|e| format!("icon {} を読めません: {}", p.display(), e))?;
            let (w, h) = png_size(&data).map_err(|e| format!("icon {}: {}", p.display(), e))?;
            if w != h {
                return Err(format!("icon {} は正方形である必要があります({}x{})", p.display(), w, h));
            }
            if !(48..=1024).contains(&w) {
                return Err(format!("icon {} の大きさは 48〜1024 px にしてください(192 px 以上を推奨。現在 {} px)", p.display(), w));
            }
            Ok((data, format!("{} ({}px)", rel, w)))
        }
        None => Ok((crate::gfx::default_icon(&m.name, 192).to_png(), "自動生成(pocketbasic.toml の icon で差し替え可)".to_string())),
    }
}

pub struct Options {
    pub out: PathBuf,
    pub jnilibs: Option<PathBuf>,
}

fn copy_tree(from: &Path, to: &Path, skip: Option<&Path>) -> Result<usize, String> {
    let mut n = 0;
    fs::create_dir_all(to).map_err(|e| format!("{}: {}", to.display(), e))?;
    for e in fs::read_dir(from).map_err(|e| format!("{}: {}", from.display(), e))? {
        let p = e.map_err(|e| e.to_string())?.path();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let t = to.join(&name);
        if Some(p.as_path()) == skip {
            continue; // the launcher icon becomes a mipmap resource, not an asset
        }
        if p.is_dir() {
            n += copy_tree(&p, &t, skip)?;
        } else {
            fs::copy(&p, &t).map_err(|e| format!("{}: {}", p.display(), e))?;
            n += 1;
        }
    }
    Ok(n)
}

/// Generate the Gradle project. Returns a short report.
pub fn generate(root: &Path, m: &Manifest, bundle: &Bundle, opts: &Options) -> Result<String, String> {
    if !valid_application_id(&m.id) {
        return Err(format!("pocketbasic.toml の id \"{}\" は Android の applicationId として不正です(例: com.example.app)", m.id));
    }
    let out = &opts.out;
    let vcode = version_code(&m.version)?;
    let subs = [
        ("{{APPLICATION_ID}}", m.id.clone()),
        ("{{APP_NAME}}", xml_escape(&m.name)),
        ("{{VERSION_NAME}}", m.version.replace('"', "")),
        ("{{VERSION_CODE}}", vcode.to_string()),
        ("{{ORIENTATION}}", orientation(&m.orientation).to_string()),
        ("{{SCREEN_W}}", m.screen.0.to_string()),
        ("{{SCREEN_H}}", m.screen.1.to_string()),
    ];
    for (rel, text) in TEMPLATE {
        let mut s = text.to_string();
        for (k, v) in &subs {
            s = s.replace(k, v);
        }
        let p = out.join(rel);
        fs::create_dir_all(p.parent().unwrap()).map_err(|e| format!("{}: {}", p.display(), e))?;
        fs::write(&p, s).map_err(|e| format!("{}: {}", p.display(), e))?;
    }
    let (icon, icon_src) = icon_for(root, m)?;
    let icon_dir = out.join("app/src/main/res/mipmap-xxxhdpi");
    fs::create_dir_all(&icon_dir).map_err(|e| e.to_string())?;
    fs::write(icon_dir.join("ic_launcher.png"), icon).map_err(|e| e.to_string())?;
    let assets = out.join("app/src/main/assets");
    if assets.exists() {
        fs::remove_dir_all(&assets).map_err(|e| e.to_string())?;
    }
    fs::create_dir_all(&assets).map_err(|e| e.to_string())?;
    let pbc = encode_pbc(bundle, Some(m))?;
    fs::write(assets.join("app.pbc"), &pbc).map_err(|e| e.to_string())?;
    let mut n_assets = 0;
    let proj_assets = root.join("assets");
    if proj_assets.is_dir() {
        let icon_path = m.icon.as_ref().map(|r| root.join(r));
        n_assets = copy_tree(&proj_assets, &assets, icon_path.as_deref())?;
    }
    let mut abis = Vec::new();
    if let Some(j) = &opts.jnilibs {
        let dest = out.join("app/src/main/jniLibs");
        for e in fs::read_dir(j).map_err(|e| format!("{}: {}", j.display(), e))? {
            let p = e.map_err(|e| e.to_string())?.path();
            let so = p.join("libpocbc_core.so");
            if p.is_dir() && so.is_file() {
                let abi = p.file_name().unwrap().to_string_lossy().to_string();
                fs::create_dir_all(dest.join(&abi)).map_err(|e| e.to_string())?;
                fs::copy(&so, dest.join(&abi).join("libpocbc_core.so")).map_err(|e| e.to_string())?;
                abis.push(abi);
            }
        }
        if abis.is_empty() {
            return Err(format!("{} に <abi>/libpocbc_core.so が見つかりません", j.display()));
        }
        abis.sort();
    }
    Ok(format!(
        "{} に Android プロジェクトを生成しました\n  applicationId = {} / version = {} ({}) / アイコン: {}\n  app.pbc {} バイト、アセット {} ファイル、jniLibs: {}",
        out.display(),
        m.id,
        m.version,
        vcode,
        icon_src,
        pbc.len(),
        n_assets,
        if abis.is_empty() { "なし(README の手順で libpocbc_core.so を用意してください)".to_string() } else { abis.join(", ") }
    ))
}

use pocbc_core::interp::{Interp, Options};
use pocbc_core::project::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::exit;

const HELP: &str = "pocbc - PocketBasic 処理系 (v0.2)

使い方:
  pocbc new <名前>            プロジェクトを作成
  pocbc run [パス]            PC上で実行 (プロジェクトDir / .pbas / .pbc)
  pocbc build [パス] [-o 出力] .pbc を生成 (既定: build/<アプリ名>.pbc)
  pocbc pack [パス] [-o 出力]  プロジェクトをZIPで書き出す
  pocbc doc                   組み込み命令リファレンス(docs/reference.md)を標準出力へ
  pocbc dump <x.pbc>          .pbc の中身(定数・関数テーブル)を表示
  pocbc icon [パス] [--size N] [--force]
                              ランチャーアイコンの下書き(assets/icon.png)を生成
  pocbc android [パス] [-o 出力] [--jnilibs DIR] [--build debug|release]
                              Android の Gradle プロジェクトを生成(APK/AAB は gradle で作成)
  pocbc --version | --help

run のオプション:
  --frames N       VSYNC を N 回通ったら正常終了する
  --script FILE    タッチ・イベントの入力スクリプトを与える(src/script.rs 参照)
  --fast           VSYNC / WAIT で待たない
  --web [PORT]     ブラウザで遊ぶ(http://127.0.0.1:PORT/ 、既定 8080。マウス/タッチ/キーボード)
  --screenshot F   終了時の画面を PNG(または .ppm)で保存する
  --gfx-log        描画・音・UI命令を標準エラーに出力する
  --no-watchdog    5秒の強制停止を無効にする
  --warn-cycles    (予約: サイクル検出は v1.1)
";

fn fail(msg: &str) -> ! {
    eprintln!("{}", msg);
    exit(1);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print!("{}", HELP);
        return;
    }
    if args[0] == "--version" || args[0] == "-V" {
        println!("pocbc {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let rest = &args[1..];
    match args[0].as_str() {
        "new" => cmd_new(rest),
        "run" => cmd_run(rest),
        "build" => cmd_build(rest),
        "pack" => cmd_pack(rest),
        "dump" => cmd_dump(rest),
        "android" => cmd_android(rest),
        "icon" => cmd_icon(rest),
        "doc" => print!("{}", pocbc_core::builtin_table::reference_markdown()),
        other => fail(&format!("不明なコマンド: {}\n\n{}", other, HELP)),
    }
}

fn cmd_new(args: &[String]) {
    let name = args.first().unwrap_or_else(|| fail("使い方: pocbc new <名前>"));
    let dir = Path::new(name);
    if dir.exists() {
        fail(&format!("{} は既に存在します", name));
    }
    let base = dir.file_name().and_then(|s| s.to_str()).unwrap_or("app");
    let id: String = base.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
    let toml = TEMPLATE_TOML.replace("{name}", base).replace("{id}", if id.is_empty() { "app" } else { &id });
    fs::create_dir_all(dir.join("src")).and_then(|_| fs::create_dir_all(dir.join("assets"))).unwrap_or_else(|e| fail(&e.to_string()));
    fs::write(dir.join("pocketbasic.toml"), toml).unwrap_or_else(|e| fail(&e.to_string()));
    fs::write(dir.join("src/main.pbas"), TEMPLATE_MAIN).unwrap_or_else(|e| fail(&e.to_string()));
    fs::write(dir.join("assets/.gitkeep"), "").unwrap_or_else(|e| fail(&e.to_string()));
    fs::write(dir.join(".gitignore"), "/build\n.pocbc/\n").unwrap_or_else(|e| fail(&e.to_string()));
    println!("{} を作成しました。\n  cd {} && pocbc run", name, name);
}

fn load_bundle(path: &Path) -> (pocbc_core::interp::Bundle, PathBuf, Option<Manifest>) {
    if path.is_file() && path.extension().map(|e| e == "pbc").unwrap_or(false) {
        let data = fs::read(path).unwrap_or_else(|e| fail(&format!("{}: {}", path.display(), e)));
        let b = decode_pbc(&data).unwrap_or_else(|e| fail(&format!("{}: {}", path.display(), e)));
        let root = path.parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
        return (b, root, None);
    }
    let (root, entry, m) = resolve_entry(path).unwrap_or_else(|e| fail(&e));
    let b = collect_bundle(&entry).unwrap_or_else(|e| fail(&e));
    (b, root, m)
}

fn cmd_run(args: &[String]) {
    let mut opts = Options::default();
    let mut target = PathBuf::from(".");
    let mut shot: Option<PathBuf> = None;
    let mut web: Option<u16> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--web" => {
                // optional port (default 8080)
                match args.get(i + 1).and_then(|v| v.parse::<u16>().ok()) {
                    Some(p) => {
                        web = Some(p);
                        i += 1;
                    }
                    None => web = Some(8080),
                }
            }
            "--screenshot" => {
                i += 1;
                shot = Some(PathBuf::from(args.get(i).unwrap_or_else(|| fail("--screenshot には出力先(.png / .ppm)が必要です"))));
            }
            "--frames" => {
                i += 1;
                opts.max_frames = Some(args.get(i).and_then(|s| s.parse().ok()).unwrap_or_else(|| fail("--frames には数値が必要です")));
            }
            "--script" => {
                i += 1;
                let f = args.get(i).unwrap_or_else(|| fail("--script にはファイル名が必要です"));
                opts.script = Some(fs::read_to_string(f).unwrap_or_else(|e| fail(&format!("{}: {}", f, e))));
            }
            "--fast" => opts.fast = true,
            "--gfx-log" => opts.gfx_log = true,
            "--no-watchdog" => opts.watchdog = false,
            "--warn-cycles" => opts.warn_cycles = true,
            s if s.starts_with("--") => fail(&format!("不明なオプション: {}", s)),
            s => target = PathBuf::from(s),
        }
        i += 1;
    }
    let (bundle, root, m) = load_bundle(&target);
    opts.data_dir = root.join(".pocbc");
    if let Some(m) = &m {
        opts.screen = m.screen;
    }
    if let Some(port) = web {
        run_web(bundle, m, &opts, port);
    }
    // run on a big stack so that recursion up to depth 2000 is safe
    let h = std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || {
            let out = Box::new(std::io::stdout());
            let mut it = match Interp::new(bundle, opts, out) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("{}", e);
                    return 1;
                }
            };
            let r = it.run();
            if let Some(p) = &shot {
                let data = if p.extension().map(|e| e == "ppm").unwrap_or(false) { it.composed_frame().to_ppm() } else { it.composed_frame().to_png() };
                if let Err(e) = fs::write(p, data) {
                    eprintln!("{}: {}", p.display(), e);
                }
            }
            match r {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{}", e);
                    1
                }
            }
        })
        .unwrap();
    let code = h.join().unwrap_or(1);
    exit(code);
}

fn out_arg(args: &[String]) -> (PathBuf, Option<PathBuf>) {
    let mut target = PathBuf::from(".");
    let mut out = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-o" {
            i += 1;
            out = Some(PathBuf::from(args.get(i).unwrap_or_else(|| fail("-o には出力先が必要です"))));
        } else {
            target = PathBuf::from(&args[i]);
        }
        i += 1;
    }
    (target, out)
}

fn cmd_build(args: &[String]) {
    let (target, out) = out_arg(args);
    let (root, entry, m) = resolve_entry(&target).unwrap_or_else(|e| fail(&e));
    let bundle = collect_bundle(&entry).unwrap_or_else(|e| fail(&e));
    // verify that everything loads (syntax, USE cycles, name collisions)
    pocbc_core::interp::Interp::new(bundle.clone(), Options::default(), Box::new(std::io::sink())).unwrap_or_else(|e| fail(&e));
    let name = m.as_ref().map(|m| m.name.clone()).unwrap_or_else(|| entry.file_stem().unwrap().to_string_lossy().to_string());
    let out = out.unwrap_or_else(|| root.join("build").join(format!("{}.pbc", name)));
    if let Some(p) = out.parent() {
        fs::create_dir_all(p).unwrap_or_else(|e| fail(&e.to_string()));
    }
    let data = encode_pbc(&bundle, m.as_ref()).unwrap_or_else(|e| fail(&e));
    fs::write(&out, &data).unwrap_or_else(|e| fail(&e.to_string()));
    println!("{} を生成しました ({} バイト)", out.display(), data.len());
}

fn cmd_pack(args: &[String]) {
    let (target, out) = out_arg(args);
    let (root, _entry, m) = resolve_entry(&target).unwrap_or_else(|e| fail(&e));
    let name = m.map(|m| m.name).unwrap_or_else(|| "project".into());
    let mut files = Vec::new();
    collect_files(&root, &root, &mut files).unwrap_or_else(|e| fail(&e));
    let out = out.unwrap_or_else(|| root.join("build").join(format!("{}.zip", name)));
    if let Some(p) = out.parent() {
        fs::create_dir_all(p).unwrap_or_else(|e| fail(&e.to_string()));
    }
    let zip = make_zip(&files);
    fs::write(&out, zip).unwrap_or_else(|e| fail(&e.to_string()));
    println!("{} を書き出しました ({} ファイル)", out.display(), files.len());
}

fn cmd_dump(args: &[String]) {
    let f = args.first().unwrap_or_else(|| fail("使い方: pocbc dump <x.pbc>"));
    let data = fs::read(f).unwrap_or_else(|e| fail(&format!("{}: {}", f, e)));
    print!("{}", pocbc_core::bytecode::dump(&data).unwrap_or_else(|e| fail(&format!("{}: {}", f, e))));
}

fn cmd_android(args: &[String]) {
    let mut target = PathBuf::from(".");
    let mut out: Option<PathBuf> = None;
    let mut jnilibs: Option<PathBuf> = None;
    let mut build: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                i += 1;
                out = Some(PathBuf::from(args.get(i).unwrap_or_else(|| fail("-o には出力先が必要です"))));
            }
            "--jnilibs" => {
                i += 1;
                jnilibs = Some(PathBuf::from(args.get(i).unwrap_or_else(|| fail("--jnilibs にはディレクトリが必要です"))));
            }
            "--build" => {
                i += 1;
                let b = args.get(i).unwrap_or_else(|| fail("--build には debug か release が必要です"));
                if b != "debug" && b != "release" {
                    fail("--build には debug か release を指定してください");
                }
                build = Some(b.clone());
            }
            s if s.starts_with('-') => fail(&format!("不明なオプション: {}", s)),
            s => target = PathBuf::from(s),
        }
        i += 1;
    }
    let (root, entry, m) = resolve_entry(&target).unwrap_or_else(|e| fail(&e));
    let m = m.unwrap_or_else(|| fail("pocbc android にはプロジェクトディレクトリ(pocketbasic.toml)を指定してください"));
    let bundle = collect_bundle(&entry).unwrap_or_else(|e| fail(&e));
    pocbc_core::interp::Interp::new(bundle.clone(), Options::default(), Box::new(std::io::sink())).unwrap_or_else(|e| fail(&e));
    let out = out.unwrap_or_else(|| root.join("build").join("android"));
    let opts = pocbc_core::androidgen::Options { out: out.clone(), jnilibs };
    println!("{}", pocbc_core::androidgen::generate(&root, &m, &bundle, &opts).unwrap_or_else(|e| fail(&e)));
    if let Some(kind) = build {
        let task = if kind == "release" { "assembleRelease" } else { "assembleDebug" };
        println!("gradle {} を実行します…", task);
        let st = std::process::Command::new("gradle").arg(task).current_dir(&out).status().unwrap_or_else(|e| fail(&format!("gradle を起動できません: {}(Gradle 8.x と Android SDK が必要です)", e)));
        if !st.success() {
            exit(st.code().unwrap_or(1));
        }
        println!("APK: {}", out.join(format!("app/build/outputs/apk/{}", kind)).display());
    } else {
        println!("次: cd {} && gradle assembleDebug", out.display());
    }
}

fn cmd_icon(args: &[String]) {
    let mut target = PathBuf::from(".");
    let mut force = false;
    let mut size: i64 = 512;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--force" => force = true,
            "--size" => {
                i += 1;
                size = args.get(i).and_then(|v| v.parse().ok()).filter(|v| (48..=1024).contains(v)).unwrap_or_else(|| fail("--size には 48〜1024 の数値が必要です"));
            }
            s if s.starts_with('-') => fail(&format!("不明なオプション: {}", s)),
            s => target = PathBuf::from(s),
        }
        i += 1;
    }
    let (root, _entry, m) = resolve_entry(&target).unwrap_or_else(|e| fail(&e));
    let m = m.unwrap_or_else(|| fail("pocbc icon にはプロジェクトディレクトリ(pocketbasic.toml)を指定してください"));
    let out = root.join("assets/icon.png");
    if out.exists() && !force {
        fail(&format!("{} は既に存在します(上書きするには --force)", out.display()));
    }
    fs::create_dir_all(root.join("assets")).unwrap_or_else(|e| fail(&e.to_string()));
    fs::write(&out, pocbc_core::gfx::default_icon(&m.name, size).to_png()).unwrap_or_else(|e| fail(&e.to_string()));
    println!("{} を作成しました({}x{})。好きな画像に差し替えて、pocketbasic.toml に次を追加してください:\n  icon = \"assets/icon.png\"", out.display(), size, size);
}

/// Play in the browser: the program runs on the host layer, this thread relays its output.
fn run_web(bundle: pocbc_core::interp::Bundle, m: Option<Manifest>, opts: &Options, port: u16) -> ! {
    let img = encode_pbc(&bundle, m.as_ref()).unwrap_or_else(|e| fail(&e));
    let (w, h) = m.as_ref().map(|m| (m.screen.0 as i32, m.screen.1 as i32)).unwrap_or((360, 640));
    let dir = opts.data_dir.to_string_lossy().to_string();
    let srv = pocbc_core::web::spawn(&img, &dir, w, h, port).unwrap_or_else(|e| fail(&format!("サーバーを起動できません(ポート {}): {}", port, e)));
    println!("http://127.0.0.1:{}/ をブラウザで開いてください(Ctrl+C で終了)", srv.port);
    loop {
        print!("{}", srv.take_log());
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let st = srv.status();
        if st != pocbc_core::ffi::STATUS_RUNNING {
            print!("{}", srv.take_log());
            let code = if st == pocbc_core::ffi::STATUS_ERROR {
                eprintln!("{}", srv.error());
                1
            } else {
                0
            };
            // leave the page a moment to show the final frame / status
            std::thread::sleep(std::time::Duration::from_millis(500));
            srv.shutdown();
            exit(code);
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

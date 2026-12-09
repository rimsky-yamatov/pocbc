//! Integration tests: golden-file cases + CLI behaviour.
use pocbc_core::interp::Options;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_pocbc")
}

fn tmpdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pocbc-test-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn golden_cases() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let mut n = 0;
    for e in fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map(|x| x != "pbas").unwrap_or(true) {
            continue;
        }
        let src = fs::read_to_string(&p).unwrap();
        let opts = Options { fast: true, data_dir: tmpdir("golden"), ..Options::default() };
        let res = pocbc_core::run_source(&src, opts);
        let (out, err) = match res {
            Ok(o) => (o, None),
            Err((o, e)) => (o, Some(e)),
        };
        let exp_out = fs::read_to_string(p.with_extension("out")).unwrap_or_default();
        assert_eq!(out, exp_out, "stdout mismatch in {}", p.display());
        let exp_err = fs::read_to_string(p.with_extension("err")).ok();
        assert_eq!(err.map(|e| e.trim().to_string()), exp_err.map(|e| e.trim().to_string()), "error mismatch in {}", p.display());
        n += 1;
    }
    assert!(n >= 5, "expected golden cases, found {}", n);
}

#[test]
fn cli_new_run_build_pack() {
    let d = tmpdir("cli");
    let run = |args: &[&str], cwd: &Path| Command::new(bin()).args(args).current_dir(cwd).output().unwrap();
    assert!(run(&["new", "demo"], &d).status.success());
    let proj = d.join("demo");
    assert!(proj.join("pocketbasic.toml").is_file() && proj.join("src/main.pbas").is_file());
    let o = run(&["run", "--fast"], &proj);
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("HELLO, POCKETBASIC!"));
    let o = run(&["build"], &proj);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let pbc = proj.join("build/demo.pbc");
    let bytes = fs::read(&pbc).unwrap();
    assert_eq!(&bytes[..4], b"PBC1");
    let o = run(&["run", "--fast", pbc.to_str().unwrap()], &proj);
    assert!(String::from_utf8_lossy(&o.stdout).contains("HELLO, POCKETBASIC!"));
    let o = run(&["pack"], &proj);
    assert!(o.status.success());
    assert_eq!(&fs::read(proj.join("build/demo.zip")).unwrap()[..2], b"PK");
}

#[test]
fn cli_use_project_and_errors() {
    let proj = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/projects/usedemo");
    let tmp = tmpdir("use");
    // copy to temp so .pocbc data does not pollute the repo
    for rel in ["pocketbasic.toml", "src/main.pbas", "src/util.pbas"] {
        let to = tmp.join(rel);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(proj.join(rel), to).unwrap();
    }
    let o = Command::new(bin()).args(["run", "--fast"]).arg(&tmp).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(out.starts_with("5\t0\t120\tBAT\t50\n"), "{}", out);
    assert!(out.contains("BEST=42"));
    // name collision is a build error naming both files
    fs::write(tmp.join("src/a.pbas"), "COMMON DEF F%()\nRETURN 1\nEND\n").unwrap();
    fs::write(tmp.join("src/b.pbas"), "COMMON DEF F%()\nRETURN 2\nEND\n").unwrap();
    fs::write(tmp.join("src/main.pbas"), "USE \"a.pbas\"\nUSE \"b.pbas\"\nDEF MAIN\nEND\n").unwrap();
    let o = Command::new(bin()).arg("build").arg(&tmp).output().unwrap();
    assert!(!o.status.success());
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("a.pbas:1") && e.contains("b.pbas:1"), "{}", e);
    // circular USE
    fs::write(tmp.join("src/a.pbas"), "USE \"main.pbas\"\n").unwrap();
    fs::write(tmp.join("src/b.pbas"), "\n").unwrap();
    let o = Command::new(bin()).arg("build").arg(&tmp).output().unwrap();
    assert!(String::from_utf8_lossy(&o.stderr).contains("循環"));
}

#[test]
fn frame_limit_and_watchdog() {
    let src = "DEF MAIN\n WHILE TRUE\n VSYNC 1\n WEND\nEND\n";
    let opts = Options { fast: true, max_frames: Some(5), data_dir: tmpdir("fl"), ..Options::default() };
    assert!(pocbc_core::run_source(src, opts).is_ok());
}

#[test]
fn syntax_error_reports_line() {
    let r = pocbc_core::run_source("PRINT 1\nIF THEN\n", Options::default());
    let e = r.unwrap_err().1;
    assert!(e.starts_with("main.pbas:2:") && e.contains("構文エラー"), "{}", e);
}

#[test]
fn warn_cycles_flag() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases/cycle.pbas");
    let o = Command::new(bin()).args(["run", "--fast", "--warn-cycles"]).arg(&case).output().unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("循環参照"));
    let o = Command::new(bin()).args(["run", "--fast"]).arg(&case).output().unwrap();
    assert!(!String::from_utf8_lossy(&o.stderr).contains("循環参照"));
}

#[test]
fn script_drives_touch_and_lifecycle() {
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let src = fs::read_to_string(ex.join("lifecycle.pbas")).unwrap();
    let script = fs::read_to_string(ex.join("lifecycle.script")).unwrap();
    let opts = Options { fast: true, script: Some(script), data_dir: tmpdir("script"), ..Options::default() };
    let out = pocbc_core::run_source(&src, opts).unwrap();
    assert_eq!(
        out,
        "TAP\t1\tAT\t100\t200\nRELEASED\nPAUSE: saved\nRESUME: restored =\t1\nTAP\t2\tAT\t5\t6\nBACK pressed\n"
    );
}

#[test]
fn script_parse_errors() {
    assert!(pocbc_core::script::parse("3 down 0 1 2\n' c\n5 up 0\n").is_ok());
    assert!(pocbc_core::script::parse("x down 0 1 2").is_err());
    assert!(pocbc_core::script::parse("1 down 11 0 0").unwrap_err().contains("0〜9"));
    assert!(pocbc_core::script::parse("1 jump").unwrap_err().contains("不明"));
}

#[test]
fn screenshot_renders_shapes() {
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/ball.pbas");
    let d = tmpdir("shot");
    let ppm = d.join("s.ppm");
    let o = Command::new(bin()).args(["run", "--fast", "--frames", "30", "--screenshot"]).arg(&ppm).arg(&ex).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let data = fs::read(&ppm).unwrap();
    let header = b"P6\n360 640\n255\n";
    assert!(data.starts_with(header));
    let px = |x: usize, y: usize| {
        let o = header.len() + (y * 360 + x) * 3;
        [data[o], data[o + 1], data[o + 2]]
    };
    // after 30 frames the ball (start 180,100 / speed 3,4) is at (270,220)
    assert_eq!(px(270, 220), [255, 255, 255]);
    assert_eq!(px(10, 300), [0, 0, 0]);
    let png = d.join("s.png");
    Command::new(bin()).args(["run", "--fast", "--frames", "2", "--screenshot"]).arg(&png).arg(&ex).output().unwrap();
    assert_eq!(&fs::read(&png).unwrap()[1..4], b"PNG");
}

#[test]
fn bytecode_roundtrip_all_sources() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut n = 0;
    for dir in ["tests/cases", "examples"] {
        for e in fs::read_dir(root.join(dir)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x != "pbas").unwrap_or(true) {
                continue;
            }
            let src = fs::read_to_string(&p).unwrap();
            let ast = pocbc_core::parser::parse(&src).unwrap_or_else(|e| panic!("{}: {}", p.display(), e));
            let img = pocbc_core::bytecode::encode(&[("main.pbas".to_string(), ast.clone())], "meta");
            let back = pocbc_core::bytecode::decode(&img).unwrap_or_else(|e| panic!("{}: {}", p.display(), e));
            assert_eq!(format!("{:?}", back.modules[0].1), format!("{:?}", ast), "roundtrip differs for {}", p.display());
            assert_eq!(back.meta, "meta");
            n += 1;
        }
    }
    assert!(n >= 8);
}

#[test]
fn pbc_has_no_source_and_runs_identically() {
    let d = tmpdir("pbc");
    let proj = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/projects/usedemo");
    for rel in ["pocketbasic.toml", "src/main.pbas", "src/util.pbas"] {
        let to = d.join(rel);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(proj.join(rel), to).unwrap();
    }
    let run = |args: &[&str]| Command::new(bin()).args(args).current_dir(&d).output().unwrap();
    assert!(run(&["build", "-o", "app.pbc"]).status.success());
    let img = fs::read(d.join("app.pbc")).unwrap();
    assert_eq!(&img[..4], b"PBC1");
    assert!(["PRINT", "CATCH", "ENDTRY", "USE \""].iter().all(|k| !String::from_utf8_lossy(&img).contains(k)), "source text must not be embedded");
    let from_src = run(&["run", "--fast", "."]);
    let from_pbc = run(&["run", "--fast", "app.pbc"]);
    assert!(from_src.status.success() && from_pbc.status.success());
    assert_eq!(from_src.stdout, from_pbc.stdout);
    let dump = run(&["dump", "app.pbc"]);
    let t = String::from_utf8_lossy(&dump.stdout).to_string();
    assert!(t.contains("DEF MAIN") && t.contains("DEF CLAMP%") && t.contains("util.pbas"), "{}", t);
    // corrupt images are rejected, not crashed on
    let mut bad = img.clone();
    bad.truncate(img.len() / 2);
    fs::write(d.join("bad.pbc"), &bad).unwrap();
    let o = run(&["run", "bad.pbc"]);
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("壊れた"));
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let p = e.unwrap().path();
        let t = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &t);
        } else {
            fs::copy(&p, &t).unwrap();
        }
    }
}

#[test]
fn examples_match_expected_output() {
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut n = 0;
    for e in fs::read_dir(ex.join("expected")).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_stem().unwrap().to_string_lossy().to_string();
        if name == "tapbubbles" || name == "calculator" || name == "uidemo" || name == "callbacks" {
            continue; // project examples with their own tests
        }
        let src = fs::read_to_string(ex.join(format!("{}.pbas", name))).unwrap();
        let opts = Options { fast: true, data_dir: tmpdir("ex"), ..Options::default() };
        let out = pocbc_core::run_source(&src, opts).unwrap_or_else(|e| panic!("{}: {:?}", name, e));
        assert_eq!(out, fs::read_to_string(&p).unwrap(), "example {}", name);
        n += 1;
    }
    assert!(n >= 7);
}

#[test]
fn example_shapes_runs() {
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/shapes.pbas");
    let d = tmpdir("shapes");
    let png = d.join("shapes.png");
    let o = Command::new(bin()).args(["run", "--fast", "--frames", "1", "--screenshot"]).arg(&png).arg(&ex).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(fs::metadata(&png).unwrap().len() > 1000);
}

#[test]
fn example_tapbubbles_project() {
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/tapbubbles");
    let d = tmpdir("tapb");
    copy_dir(&ex, &d);
    let expected = fs::read_to_string(ex.parent().unwrap().join("expected/tapbubbles.out")).unwrap();
    let run = || Command::new(bin()).args(["run", "--fast", "--frames", "600", "--script", "input.script"]).current_dir(&d).output().unwrap();
    let o = run();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), expected);
    // best score is persisted through PREF and loaded on the next run
    assert!(d.join(".pocbc/pref.txt").is_file());
    let again = run();
    assert!(String::from_utf8_lossy(&again.stdout).starts_with("START BEST\t30\n"), "{}", String::from_utf8_lossy(&again.stdout));
    // builds to .pbc too
    assert!(Command::new(bin()).arg("build").current_dir(&d).output().unwrap().status.success());
}

#[test]
fn android_project_generation() {
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/tapbubbles");
    let d = tmpdir("android");
    copy_dir(&ex, &d);
    fs::create_dir_all(d.join("assets")).unwrap();
    fs::write(d.join("assets/tap.txt"), "asset").unwrap();
    // fake prebuilt runtime libraries
    let libs = d.join("libs/arm64-v8a");
    fs::create_dir_all(&libs).unwrap();
    fs::write(libs.join("libpocbc_core.so"), b"\x7fELF").unwrap();
    let o = Command::new(bin()).args(["android", "--jnilibs"]).arg(d.join("libs")).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let out = d.join("build/android");
    let gradle = fs::read_to_string(out.join("app/build.gradle.kts")).unwrap();
    assert!(gradle.contains("applicationId = \"com.example.tapbubbles\"") && gradle.contains("versionCode = 200"));
    let manifest = fs::read_to_string(out.join("app/src/main/AndroidManifest.xml")).unwrap();
    assert!(manifest.contains("android:screenOrientation=\"portrait\""));
    let pbc = fs::read(out.join("app/src/main/assets/app.pbc")).unwrap();
    assert_eq!(&pbc[..4], b"PBC1");
    assert_eq!(fs::read_to_string(out.join("app/src/main/assets/tap.txt")).unwrap(), "asset");
    assert!(out.join("app/src/main/jniLibs/arm64-v8a/libpocbc_core.so").is_file());
    // no template placeholder may survive
    for rel in ["app/build.gradle.kts", "app/src/main/AndroidManifest.xml", "app/src/main/res/values/strings.xml", "app/src/main/res/values/pocbc.xml"] {
        assert!(!fs::read_to_string(out.join(rel)).unwrap().contains("{{"), "{}", rel);
    }
    // the generated app runs on the host layer: its pbc is the same image `run` accepts
    let o = Command::new(bin()).args(["run", "--fast", "--frames", "600", "--script", "input.script"]).arg(out.join("app/src/main/assets/app.pbc")).current_dir(&d).output().unwrap();
    assert!(String::from_utf8_lossy(&o.stdout).contains("GAMEOVER\t30"), "{}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn android_helpers_and_bad_ids() {
    use pocbc_core::androidgen::*;
    assert!(valid_application_id("com.example.app") && valid_application_id("a.b_c"));
    assert!(!valid_application_id("app") && !valid_application_id("com.1abc") && !valid_application_id("com..x") && !valid_application_id("com.ex-ample.app"));
    assert_eq!(version_code("0.1.0").unwrap(), 100);
    assert_eq!(version_code("1.2.3").unwrap(), 10203);
    assert_eq!(version_code("0.0.0").unwrap(), 1);
    assert!(version_code("beta").is_err());
    assert_eq!(orientation("landscape"), "landscape");
    assert_eq!(orientation("auto"), "fullSensor");
    assert_eq!(orientation("portrait"), "portrait");
    // invalid id is rejected by the CLI
    let d = tmpdir("androidbad");
    let o = Command::new(bin()).args(["new", "p"]).current_dir(&d).output().unwrap();
    assert!(o.status.success());
    let toml = d.join("p/pocketbasic.toml");
    let t = fs::read_to_string(&toml).unwrap().replace("com.example.p", "notvalid");
    fs::write(&toml, t).unwrap();
    let o = Command::new(bin()).arg("android").current_dir(d.join("p")).output().unwrap();
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("applicationId"));
}

#[test]
fn kotlin_bridge_matches_native_exports() {
    // every `external fun` in NativeBridge.kt must have a JNI export in ffi.rs with the same arity
    let kt = include_str!("../android/template/app/src/main/kotlin/dev/pocbc/runtime/NativeBridge.kt");
    let rs = include_str!("../src/ffi.rs");
    let mut n = 0;
    for line in kt.lines().filter(|l| l.contains("external fun")) {
        let name = line.split("external fun ").nth(1).unwrap().split('(').next().unwrap();
        let params = line.split('(').nth(1).unwrap().split(')').next().unwrap();
        let kt_arity = if params.trim().is_empty() { 0 } else { params.split(',').count() };
        let sym = format!("Java_dev_pocbc_runtime_NativeBridge_{}", name);
        let at = rs.find(&format!("jni!({},", sym)).unwrap_or_else(|| panic!("missing JNI export {}", sym));
        let sig = &rs[at..at + rs[at..].find("->").unwrap()];
        // (env, cls, a: T, b: U ...): count the typed parameters after `cls`
        let rs_params = sig.split(", cls").nth(1).unwrap().trim_start_matches(',').trim();
        let rs_arity = if rs_params.trim_start_matches(')').trim().is_empty() { 0 } else { rs_params.matches(':').count() };
        assert_eq!(kt_arity, rs_arity, "arity mismatch for {}", name);
        n += 1;
    }
    assert_eq!(n, 16);
}

#[test]
fn tetris_logic_module() {
    // tests/projects/tetrislogic/main.pbas exercises examples/tetris/src/logic.pbas (rotation, collision, locking, line clears)
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = tmpdir("tetrislogic");
    fs::create_dir_all(d.join("src")).unwrap();
    fs::copy(root.join("tests/projects/tetrislogic/pocketbasic.toml"), d.join("pocketbasic.toml")).unwrap();
    fs::copy(root.join("tests/projects/tetrislogic/src/main.pbas"), d.join("src/main.pbas")).unwrap();
    fs::copy(root.join("examples/tetris/src/logic.pbas"), d.join("src/logic.pbas")).unwrap();
    let o = Command::new(bin()).args(["run", "--fast"]).arg(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), fs::read_to_string(root.join("tests/projects/tetrislogic/expected.out")).unwrap());
}

#[test]
fn tetris_example_plays_with_a_fixed_seed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = tmpdir("tetris");
    copy_dir(&root.join("examples/tetris"), &d);
    fs::create_dir_all(d.join(".pocbc")).unwrap();
    fs::write(d.join(".pocbc/pref.txt"), "seed\tI\t7\n").unwrap();
    let o = Command::new(bin()).args(["run", "--fast", "--frames", "120", "--script", "input.script"]).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // 14 hard drops in the spawn column top out the stack; the next tap restarts
    assert_eq!(String::from_utf8_lossy(&o.stdout), "START\nGAMEOVER\t210\nSTART\n");
    assert!(fs::read_to_string(d.join(".pocbc/pref.txt")).unwrap().contains("best\tI\t210"));
}

#[test]
fn namespaced_commands_without_parentheses() {
    let d = tmpdir("nscmd");
    fs::create_dir_all(d.join("src")).unwrap();
    fs::write(d.join("pocketbasic.toml"), "[app]\nname = \"n\"\nentry = \"src/main.pbas\"\n").unwrap();
    fs::write(d.join("src/util.pbas"), "COMMON DEF SHOW(A%, B$)\n PRINT \"SHOW\", A%, B$\nEND\nCOMMON DEF FILL(X%[], V%)\n FOR I% = 0 TO LEN(X%) - 1\n X%[I%] = V%\n NEXT\nEND\n").unwrap();
    fs::write(
        d.join("src/main.pbas"),
        "USE \"util.pbas\" AS U\nSTRUCT P\n HP%\nENDSTRUCT\nDEF MAIN\n DIM A%[3]\n VAR E AS P\n U.SHOW 1, \"A\"\n U.SHOW(2, \"B\")\n U.FILL A%, 7\n E.HP% = 5\n E.HP% += 1\n PRINT JOIN$(A%, \",\"), E.HP%\nEND\n",
    )
    .unwrap();
    let o = Command::new(bin()).args(["run", "--fast"]).arg(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "SHOW\t1\tA\nSHOW\t2\tB\n7,7,7\t6\n");
}

#[test]
fn launcher_icons() {
    use pocbc_core::androidgen::{icon_for, png_size};
    use pocbc_core::project::{parse_manifest, Manifest};
    let d = tmpdir("icon");
    let gen = |name: &str| -> Vec<u8> { pocbc_core::gfx::default_icon(name, 192).to_png() };
    // default icon: a square PNG whose colour depends on the name
    let (a, src) = icon_for(&d, &Manifest::default()).unwrap();
    assert_eq!(png_size(&a).unwrap(), (192, 192));
    assert!(src.contains("自動生成"));
    assert_ne!(gen("Alpha"), gen("Bravo"));
    // custom icon: validated, not decoded
    fs::create_dir_all(d.join("assets")).unwrap();
    let m = parse_manifest("[app]\nname = \"x\"\nicon = \"assets/i.png\"\n").unwrap();
    assert_eq!(m.icon.as_deref(), Some("assets/i.png"));
    assert!(icon_for(&d, &m).unwrap_err().contains("読めません"));
    fs::write(d.join("assets/i.png"), b"GIF89a-not-a-png-file-at-all-xxxxxxxxxxxxxxxxx").unwrap();
    assert!(icon_for(&d, &m).unwrap_err().contains("PNG"));
    let wide = pocbc_core::gfx::Framebuffer::new(256, 128).to_png();
    fs::write(d.join("assets/i.png"), &wide).unwrap();
    assert!(icon_for(&d, &m).unwrap_err().contains("正方形"));
    let tiny = pocbc_core::gfx::Framebuffer::new(32, 32).to_png();
    fs::write(d.join("assets/i.png"), &tiny).unwrap();
    assert!(icon_for(&d, &m).unwrap_err().contains("48"));
    let ok = pocbc_core::gfx::Framebuffer::new(256, 256).to_png();
    fs::write(d.join("assets/i.png"), &ok).unwrap();
    assert!(icon_for(&d, &m).unwrap().1.contains("256px"));
    // unsafe paths in the manifest are rejected
    for bad in ["../x.png", "/etc/x.png", "a\\\\b.png"] {
        assert!(parse_manifest(&format!("[app]\nicon = \"{}\"\n", bad)).is_err(), "{}", bad);
    }
}

#[test]
fn android_project_has_launcher_icon() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = tmpdir("androidicon");
    copy_dir(&root.join("examples/tetris"), &d);
    // the example declares icon = "assets/icon.png"; it must become a mipmap and not an asset
    let o = Command::new(bin()).args(["android"]).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let out = d.join("build/android/app/src/main");
    let icon = fs::read(out.join("res/mipmap-xxxhdpi/ic_launcher.png")).unwrap();
    assert_eq!(icon, fs::read(d.join("assets/icon.png")).unwrap());
    assert!(!out.join("assets/icon.png").exists());
    let manifest = fs::read_to_string(out.join("AndroidManifest.xml")).unwrap();
    assert!(manifest.contains("android:icon=\"@mipmap/ic_launcher\"") && manifest.contains("android:roundIcon=\"@mipmap/ic_launcher\""));
    // without an icon key a default one is generated
    let toml = fs::read_to_string(d.join("pocketbasic.toml")).unwrap().replace("icon = \"assets/icon.png\"\n", "");
    fs::write(d.join("pocketbasic.toml"), toml).unwrap();
    let o = Command::new(bin()).args(["android"]).current_dir(&d).output().unwrap();
    assert!(o.status.success());
    let icon = fs::read(out.join("res/mipmap-xxxhdpi/ic_launcher.png")).unwrap();
    assert_eq!(pocbc_core::androidgen::png_size(&icon).unwrap(), (192, 192));
    // `pocbc icon` refuses to overwrite without --force
    let o = Command::new(bin()).args(["icon"]).current_dir(&d).output().unwrap();
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("--force"));
    assert!(Command::new(bin()).args(["icon", "--force"]).current_dir(&d).output().unwrap().status.success());
}

#[test]
fn tetris_keyboard_matches_touch() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = tmpdir("tetriskeys");
    copy_dir(&root.join("examples/tetris"), &d);
    fs::create_dir_all(d.join(".pocbc")).unwrap();
    fs::write(d.join(".pocbc/pref.txt"), "seed\tI\t7\n").unwrap();
    let mut script = String::new();
    for i in 0..14 {
        script.push_str(&format!("{} key SPACE\n", 2 + i * 2));
    }
    fs::write(d.join("keys.script"), script).unwrap();
    let o = Command::new(bin()).args(["run", "--fast", "--frames", "120", "--script", "keys.script"]).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // Space hard-drops exactly like tapping the board, so the run matches the touch-driven one
    assert_eq!(String::from_utf8_lossy(&o.stdout), "START\nGAMEOVER\t210\nSTART\n");
}

#[test]
fn run_web_serves_over_the_cli() {
    use std::io::{BufRead, BufReader, Read, Write};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = tmpdir("cliweb");
    copy_dir(&root.join("examples/tapbubbles"), &d);
    let mut child = Command::new(bin()).args(["run", "--web", "0"]).current_dir(&d).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    // "http://127.0.0.1:PORT/ をブラウザで開いてください..."
    let port: u16 = line.trim_start_matches("http://127.0.0.1:").split('/').next().unwrap().parse().unwrap();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "GET /info HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    child.kill().unwrap();
    assert!(resp.contains("\"w\":360") && resp.contains("\"h\":640"), "{}", resp);
}

#[test]
fn toml_screen_sets_the_initial_resolution() {
    let d = tmpdir("screen");
    fs::create_dir_all(d.join("src")).unwrap();
    fs::write(d.join("pocketbasic.toml"), "[app]\nname = \"s\"\nscreen = [200, 120]\nentry = \"src/main.pbas\"\n").unwrap();
    fs::write(d.join("src/main.pbas"), "DEF MAIN\n GFILL 0, 0, 199, 119, #RED\n VSYNC 1\nEND\n").unwrap();
    let ppm = d.join("s.ppm");
    let o = Command::new(bin()).args(["run", "--fast", "--screenshot"]).arg(&ppm).arg(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(fs::read(&ppm).unwrap().starts_with(b"P6\n200 120\n255\n"));
}

#[test]
fn gprint_scale_enlarges_text() {
    let d = tmpdir("gprintscale");
    let src = d.join("m.pbas");
    // "I" is ".###." on its first row: with scale 4 that is x = 4..15, y = 0..3
    fs::write(&src, "XSCREEN 40, 40\nGPRINT 0, 0, \"I\", #RED, 4\nVSYNC 1\n").unwrap();
    let ppm = d.join("s.ppm");
    let o = Command::new(bin()).args(["run", "--fast", "--screenshot"]).arg(&ppm).arg(&src).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let data = fs::read(&ppm).unwrap();
    let header = b"P6\n40 40\n255\n";
    let px = |x: usize, y: usize| {
        let o = header.len() + (y * 40 + x) * 3;
        [data[o], data[o + 1], data[o + 2]]
    };
    assert_eq!(px(8, 1), [255, 0, 0]);
    assert_eq!(px(15, 3), [255, 0, 0]);
    assert_eq!(px(2, 1), [0, 0, 0]);
    assert_eq!(px(16, 1), [0, 0, 0]);
}

#[test]
fn calculator_evaluator() {
    // precedence, right-associative ^, unary minus, %, functions and every error path of calc.pbas
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = tmpdir("calclogic");
    fs::create_dir_all(d.join("src")).unwrap();
    fs::copy(root.join("tests/projects/calclogic/pocketbasic.toml"), d.join("pocketbasic.toml")).unwrap();
    fs::copy(root.join("tests/projects/calclogic/src/main.pbas"), d.join("src/main.pbas")).unwrap();
    fs::copy(root.join("examples/calculator/src/calc.pbas"), d.join("src/calc.pbas")).unwrap();
    let o = Command::new(bin()).args(["run", "--fast"]).arg(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert_eq!(out, fs::read_to_string(root.join("tests/projects/calclogic/expected.out")).unwrap());
    for line in ["2^3^2\t=\t512", "-2^2\t=\t-4", "0.1+0.2\t=\t0.3", "1/0\tERR\t1001\tDIV0", "2*(3\tERR\t1001\tPAREN", "SQRT(-1)\tERR\t1001\tDOMAIN"] {
        assert!(out.contains(line), "missing {:?}", line);
    }
}

#[test]
fn calculator_touch_session() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = tmpdir("calctouch");
    copy_dir(&root.join("examples/calculator"), &d);
    let o = Command::new(bin()).args(["run", "--fast", "--frames", "400", "--script", "input.script"]).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), fs::read_to_string(root.join("examples/expected/calculator.out")).unwrap());
}

#[test]
fn calculator_keyboard_session() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = tmpdir("calckeys");
    copy_dir(&root.join("examples/calculator"), &d);
    // 12+3*4<Enter>  then  +1<Backspace>2=  then  x  (multiply)  and C
    let keys = ["1", "2", "+", "3", "*", "4", "ENTER", "+", "1", "BACKSPACE", "2", "=", "C", "6", "X", "7", "ENTER"];
    let script: String = keys.iter().enumerate().map(|(i, k)| format!("{} key {}\n", 2 + i * 2, k)).collect();
    fs::write(d.join("keys.script"), script).unwrap();
    let o = Command::new(bin()).args(["run", "--fast", "--frames", "60", "--script", "keys.script"]).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "12+3*4\t=\t24\n24+2\t=\t26\n6*7\t=\t42\n");
}

#[test]
fn every_project_example_generates_an_android_app_with_its_icon() {
    // the release workflow builds an APK for each of these
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (name, id) in [("tapbubbles", "com.example.tapbubbles"), ("tetris", "com.example.tetris"), ("calculator", "com.example.calculator"), ("uidemo", "com.example.uidemo")] {
        let d = tmpdir(&format!("apk-{}", name));
        copy_dir(&root.join("examples").join(name), &d);
        let o = Command::new(bin()).arg("android").current_dir(&d).output().unwrap();
        assert!(o.status.success(), "{}: {}", name, String::from_utf8_lossy(&o.stderr));
        let out = d.join("build/android/app");
        assert!(fs::read_to_string(out.join("build.gradle.kts")).unwrap().contains(&format!("applicationId = \"{}\"", id)));
        let icon = fs::read(out.join("src/main/res/mipmap-xxxhdpi/ic_launcher.png")).unwrap();
        assert_eq!(icon, fs::read(d.join("assets/icon.png")).unwrap(), "{} must ship its own icon", name);
        assert_eq!(&fs::read(out.join("src/main/assets/app.pbc")).unwrap()[..4], b"PBC1");
    }
}

#[test]
fn uidemo_session() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = tmpdir("uidemo");
    copy_dir(&root.join("examples/uidemo"), &d);
    let o = Command::new(bin()).args(["run", "--fast", "--frames", "60", "--script", "input.script"]).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert_eq!(out, fs::read_to_string(root.join("examples/expected/uidemo.out")).unwrap());
    // the taps on widgets never reach TOUCH; only the background tap does
    assert_eq!(out.matches("TAP\t").count(), 1);
}

#[test]
fn callbacks_example_session() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = fs::read_to_string(root.join("examples/callbacks.pbas")).unwrap();
    let script = fs::read_to_string(root.join("examples/callbacks.script")).unwrap();
    let opts = Options { fast: true, max_frames: Some(40), script: Some(script), data_dir: tmpdir("cbex"), ..Options::default() };
    let out = pocbc_core::run_source(&src, opts).unwrap();
    assert_eq!(out, fs::read_to_string(root.join("examples/expected/callbacks.out")).unwrap());
}

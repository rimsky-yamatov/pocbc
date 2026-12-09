# pocbc — PocketBasic

**A BASIC-style language for building phone games and tools.**
Write readable, upper-case BASIC, run it in a terminal or a browser, and ship it as an Android app (APK).

[日本語](README.md) · [Docs](docs/index.md) · [Language guide](docs/guide.md) · [Spec v0.3](docs/spec.md) · [UI widgets](docs/ui.md) · [Reference](docs/reference.md) · [Android](android/README.md) · [Examples](examples/README.md)

[![CI](https://github.com/rimsky-yamatov/pocbc/actions/workflows/ci.yml/badge.svg)](https://github.com/rimsky-yamatov/pocbc/actions/workflows/ci.yml)

<p>
<img src="docs/assets/calculator.png" width="150"> <img src="docs/assets/tetris.png" width="150"> <img src="docs/assets/tapbubbles.png" width="150"> <img src="docs/assets/uidemo.png" width="150">
</p>

> The language guide and the UI reference are written in Japanese; the code samples are plain BASIC and easy to follow.

## Features

- **Readable BASIC**: `IF … THEN … ENDIF`, `FOR … NEXT`, `DEF … END`. Types come from name suffixes (`%` integer, `$` string, none = real).
- **Modern enough**: arrays, dictionaries, structs, functions (multiple results, by-reference arguments, default values, recursion), `TRY / CATCH`, modules (`USE`).
- **Built for phones**: touch input, drawing, UI widgets (buttons, labels, text inputs, dialogs), lifecycle events, persistent settings.
- **Instant feedback**: `pocbc run` in a terminal, `pocbc run --web` in a browser (mouse, touch and keyboard).
- **Ship to Android**: `pocbc android` generates a Gradle project; launcher icons are supported.
- **One binary**: written in Rust, no external dependencies.

## Install

Download the archive for your OS from [Releases](https://github.com/rimsky-yamatov/pocbc/releases), unpack it and put `pocbc` (`pocbc.exe` on Windows) on your `PATH`.
Builds are provided for Linux (x86_64 / aarch64), macOS (Intel / Apple Silicon) and Windows (x86_64).

From source (Rust 1.75+):

```
git clone https://github.com/rimsky-yamatov/pocbc && cd pocbc
cargo install --path .
```

## Quick start

```
pocbc new hello
cd hello
pocbc run          # run in the terminal
pocbc run --web    # run in the browser (http://127.0.0.1:8080/)
```

Edit `hello/src/main.pbas` and run again. A first program:

```basic
DEF MAIN
  VAR NAME$ = "WORLD"
  PRINT "HELLO, " + NAME$ + "!"

  UIBUTTON 1, 80, 200, 200, 60, "TAP ME"      ' put a button on the screen
  VAR N% = 0
  WHILE TRUE                                   ' one iteration per frame
    GCLS RGB(20, 20, 40)
    IF UIPRESSED(1) THEN N% += 1 : PRINT "TAPPED", N%
    GPRINT 90, 120, "TAPS: " + STR$(N%), #WHITE, 3
    VSYNC 1                                    ' wait for the next frame
  WEND
END
```

## A taste of the language

```basic
STRUCT ENEMY                          ' structs are value types (copied on assignment)
  X, Y
  HP%
  NAME$
ENDSTRUCT

DEF HIT(REF E AS ENEMY, DMG% = 1)     ' REF = by reference, DMG% has a default
  E.HP% = E.HP% - DMG%
END

DEF MAIN
  VAR E AS ENEMY
  E = ENEMY(10, 20, 5, "SLIME")
  HIT E, 3

  DIM SCORE%{}                        ' dictionary: string keys, insertion order kept
  SCORE%{"ALICE"} = 10
  FOR K$ IN SCORE%
    PRINT K$, SCORE%{K$}
  NEXT

  TRY                                 ' error handling
    PRINT 1 / 0
  CATCH MSG$, CODE%
    PRINT "ERROR", CODE%
  ENDTRY
END
```

## Make an Android app

```
pocbc icon                              # optional: draft assets/icon.png
pocbc android --jnilibs <libs> -o build/android
cd build/android && gradle assembleDebug
```

`<libs>` is the unpacked `pocbc-<version>-android-jniLibs.zip` from the release. You need JDK 17, the Android SDK and Gradle 8.x — see [android/README.md](android/README.md).
Set the launcher icon with `icon = "assets/icon.png"` in `pocketbasic.toml`; without it an icon is generated from the app name.

## Commands

| Command | What it does |
|---|---|
| `pocbc new <name>` | create a project |
| `pocbc run [path]` | run a project, a `.pbas` file or a `.pbc` |
| `pocbc run --web [PORT]` | play in the browser (default 8080) |
| `pocbc build` | write `build/<name>.pbc` |
| `pocbc pack` | zip the project |
| `pocbc android` | generate the Android Gradle project |
| `pocbc icon` | generate a draft launcher icon |
| `pocbc dump <x.pbc>` | show what is inside a `.pbc` |

`run` options: `--frames N` (stop after N frames), `--fast` (don't wait for frames), `--script FILE` (replay touch/keyboard input),
`--screenshot FILE` (save the final screen as PNG), `--warn-cycles`, `--gfx-log`, `--no-watchdog`.

## Examples

See [examples/](examples/README.md): a calculator, Tetris, a bubble-popping game, a UI demo, and short samples of each language feature.

## Status and limits

- Standard library: strings, math, time, arrays, dictionaries, storage (`PREF` / `SAVE`), touch / keyboard / accelerometer, drawing, UI widgets, sound (Android).
- Drawing is a CPU framebuffer; the built-in font covers ASCII only.
- Not implemented yet: sprites (`SPSET` …), iOS, an in-app editor.
- Programs are evaluated from a syntax tree (a `.pbc` is its binary form), not a stack-machine VM.

License: [MIT](LICENSE) · Changelog: [CHANGELOG.md](CHANGELOG.md) · Contributing: [CONTRIBUTING.md](CONTRIBUTING.md)

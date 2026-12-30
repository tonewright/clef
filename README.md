<h1 align="center">Clef</h1>

<p align="center">Read XXMI mod files and inspect draw conditions in Rust.</p>

<p align="center">
  <a href="https://github.com/tonewright/clef/actions/workflows/check.yml"><img src="https://github.com/tonewright/clef/actions/workflows/check.yml/badge.svg?branch=main&amp;event=push" alt="Check Clef"></a>
  <img src="https://img.shields.io/badge/mods-WWMI%20%C2%B7%20ZZMI-d9c08a?labelColor=161920" alt="Reads WWMI and ZZMI mods">
  <img src="https://img.shields.io/badge/Rust-1.95%2B-d9c08a?labelColor=161920" alt="Rust 1.95 or later">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-d9c08a?labelColor=161920" alt="Licence: GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#try-it">Try it</a> ·
  <a href="#install">Install</a> ·
  <a href="#library">Library</a> ·
  <a href="#what-it-reads">What it reads</a> ·
  <a href="#performance">Performance</a> ·
  <a href="docs/DESIGN.md">Design</a>
</p>

Find which key shows a hat, which texture a switch selects or when a draw can run.
Give Clef the mod’s INI files. It returns each draw with a condition that covers all switch
combinations. You can inspect the result without running the game.

Clef follows [the loader’s rules](docs/LOADER.md), including its quirks. If a decision depends on
game data, such as a texture format, Clef asks your application and records the reply.
It keeps a draw if the answer is unknown. Clef opens no files, starts no programs and refuses
requests that exceed its work limits.

## Try it

Run the [example](crates/door/clef/examples/describe.rs) on a WWMI mod. For ZZMI, append `zzmi`.

```sh
git clone https://github.com/tonewright/clef
cd clef
cargo run --release --example describe -- "path/to/a/mod"
```

Here, **H** toggles the hat and **C** switches between red and blue.

```text
Mods\Hat\mod.ini
  part 0: 1500 indices from 0
  part 0: 900 indices from 1500, when hat == 1
  HatRed.dds for texture c6a3d0b6, when colour == 0
  HatBlue.dds for texture c6a3d0b6, when colour != 0
  key H (Cycle): hat = 0, 1
  key C (Cycle): colour = 0, 1
```

## Install

Add Clef and its framework tables to `Cargo.toml`.

```toml
[dependencies]
clef = { git = "https://github.com/tonewright/clef", tag = "v0.2.0" }
xxmi-frameworks = { git = "https://github.com/tonewright/clef", tag = "v0.2.0" }
```

Before 1.0 the interface may change in any minor version, and the [changelog](CHANGELOG.md) says how to move. Clef is not
on crates.io. It needs Rust 1.95 or later. Every change is tested on Windows and Linux, on x86-64.

## Library

In this smaller mod, the hat draw uses **900 indices** when `hat` is 1 and disappears
when `hat` is 0. One call to `Mod::ask` covers both states.

<details>
<summary><strong>Try it in Rust</strong> · Check when the hat appears</summary>

Paste this into `src/main.rs` and run `cargo run`. The assertions check both switch positions.

```rust
use clef::{Ini, Mod, Silent, Whole};
use xxmi_frameworks::WWMI;

fn main() -> Result<(), clef::Refused> {
    let text = "
[Constants]
global persist $hat = 1

[KeyHat]
key = H
type = cycle
$hat = 0, 1

[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 900
if $hat == 1
    drawindexed = 900, 0, 0
endif
";

    // Use the path relative to the folder containing Mods.
    let hat = Mod::open(&WWMI, vec![Ini::own(r"Mods\Hat\mod.ini", text)])?;
    let whole = hat.ask(&Whole { inis: &[r"Mods\Hat\mod.ini"] }, &Silent)?;

    let draw = &whole.said.draws[0].calls[0];
    assert_eq!(draw.count, 900);
    assert!(draw.condition.holds(&[("hat".to_string(), 1)].into()));
    assert!(!draw.condition.holds(&[("hat".to_string(), 0)].into()));

    assert!(whole.asked.is_empty());
    Ok(())
}
```

</details>

`whole.said` holds the result. `whole.asked` lists the questions Clef asked about the game and
the replies it received. The example uses `Silent` because the hat depends only on the switch.
Implement [`World`](crates/run/world/src/lib.rs) to supply game data.

| Task | Start with |
| :--- | :--- |
| Read everything a mod does | `Whole` |
| Read its draws alone, for another of the game's passes | `Draws` |
| List its draws without working out any condition | `Shape` |
| Find what is drawn with some variables held | `Held` |
| Press its keys, or click its menu | `Pressed`, `Clicked` |
| Answer its questions about the game | `World`, `Replying` |
| Find what it needs from other mods | `Mod::wants`, `Ini::lent` |
| Keep answers between runs | `Mod::ask_kept`, `Store` |
| Work with conditions | `Condition`, which is [Tacet](https://github.com/tonewright/tacet)'s. To use Tacet itself, pin [the commit that Clef pins](CONTRIBUTING.md#libraries-of-the-same-author) |
| Use several threads | `Hands`: `Hands::of(8).lend(\|\| hat.ask(..))` |

The same ini files and replies give the same answer, on any machine and any number of threads. Run
`cargo doc --open -p clef -p xxmi-frameworks --no-deps` in a checkout for the full API.

## What it reads

| | WWMI | ZZMI |
| :--- | :--- | :--- |
| Game | Wuthering Waves | Zenless Zone Zero |
| Libraries it knows | RabbitFX, ModManagerAGL | SlotFix, RabbitFX |
| Compared over real mods | many | fewer |

The loader uses [framework tables](crates/frameworks/xxmi-frameworks). GIMI, SRMI and HIMI have no tables yet.
Clef reads only INI files and leaves the mod untouched. See [limitations](docs/DESIGN.md#left-out)
for unsupported features such as presets, `store` and lists copied into one another.

## Performance

Half of the real mods Clef is tested on are read whole in under 10 ms, and nine in ten in under 50 ms. The heaviest
takes 6 s. Seven of them, with what is in their ini files:

| Mod | Files | Lines | `if`s | Keys | Draws | First read | Read back |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| One outfit, nothing to switch | 1 | 446 | 32 | 0 | 7 | 5 ms | 1 ms |
| An outfit with toggles, as most mods are | 1 | 1,184 | 130 | 13 | 30 | 7 ms | 1 ms |
| Toggles and a menu on screen | 1 | 3,275 | 241 | 24 | 84 | 46 ms | 7 ms |
| Many files and a menu | 8 | 9,310 | 990 | 30 | 129 | 0.12 s | 14 ms |
| Very long, but no menu | 7 | 22,356 | 608 | 23 | 185 | 0.37 s | 30 ms |
| As long, with a menu and three times the `if`s | 4 | 20,125 | 1,806 | 55 | 220 | 1.3 s | 63 ms |
| One of the heaviest: a menu, and four times the `if`s | 4 | 22,657 | 2,561 | 58 | 243 | 5.6 s | 0.13 s |

**Length alone costs little.** What costs is how many ways the mod can reach a draw. Each `if` on a key, a menu's state or
the game's textures can split a way in two, and a menu that the mod draws itself is run again for every key it reads. So
the last mod takes fifteen times as long as one of the same length without a menu.

*Lines* leaves out blank lines and comments. *Read back* is the same question asked again by a program that [kept the
answer](docs/DESIGN.md#kept-answers). The times are one thread of an i9-13900KF, best of several, with the
[mimalloc](https://crates.io/crates/mimalloc) allocator. Windows' own allocator takes about a quarter longer.

Run `cargo run --release -p clef-digest -- <mod folder>...` to print the same counts without writing files.

For faster analysis in your application, start with these settings.

- Build Clef with `opt-level = 3`. If your tool is built for size, or runs in debug, set it under
  `[profile.release.package."*"]` or `[profile.dev.package."*"]`. Cargo takes this from your workspace alone.
- Lend a heavy ask more threads with `Hands`.
- Keep answers, so that only a mod that changed is read again.

## Crates

| Crate | What it does |
| :--- | :--- |
| [`clef`](crates/door/clef) | opens a mod and answers. The other crates are its parts |
| [`xxmi-frameworks`](crates/frameworks/xxmi-frameworks) | the tables of WWMI and ZZMI |
| [`xxmi-answer`](crates/answers/answer) | the types of an answer, for a program that only reads answers |
| [`xxmi-syntax`](crates/syntax/syntax) | parses one ini as the loader does, and keeps every byte |
| [`xxmi-expr`](crates/conditions/expr) | the loader's expressions |

## Project

[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Credits](NOTICES.md)

Licensed under [GPL-3.0-or-later](LICENSE). A program you distribute with Clef in it must be under the GPL too. Clef is not
part of the XXMI project, and has no part in any game.

# Comparing answers over real mods

**Status:** built, 2026-12-25. How a change is held to the build before it over mods on your own disk, and timed.

`clef-digest` opens each folder you name as one mod, asks it whole, and prints a line a mod: how long that took, how many
files, lines, `if`s, keys and draws its inis hold, how many questions about the game its answers rest on, and a digest of
everything it answered. It writes nothing but the file `--text` names.

```
cargo run --release -p clef-digest -- <mod folder>...
```

| Flag | Does |
| :--- | :--- |
| `--by-folder` | asks each folder of the mod apart, read beside the others, as a host does |
| `--made-up` | answers every test of the game's textures, tags, buffers and targets from a made-up game, the same one in any build; without it nothing of the game is known |
| `--kept` | asks each mod again with somewhere to keep its answers, then opens it anew and asks for what was kept: a second line says how long that took, how many bytes were kept and whether every answer came back the same |
| `--text <file>` | writes the answers themselves to a file, to compare as text |
| `--framework <word>` | the framework the mods are made for, `wwmi` where it is not said |

1. Build it at the commit before the change and copy the executable out of `target/release`.
2. Run both over the same folders, the heavy mods among them.
3. The digests must be equal, with and without each of the first two flags. Where one is not, `--text <file>` writes the answer itself; compare the two texts, and say
   in the commit what moved and why.

Times are the machine's as it was: run the two builds in turn, more than once, with nothing else busy, and compare those.

While working, build both with `--profile profiling` instead (`target/profiling`): it answers the same, runs near the
release build's speed, and builds a one-line change in seconds. A number that is written down comes from the release
build. The same build with `CARGO_PROFILE_PROFILING_DEBUG=limited` is the one to profile.

A line of `clef-digest` is what the ini files of a mod cost to read, and none of what a host does with its other files.

## Inis made at random

`cargo test` holds what Clef answers to what a second, simple run does ([how answers are
checked](DESIGN.md#how-answers-are-checked)), over a few hundred ini files made at random, the same each time. After a
change to either run, ask for more. One that fails is cut down to the least that still fails, and printed:

```
CLEF_INIS=20000 cargo test --profile profiling -p xxmi-settle -p xxmi-ini as_asked -- --ignored
```

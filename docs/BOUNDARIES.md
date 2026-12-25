# What is Clef's

**Status:** built, 2026-12-24. What belongs in Clef and what in its host, the crates Overtone needs too, and where its rules differ from its sister projects'.

## Where a change belongs

Clef takes text and replies and gives an answer. What needs a file's bytes, a game or a screen is its host's.

| Change | Home |
| :--- | :--- |
| How the loader parses, orders and runs an ini | Clef, `syntax` to `run` |
| A condition over named numbers, its clauses and its algebra | [Tacet](https://github.com/tonewright/tacet), which Stave is to use too |
| What an ini's expressions come to in those conditions | Clef, `conditions` |
| The language a description writes its conditions in | Stave |
| What a framework mods are written for calls things (WWMI, ZZMI) | Clef, a row of its table in `frameworks` |
| What one mod's inis do wrong in the loader too | nowhere: Clef says what they do |
| Finding a mod's files, hashing a texture, decoding a picture, reading a vertex buffer | the host, which answers Clef's questions |
| Where a kept answer's bytes lie | the host |
| A mod's description, a game's tables, drawing | Overtone |
| The library, screens and settings | Timbre |
| Bodies, fits and authoring | Cadenza, which Clef neither uses nor is used by |

Nothing here builds against a host, a sibling folder or a game, a test included.

## Held in two places

Until Overtone uses Clef, its evaluator lives in both, and a rule is changed in one. `SOURCE` names the Overtone commit
this one was taken from. Changes are made here; one Overtone's own must have is brought over, and `SOURCE` moved, in one
commit. At the switch Overtone's copy is deleted.

## The crates Overtone needs too

`crc32c`, `fnv-hash`, `side-by-side`, `texture-name` and `texture-words` are Clef's, and Overtone takes them from here.
They are moved, never copied: two of `side-by-side` would be two pools of threads.

A repository of their own was turned down: Overtone depends on Clef anyway, and each fix would be three commits.

## What Tacet holds

Conditions, their diagrams and `fx-hash` are Tacet's, as Stave needs them and does not use Clef for them. What enters it
is its own guide's to say; what only Clef runs, the values an expression comes to, stays here. A type of one commit of
Tacet is another type than the next commit's, so what meets in one build pins the same one: Clef today, with
Stave and Overtone as each takes it up.

## What Tessitura holds

What a DXGI format is, its names, family, bytes and colour space, is
[Tessitura](https://github.com/tonewright/tessitura)'s `dxgi-family`, as every program that reads a texture asks it. Which
formats a pass may draw a sheet in is `xxmi-shaded`'s.

## Beside its sister projects

Overtone, Cadenza and Clef share their rules: code, comments, tests, commits, docs, licence. What differs here, and why:

| Clef | Because |
| :--- | :--- |
| A workspace of small crates in layers; Cadenza is one crate | a user of one rule, as how a key is named, should not build the evaluator |
| `tools/checks` holds the sizes, layers and docs, by [Metronome](https://github.com/tonewright/metronome)'s test | Overtone's `layers` does the same there; Cadenza is small enough to read |
| `cargo test --workspace` before a commit | it is one library and takes seconds; Overtone picks packages because its passes take minutes |
| Stable Rust, as Cadenza | a host brings its own toolchain, Overtone's nightly included, and anyone can build it |
| An answer is the same bytes on every machine | a host keeps answers and compares them |
| Real mods stay out, a name included; a case is an ini written for it | a mod is its author's |
| The loader's rules are written down with their source | they are what an answer is right by |

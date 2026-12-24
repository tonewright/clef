# What is Clef's

**Status:** built, 2026-12-24. What belongs in Clef and what in its host, the crates it holds a copy of, and where its rules differ from its sister projects'.

## Where a change belongs

Clef takes text and replies and gives an answer. What needs a file's bytes, a game or a screen is its host's.

| Change | Home |
| :--- | :--- |
| How the loader parses, orders and runs an ini | Clef, `syntax` to `run` |
| A condition over a mod's switches, its spelling and its algebra | Clef, `conditions` |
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

These crates came along because the evaluator needs them and Overtone's other crates do too. Which of them become a
shared repository's, and which stay Clef's for Overtone to use from here, is open and decided before the switch:
`crc32c`, `dxgi-family`, `fnv-hash`, `fx-hash`, `side-by-side`, `texture-name`, `texture-words`.

## Beside its sister projects

Overtone, Cadenza and Clef share their rules: code, comments, tests, commits, docs, licence. What differs here, and why:

| Clef | Because |
| :--- | :--- |
| A workspace of small crates in layers; Cadenza is one crate | a reader of conditions alone should not build the evaluator |
| `tools/checks` holds the sizes, layers and docs | Overtone's `layers` does the same there; Cadenza is small enough to read |
| `cargo test --workspace` before a commit | it is one library and takes seconds; Overtone picks packages because its passes take minutes |
| Stable Rust, as Cadenza | a host brings its own toolchain, Overtone's nightly included, and anyone can build it |
| An answer is the same bytes on every machine | a host keeps answers and compares them |
| Real mods stay out, a name included; a case is an ini written for it | a mod is its author's |
| The loader's rules are written down with their source | they are what an answer is right by |

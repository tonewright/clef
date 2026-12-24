# What is Clef's

**Status:** built, 2026-12-24. What belongs in Clef and what in its host, the crates Overtone needs too, and where its rules differ from its sister projects'.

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

## The crates Overtone needs too

`crc32c`, `dxgi-family`, `fnv-hash`, `fx-hash` and `side-by-side` are Clef's, and Overtone takes them from here at the
switch. They are moved, never copied: two of `side-by-side` would be two pools of threads. Of `dxgi-family` Clef keeps
what a format is; what only drawing asks of one goes to a crate of Overtone's built on it. Whether `texture-name` and
`texture-words` stay too is open, and decided before the switch.

A repository of their own was turned down: Overtone depends on Clef anyway, and a third repository makes each fix three
commits. It is made once a project that does not use Clef needs one of them, as Stave, under these rules:

1. A crate enters where two products that do not depend on each other use it today, and leaves when one of them is left.
2. It depends on nothing of ours, the other crates there among them.
3. It holds pure mechanism, or what an outside specification fixes; nothing of a mod, a game or a format of ours.
4. A test holds a ceiling of size and the list of crates, and the owner decides each new one.
5. None is a `util` or a `common`.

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

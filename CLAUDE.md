# Working in Clef

**Status:** built, 2026-12-24. The rules of this repository, for people and agents alike.

Clef says what an XXMI mod's inis do, in every state of the mod's switches: what is drawn, what each draw wears, what
each key does. It is a library first; Overtone is its first user, and nothing here knows Overtone.

## Start with the subject

1. Look at the working tree, and leave what somebody else changed there alone.
2. Search [DECISIONS.md](DECISIONS.md) for the subject and read the docs it names. Whether a change is Clef's at all is
   [BOUNDARIES](docs/BOUNDARIES.md); where Clef is going is [DESIGN](docs/DESIGN.md); how the loader reads an ini is
   [LOADER](docs/LOADER.md).
3. Find the code that already does what you need, and its tests.

## Layers

Crates lie in `crates/<layer>/<crate>`. A crate uses only its own layer and those above it in this table; a
dev-dependency may reach down, since a test is not what ships.

| Layer | Holds |
| :--- | :--- |
| `base` | what knows nothing of a mod: data in few bytes, digests, checksums, a graph's rings, names, threads side by side |
| `conditions` | the loader's expressions, and what they come to in the conditions and diagrams of Tacet |
| `answers` | what Clef gives back, as plain data |
| `syntax` | an ini's text, as the loader parses it |
| `program` | the inis as the statements the loader runs, and the shape of a framework's table |
| `run` | the runs, at every state and at one, and what they mean |
| `door` | what a host calls: a mod opened from all its inis and asked (`clef`), and which of its inis are read beside which |
| `frameworks` | the frameworks mods are written for, as tables; only tests and a host reach it |

New code goes to the layer whose question it answers. A rule belongs to the highest layer that can hold it.

## Rules

- **Correct, then fast, and both proved.** An answer is wrong or right in every state, never approximate without saying
  so: what cannot be worked out is unknown, and named. A change of speed states its measure before and after.
- **The same question gives the same bytes**, on every machine, at any number of threads. No clock, no map's order, no
  machine's path reaches an answer. Work is bounded by counting it, never by time.
- **No effects.** A library crate opens no file, writes none, reads no setting or environment and logs nothing. What it
  needs is an argument or a question it asks its host.
- **No game in the code.** A game's or a framework's facts are rows of a table. Generic code compares no framework's
  name.
- **One subject, one implementation.** Find the existing one first. A replacement deletes the old one in the same change.
- **Small crates, small files.** A crate is one subject, at most 5,000 lines of code, its tests aside; a file at most 500,
  tests included. At the ceiling, find the second subject. No crate, folder or file is called `util`, `common`,
  `helpers` or `misc`. No module cycles.
- **Few abstractions.** Write the plain thing, and cut an interface at the second example.
- **Fix the cause where it lives.** A mitigation is called one.
- **Comments are for the public API**: one or two lines saying what an item does, never restating its signature. An item
  of `clef`, which a host calls, also says what it fails on, and its main ones show an example that runs.
  Private code and tests carry none, but for a hazard the code cannot state: a hardware rule, a quirk of the loader, the
  cause of a past regression. History and reasons go in the commit message.
- **Every test earns its place.** One test a claim, named as the claim. Before adding one, find the test that covers it
  and extend that. No test asserts a time it measured, reads a player's files unless told where by a variable, or leaves
  anything on the disk.
- **Every bug fixed leaves a case** that failed before it.
- **No mod's text in the repository.** A case is an ini written for it. No run's output, no machine's path, no player's
  or author's name.
- **A character has no gender in our words**: say the character, its name or the body.
- **Words**: plain, short, present tense, for a reader who has not seen the code.
- **Never run `cargo fmt`.** The code is hand-formatted.
- **Dependencies are few and named once**, in the root manifest. A new one says in its commit what it saves.

`cargo test --manifest-path tools/checks/Cargo.toml` holds the rules every repository of ours shares, as
[Metronome](https://github.com/tonewright/metronome) does them: the layers, the sizes, the licence header, names that say
nothing, a key or a machine's path, and the docs' status, length, links and index. It is a workspace of its own. What is over
a ceiling today is listed in `tools/checks/over.txt`, and that list only shrinks.

## Working

- One feature or one defect at a time, whole with its tests and docs. The checks it passes and its commit are
  [CONTRIBUTING](CONTRIBUTING.md)'s.
- A change of what an answer says, or of speed, is compared over real mods with the build before it
  ([COMPARE](docs/COMPARE.md)). A player's mods are read, never written.
- A substantial change is reviewed for code, architecture and performance by somebody who did not write it, once a first
  diff works; a small one in place. Its commit names only the reviews that took place.
- A choice that moves the interface, a layer or a format is written in DESIGN in the same commit, with what it beat.
- Nothing is pushed and no repository is made public without the owner's word.

## Docs

- A **subject doc** says how one part works now, a **decision** records a choice and what it beat, a **record** is only
  added to. Each fact is stated once and linked from elsewhere; history is git's.
- A decision says what holds now. The change that makes it false rewrites it where it stands, its number kept and what
  it replaced a line of what it beat; no doc amends or supersedes another.
- A doc opens with `**Status:**`, one of built, partly built, design or record, a date and what it covers,
  under 300 characters. It has at most 24,000 characters of text outside code blocks and 200 lines, and a row in
  DECISIONS.
- What took runs or debugging to learn of the loader is a rule of LOADER, EXPRESSIONS or KEYS, with its source and a case. Anything else hard
  won is a record, with its cause and a check.

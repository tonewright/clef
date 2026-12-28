# Working in Clef

The rules of this repository, for people and agents alike. [CONTRIBUTING](CONTRIBUTING.md) has the commands to run and
the commit format.

Before you change something:

1. Look at the working tree, and leave other people's changes alone.
2. Read [DESIGN](docs/DESIGN.md). It says whether a change belongs in Clef at all, and why the interface is as it is. For
   how the loader reads an ini, read [LOADER](docs/LOADER.md), [EXPRESSIONS](docs/EXPRESSIONS.md) and
   [KEYS](docs/KEYS.md).
3. Find the code that already does what you need, and its tests.

## Layers

Crates lie in `crates/<layer>/<crate>`. A crate depends only on its own layer and those above it in the table; a
dev-dependency may also use a later layer.

| Layer | Holds |
| :--- | :--- |
| `base` | what knows nothing of a mod: compact bytes, digests, checksums, rings in a graph, names, threads side by side. A crate here depends on no other crate of Clef |
| `conditions` | the loader's expressions, and what they come to in the conditions and diagrams of [Tacet](https://github.com/tonewright/tacet) |
| `answers` | what Clef gives back, as plain data |
| `syntax` | an ini's text, as the loader parses it |
| `program` | the ini files as the statements the loader runs, and the shape of a framework's table |
| `run` | the runs, at every state and at one, and what they mean |
| `door` | what a host calls: `clef`, which opens a mod and asks it, and `xxmi-gathered`, which finds which ini files are read together |
| `frameworks` | the frameworks mods are written for, as tables. Only tests and a host use it |

`tools` holds what is not a library: `digest`, which compares two builds, and `checks`. New code goes to the layer whose
question it answers. A rule belongs to the first layer that can hold it.

## Rules

**Answers**

- **Correct, then fast, and both proved.** An answer is right in every state, or it says what is unknown. A change of
  speed states its measure before and after.
- **The same question gives the same bytes**, on every machine, at any number of threads. No clock, map order or path
  of a machine reaches an answer. Work is bounded by counting it, never by time.
- **A library has no side effects.** It opens no file, writes nothing, logs nothing, and reads no setting or environment
  variable. What it needs is an argument, or a question it asks its host.
- **Every ini is untrusted.** It never causes a panic, a hang or unbounded memory.
- **Name no game or framework in generic code.** Their facts are rows of a table in `frameworks`.
- **Write a rule of the loader down** in LOADER, EXPRESSIONS or KEYS, with the line it comes from and a test.
- **`unsafe` is allowed in `crc32c` only**, and in a test that counts allocations.

**Code**

- **One implementation of each thing.** Find the existing one first. A replacement deletes the old one.
- **Small crates, small files.** A crate has one subject and at most 5,000 lines of code without its tests; a file at
  most 500, tests included. No `util`, `common`, `helpers` or `misc`. No module cycles.
- **Few abstractions.** Write the plain code first, and add an interface at the second use.
- **Fix the cause where it is.** If a change only hides a problem, say so.
- **Few dependencies**, each named once in the root manifest. A commit that adds one says what it saves.
- **Comments document the public API**: what an item does and when it fails, never its signature again. Private code and
  tests have none, except for a hazard, a quirk of the loader or the reason for a number, which the code cannot show.
- **No magic numbers.** A number whose meaning its line does not show is a named constant. One that was chosen (a limit, a
  size, a tolerance), or that comes from the loader, D3D or a file format, also has a one-line comment with its reason or
  source. A number used in two places is one constant. An obvious one needs neither: 0 or 1, the bits of a byte, a number
  base, or the length of the word beside it.
- **Every `.rs` file begins** with `// SPDX-FileCopyrightText: 2026 stringwright` and
  `// SPDX-License-Identifier: GPL-3.0-or-later`. Someone else's file names them in the first line.
- **Never run `cargo fmt`.** The code is formatted by hand.

**Tests**

- **One test for each claim**, named as the claim. Extend the test that covers the subject before you add another.
- **A fixed bug leaves a test** that failed before the fix.
- **No test measures time or leaves a file on the disk.** None reads a real mod unless `CLEF_MODS` says where they are.
- **No part of a mod is in the repository**, and no name of a mod or an author. A test writes its own ini.

**Docs**

- **Each fact is in one place**, and other docs link to it. A reader who has not seen the code must understand it. Use
  plain, short sentences in the present tense. A character is never "her" or "him".
- A doc says what is true now. History belongs in commit messages.
- A doc in `docs/` opens with `**Status:**` (built, partly built, design, superseded or record), a date and what it
  covers, in under 300 characters, and has a row in DECISIONS. A choice that changes the interface or a layer goes into
  DESIGN in the same commit.
- Code or knowledge taken from another project goes into [NOTICES](NOTICES.md), with its licence, in the same commit.

`cargo test --manifest-path tools/checks/Cargo.toml` enforces the layers, names, sizes, licence headers, banned words, keys,
machine paths, links and the form of the docs, with [Metronome](https://github.com/tonewright/metronome). It is a workspace
of its own. `tools/checks/over.txt` lists what is over a limit today, and that list only shrinks.

## Working

- One feature or one defect at a time.
- Read a person's mods, never write them.
- Someone who did not write it reviews a large change for correctness, architecture and speed. A small one is reviewed
  in place.
- An agent does not push, and makes no repository public, without the maintainer's approval.

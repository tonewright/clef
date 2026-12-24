# Working in this repository

Clef says what an XXMI mod's inis do, in every state of the mod's switches: what is drawn, what each draw wears, what
each key does. It is a library first; Overtone is its first user, and nothing here knows Overtone. What it is and where
it is going is [docs/DESIGN.md](docs/DESIGN.md). How the loader reads an ini is [docs/LOADER.md](docs/LOADER.md).

## Layers

Crates lie in `crates/<layer>/<crate>`. A crate uses only its own layer and those above it in this table; a
dev-dependency may reach down, since a test is not what ships.

| Layer | Holds |
| :--- | :--- |
| `base` | what depends on nothing: hashers, checksums, DXGI's formats, names, threads side by side |
| `conditions` | the loader's expressions; conditions, rows and functions of a mod's switches |
| `answers` | what Clef gives back, as plain data |
| `syntax` | an ini's text, as the loader parses it |
| `program` | the inis as the statements the loader runs, and the shape of a framework's table |
| `run` | the runs, at every state and at one, and what they mean |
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
- **Comments are for the public API**: one or two lines saying what an item does, never restating its signature.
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

`cargo test -p checks` holds the layers, the sizes, the licence header, names that say nothing and links that leave the
repository. What is over a ceiling today is listed in `tools/checks/over.txt`, and that list only shrinks.

## Working

- While working, run the narrow test: `cargo test -p <crate> <words>`. Before a commit, `cargo test --workspace` and
  `cargo clippy --workspace --all-targets`, both clean.
- A change of what an answer says is compared over real mods with the build before it, as
  [docs/COMPARE.md](docs/COMPARE.md) says, and its commit names what moved and why.
- A choice that moves the interface, a layer or a format is written in `docs/DESIGN.md` in the same commit.
- A commit is `type(crate): what is now true`, at most 72 characters, a Conventional Commit; the body says the cause,
  the numbers and what was left out. No attribution lines.
- `SOURCE` names the Overtone commit whose evaluator this one matches, until Overtone uses Clef. A later change of that
  evaluator is brought here, and `SOURCE` moved, in one commit.
- Nothing is pushed and no repository is made public without the owner's word.

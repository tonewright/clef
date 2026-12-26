# Contributing to Clef

**Status:** built, 2026-12-26. The checks a change passes and how its commit is written.

Read [the rules](CLAUDE.md) and [what is whose](docs/BOUNDARIES.md), then search [the index](DECISIONS.md) for the
subject. Keep one change on a branch. For two at once use a worktree, each with its own `target`:
`git worktree add -b <topic> ../clef-<topic>`.

## Checks

While working, run the narrow test: `cargo test --locked -p <crate> <words>`. Before a commit, all of these:

```
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo doc --locked --workspace --no-deps
```

- **A change of what an answer says, or of speed**, is compared over real mods with the build before it
  ([COMPARE](docs/COMPARE.md)).
- **A change that moves an answer** raises `READING`, or a host goes on reading the old one. A test pins one answer's
  bytes beside it; the comparison over real mods says whether another moved.
- **A change of dependencies** also runs `cargo deny --locked check licenses advisories sources bans`, and its commit
  says what the new one saves.

[The workflow](.github/workflows/check.yml) runs them all on Windows and Linux.

## Lexicon and Tacet

[Lexicon](https://github.com/tonewright/lexicon) supplies `texture-words` and `xxmi-key`.
Keep their revisions aligned with Stave. Use `xxmi_ini::key` for the combined API or
`xxmi_press` for `Fit`, `fires` and `fired`.

Conditions and diagrams are [Tacet](https://github.com/tonewright/tacet)'s, pinned by commit in the root manifest. A
change there is tried here first through a `[patch]`, as its CONTRIBUTING says, then committed there and its commit
pinned here for both of its crates. A project that meets Clef in one build pins the same one.

CI reads them through the Tonewright Dependencies GitHub App: the app needs read access to each, and this repository the
Actions variable `DEPENDENCIES_APP_CLIENT_ID` and the secret `DEPENDENCIES_APP_PRIVATE_KEY`.
[The step](.github/actions/sisters/action.yml) asks for a token that reads Lexicon, Metronome,
Tacet and Tessitura, and gives it to Git for that step only.

## Commits

One commit holds one whole change with its tests and docs. Its subject is a Conventional Commit of at most 72
characters: `type(scope): what is now true`. The type is `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`,
`ci`, `chore` or `revert`; the scope is a crate without its `xxmi-` or a doc's name, lowercased, and may be left out.
Never `!`.

The body says the cause, the numbers, what moved in an answer and why, and what was left out. Then the trailers:

| Trailer | On |
| :--- | :--- |
| `Release-note` | a `feat`, `fix` or `perf` a host would notice: one sentence of at most 140 characters, or `none` before the first release |
| `Bumps` | a change of `READING`, with its new number |
| `Issue`, `Regressed-by` | a change that answers one |
| `Reviewed` | every commit, last: the reviews that took place, and only those |

No attribution lines.

## Licence

A contribution is under [GPL-3.0-or-later](LICENSE). Code moved from elsewhere keeps its notices, and its commit names
the project and revision.

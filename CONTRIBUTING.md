# Contributing to Clef

**Status:** built, 2026-12-24. The checks a change passes and how its commit is written.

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
- **A change of dependencies** also runs `cargo deny --locked check licenses advisories sources bans`, and its commit
  says what the new one saves.

[The workflow](.github/workflows/check.yml) runs them all on Windows and Linux.

## Commits

One commit holds one whole change with its tests and docs. Its subject is a Conventional Commit of at most 72
characters: `type(scope): what is now true`. The type is `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`,
`ci`, `chore` or `revert`; the scope is a crate without its `xxmi-` or a doc's name, lowercased, and may be left out.
Never `!`.

The body says the cause, the numbers, what moved in an answer and why, and what was left out. Then the trailers:

| Trailer | On |
| :--- | :--- |
| `Release-note` | a `feat`, `fix` or `perf` a host would notice: one sentence of at most 140 characters, or `none` before the first release |
| `Bumps` | a change of `READING`, once it exists, with its new number |
| `Issue`, `Regressed-by` | a change that answers one |
| `Reviewed` | every commit, last: the reviews that took place, and only those |

No attribution lines.

## Licence

A contribution is under [GPL-3.0-or-later](LICENSE). Code moved from elsewhere keeps its notices, and its commit names
the project and revision.

# Contributing to Clef

You need Rust, installed with rustup. You do not need a game or a mod: the tests write every ini they read. Read [the
rules](CLAUDE.md) first, and [what belongs in Clef](docs/DESIGN.md#what-belongs-in-clef). Follow the [code of
conduct](https://github.com/tonewright/.github/blob/main/CODE_OF_CONDUCT.md).

The most useful report is a mod that Clef reads wrongly, cut down to the smallest ini that shows it.

Use invented names. Include the revision, framework, output of `describe` and what the game draws
instead. For ZZMI, include the `zzmi` argument.

## Checks

While you work, run the tests of one crate: `cargo test --locked -p xxmi-eval latched`. Before you open a pull request,
run all four:

```
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked --manifest-path tools/checks/Cargo.toml
cargo doc --locked --workspace --no-deps
```

If you changed a dependency, also run `cargo deny --locked check licenses advisories sources bans`, after `cargo install
--locked cargo-deny`.

[The workflow](.github/workflows/check.yml) runs these on Windows and Linux. [A weekly one](.github/workflows/weekly.yml)
adds macOS and many more ini files made at random.

**If an answer or its speed can change**, [compare it over real mods](docs/COMPARE.md) with the build before it. If you have
none, say so, and a maintainer will. A change that moves an answer also raises `READING` in
[`kept.rs`](crates/door/clef/src/kept.rs), or a host goes on reading the answers it kept. A test beside it pins the bytes of
one answer.

List the names of the mods and authors you test with in `local/unsaid.txt`, one on each line: git ignores that file, and
the test in `tools/checks` fails if a source holds one of them.

## Libraries of the same author

[Tacet](https://github.com/tonewright/tacet) holds the conditions, [Lexicon](https://github.com/tonewright/lexicon) the
spellings of keys and textures, and [Tessitura](https://github.com/tonewright/tessitura) the DXGI formats. Each is pinned by
commit in the root manifest. A type of one commit is another type than the next commit's, so a project that uses one
beside Clef pins the same. To try a change of one here first:

```toml
[patch."https://github.com/tonewright/tacet"]
tacet = { path = "../tacet/crates/tacet" }
fx-hash = { path = "../tacet/crates/fx-hash" }
```

## Commits

One commit holds one whole change, with its tests and docs. The subject is a [Conventional
Commit](https://www.conventionalcommits.org) of at most 72 characters: `type(scope): what is now true`. The type is
`feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore` or `revert`. The scope is a crate without its
`xxmi-`, or a doc, in lower case; it can be left out. Do not use `!`.

The body gives the cause, the times before and after if speed is the point, what is answered differently and why, and
what was left out. The trailers follow:

| Trailer | When |
| :--- | :--- |
| `Release-note` | on a `feat`, `fix` or `perf` that a host would notice: one sentence of at most 140 characters, or `none` before the first release |
| `Bumps` | on a change of `READING`: its new number |
| `Issue`, `Regressed-by` | when the commit answers one |
| `Reviewed` | on every commit on `main`, last: the reviews that took place. The maintainer who merges it adds this |

No attribution lines.

A contribution is under [GPL-3.0-or-later](LICENSE).

## Make a release

For a maintainer. A patch version breaks no caller; before 1.0, a minor version may.

1. Set `version` in `Cargo.toml`, run `cargo check --workspace`, name the new tag in the [README](README.md), and give the
   version a heading in [CHANGELOG](CHANGELOG.md), with how to move if the interface changed.
2. Merge that to `main`, and wait until its checks are green.
3. Tag that commit `v<version>`, push the tag, and publish a release that links the changelog. A tag never moves: fix a
   mistake with a new version.

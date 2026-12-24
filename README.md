# Clef

**Status:** partly built, 2026-12-24. Early and private: the evaluator is Overtone's, moved here to stand alone, and its interface will change.

Clef reads the inis of an XXMI mod and says what they do: what is drawn, what each draw wears and what each key does, in
every state of the mod's switches at once. A clef is the sign that says how the notes after it are read.

It parses an ini as the XXMI build of 3DMigoto does, lowers it to the statements the loader runs, and runs them with
the switches left open. A condition comes out as one canonical diagram, so two that hold at the same states are equal
however they were written.

## Build and try it

rustup installs the pinned toolchain. Nothing else is needed.

```
cargo test --locked --workspace
cargo run --locked --release -p clef-digest -- <mod folder>
```

The second reads a mod's inis and prints how long that took and a digest of the answer
([COMPARE](docs/COMPARE.md)). It writes nothing.

## Find your way

- [CLAUDE.md](CLAUDE.md): the layers and the rules, for people and agents alike.
- [CONTRIBUTING.md](CONTRIBUTING.md): the checks to run and how a commit is written.
- [DECISIONS.md](DECISIONS.md): every doc, a line each.

## Licence

[GPL-3.0-or-later](LICENSE).

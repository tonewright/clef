# Clef

Clef reads the inis of an XXMI mod and says what they do: what is drawn, what each draw wears and what each key does, in
every state of the mod's switches at once.

A clef is the sign that says how the notes after it are read.

It parses an ini as the XXMI build of 3DMigoto does, lowers it to the statements the loader runs, and runs them with
the switches left open. A condition comes out as one canonical diagram, so two that hold at the same states are equal
however they were written.

**Status:** early, private. The evaluator is Overtone's, moved here to stand alone. Its interface will change.

## Build

```
cargo test --workspace
```

The toolchain is pinned in `rust-toolchain.toml`. Nothing else is needed.

## Read next

- [AGENTS.md](AGENTS.md): the layers and the rules, for people and agents alike.
- [docs/DESIGN.md](docs/DESIGN.md): what Clef is, its interface and the steps ahead.
- [docs/LOADER.md](docs/LOADER.md): how the loader reads an ini, rule by rule.

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).

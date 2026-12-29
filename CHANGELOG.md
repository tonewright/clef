# Changelog

Changes that matter to a program that links Clef, newest first.

## Unreleased

- Merge conditional writes in first-write order without sorting either branch.

- Conditional pixel texture captures preserve fallback draws. Conflicting filter bindings now report an unknown texture. The reading number is 13.
- Pool ranges accept copies and references. Literal, locally sized ranges expand into individual bindings.
- `PictureFilter` now includes `fingerprint`. Use `None` for existing dHash filters. A fingerprint declaration never substitutes a dHash match. Query-only uses appear in `Stated::fingerprint_queries`.

## 0.1.1

No answer changes, and answers kept by 0.1.0 are still read.

- `Needs` asks what [`wanted`](docs/DESIGN.md#interface) does of files that arrive in batches, and reads each file once.
- `xxmi_syntax::link::locations` gives each file an ini names with its section, its key and where it is written.
- The README shows how long mods of different sizes take, and `clef-digest` prints the counts for your own.

## 0.1.0

The first release. The [README](README.md#what-it-reads) says what it reads.

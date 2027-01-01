# Changelog

Changes that matter to a program that links Clef, newest first.

## Unreleased

Rebuild cached answers with `READING` 18. A texture that `Question::Tagged` says is at one register of a part is at none
of the others.

- Read a draw of no buffer from whatever vertex and instance it starts at, and each such draw of a section on its own,
  so a `[CustomShader*]` that picks its draw in an `if` is a placed layer a branch.
- Read what the meshes on screen decide up to eight times faster, by replaying only the lines that can move it.
- Read a texture tagged by its hash as bound at no other register of a part that binds it, and at none where the world says
  so (`Seen::untextured`), so a list that finds a slot by the texture it holds binds its own sheet there alone.

## 0.2.0

Rebuild cached answers with `READING` 16. When constructing records, set
`PictureFilter::fingerprint` to `None` for dHash filters and initialize
`Stated::fingerprint_queries` to an empty vector when there are no queries.
Code matching `xxmi_logic::symbolic::Leaf` must handle `Fractional`. It keeps
the input slot for shader parameters and menu placement.

- Keep both possible draws when a switch can hold fractions and an integer condition cannot distinguish them.
- Keep fallback draws when a pixel texture may be absent. Report an unknown texture when game state selects between conflicting filter bindings.
- Expand literal ranges in locally sized pools into individual copies or references.
- Distinguish fingerprint declarations from dHash filters. Sampled fingerprint distances remain unresolved.
- Run zero and one worker budgets serially. Nested jobs share the caller's budget.
- Index conditional writes, skip disjoint draw ranges and reuse shader answers within a trial search.
- Restore repeated conditions in write order and borrow branch values when joining them.

## 0.1.1

No answer changes, and answers kept by 0.1.0 are still read.

- `Needs` asks what [`wanted`](docs/DESIGN.md#interface) does of files that arrive in batches, and reads each file once.
- `xxmi_syntax::link::locations` gives each file an ini names with its section, its key and where it is written.
- The README shows how long mods of different sizes take, and `clef-digest` prints the counts for your own.

## 0.1.0

The first release. The [README](README.md#what-it-reads) says what it reads.

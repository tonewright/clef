# Changelog

Changes that matter to a program that links Clef, newest first.

## Unreleased

To move from 0.2:

- Rebuild cached answers: `READING` is 27.
- Code matching `xxmi_answer::bones::Lane` must handle `Moving`, which holds a `moving::Moving`: whether a parameter
  follows the clock, the frames or the frame's length. `Lane` is no longer `Eq`.
- Code matching `call::Over`, `shaded::Input`, `shaded::ShaderBuffer` or `shaded::Param` must handle `AfterScene`, `Scene`,
  `Structured` and `Moving`.
- `Computes::present` is now `by`, a `RunBy`, which also names a pass run after the scene.
- A `Framework` written by hand needs `after_scene: &[]`, and a `List` `numbers: &[]`.
- `Draws::unplaced` names the draws over the scene that are not in the answer. Say so to a person, or ignore it.
- `ShaderBuffer::of` also takes the resource's stride. It is `Structured` only by a stride from 4 to 2048 that 4 divides.
- A pass or a layer may be of a section `Name~2` that no ini holds, where a list is run again.
  `xxmi_syntax::repeats::original` gives the name the ini spells.
- A texture that `Question::Tagged` says is at one register of a part is at none of the others.

- Read what a mod draws from a shader the game runs once the scene is lit, where the framework names that shader: each
  draw of no buffer is a layer over the scene, with the passes its section runs and the scene's colour and depth it reads.
- Read the numbers a mod gives RabbitFX with each glow map, its brightness and its shifts of hue, saturation and value, as
  `Draws::effects`: what each rests at, whether play moves it, and the parts and the state it is run for.
- Read the vertex count a `draw` takes from a variable.
- Read `alpha = ADD ZERO ONE` as a target whose alpha is not written, and a `StructuredBuffer` by its stride.
- Read a list that poses and draws, run more than once by a section, as a pass a run, so each draw reads the pose its own
  run wrote, and a shader each such run ends on as a layer over the range that run drew.
- Read a draw of no buffer from whatever vertex and instance it starts at, and each such draw of a section on its own,
  so a `[CustomShader*]` that picks its draw in an `if` is a placed layer a branch.
- Read a parameter of a mod's own pass or draw that `[Present]` moves as the rate, the count of frames or the frame's length it
  follows with nothing the mod watches for on screen, or the number it rests at. One that loops or stops within ten
  minutes, or that a player's choice changes in a way not followed, stays unread.
- Read a texture tagged by its hash as bound at no other register of a part that binds it, and at none where the world says
  so (`Seen::untextured`), so a list that finds a slot by the texture it holds binds its own sheet there alone.
- Read what the meshes on screen decide up to eight times faster, by replaying only the lines that can move it.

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

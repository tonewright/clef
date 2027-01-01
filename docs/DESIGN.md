# Design

**Status:** built, 2027-01-01. What belongs in Clef and what in the program that uses it, and the choices behind its interface, its kept answers and its speed.

A clef is the sign that says how the notes after it are read.

## What belongs in Clef

Clef knows what the ini files of a mod do. The program that uses it, the *host*, knows the game and the files.

| Clef | The host |
| :--- | :--- |
| parses, orders and runs ini files as the loader does | finds a mod's files and reads them |
| says which of a mod's ini files are read together, and what they want from other mods | finds that other mod |
| asks what an ini tests of the game: a texture's format, a buffer's size | answers, from a table of its own or a running game |
| names the files a draw is made of | hashes and decodes a texture, reads a vertex buffer, compiles a shader |
| knows a framework's names and registers, as a table | knows which framework a game's mods are written for |
| makes an answer, and the name to keep it under | stores the bytes |

- **What a mod does wrong in the loader too, Clef says as it is.** It repairs nothing.
- **What an exporter writes for people** (credits, object names, shape key names) is the host's to read. It changes nothing
  that is drawn, so it must not move a kept answer.
- **Clef depends on no host**, no game and no folder beside it, in its tests too.

Conditions are [Tacet](https://github.com/tonewright/tacet)'s, which knows no ini. What an ini's expression comes to in those
conditions is Clef's. `crc32c`, `fnv-hash`, `side-by-side` and `texture-name` can be used alone; take them from here rather
than copying them, as two copies of `side-by-side` would be two pools of threads.

## Interface

**A mod is opened once, then asked.** `Mod::open` takes every ini of the mod, and those lent to it, by path. Which of them
are read beside which is Clef's to work out. The open mod holds what its asks work out for each other, so a second ask
costs less than the first.

**Each ask is a type that names its answer.** `Whole`, `Draws`, `Shape`, `Held`, `Clicked` and `Pressed` each say what they
are answered, so a caller matches on nothing.

**What the ini files cannot say is a question.** `World` is one method over one closed enum, `Question`. Each is as narrow
as the test that asks it, so an answer rests on as little as it can. A question has no effect. The questions an answer
rests on come with it, in an order of their own, and are the same at any number of threads.

**An answer is plain data.** Its types are one crate, `xxmi-answer`, so a program that only reads answers builds nothing that
runs an ini. An answer holds no program. What a caller may want of one, such as a key's section or the registers it
tests, is told beside the draws, in `Stated`.

A picture filter carries its [fingerprint status](EXPRESSIONS.md#fingerprint-filters) so a host can explain an unsupported match without interpreting the ini a second time.

**What cannot be worked out is unknown.** What it decides may then happen in any state, so a draw behind it counts as made.
A value or an `if` that grows past the limits is named in `Draws::given_up`, and what a test asked of the game is in
`Answer::asked`. The rest is answered. A mod that nests too deep, runs too
much or joins too much in one draw is refused whole, with `Refused::TooLarge`: what is left of it would be a guess. A lent
ini that alone is past the limits is read for the variables it declares, and `Mod::cut` names it.

**A draw over the lit scene is a layer.** Some mods draw once the game has lit its scene, from the `[ShaderOverride*]`
of a shader the game then draws with. Which shaders those are is a row of the framework's table. Such a draw is in
`Draws::layers` as `Over::AfterScene`, with the first part the ini draws, since an answer has no place for a draw of no
part. The passes its section runs are that part's too, by `RunBy::Scene`. A draw there that is read as no layer in some
state is named in `Draws::unplaced`, so a host can say what it leaves out.

**A list that a section runs again is a list of its own.** An answer tells a pass from another by its section. So where
a list poses by a pass and then draws, and a section runs it twice on one way, the second run is read as the list
`Name~2`, which runs copies of its passes. Runs no one way passes both, by an `else` or by what a key's variable equals,
stay one list. `xxmi_syntax::repeats::original` gives the name the ini spells. The copies stand after the last line of
the ini, so every line and every draw keeps its number.

**A parameter that time moves says what it follows.** That is the loader's clock, the count of frames or the length of a
frame (`Moving`). `xxmi-settle` finds it by running the mod for some frames with every part drawn and nothing that the
mod watches for on screen. It then follows every line and condition that leads to the parameter, and leaves the
parameter unread if one would change what it does within ten minutes: a few frames cannot show that a value wraps or
stops. The run is repeated for each way the keys behind the parameter can stand, up to 64 times. A parameter with more
ways is left unread.

**Limits count work, never time.** They are fixed before the work starts and charge the size of what it uses, so neither
shared work nor threads move them. Under a time limit, a slow machine would read another mod than a fast one.

**A mod may name what only another mod holds.** `clef::wanted` says so before opening and `Mod::wants` after. A host lends
what it finds with `Ini::lent`, or says which variables would be there with `Ini::stating`, and opens the mod again.
When providers arrive in batches, `Needs::add` keeps the names already read so the host can check the next batch
without parsing the previous files again. Each batch has its own work limit. Open the full group to check it as a whole.
`xxmi_syntax::link::locations` gives the spelling and span of each path setting, including the shader stage where applicable.

**Folders opened apart can be played together.** `Mod::interactive` gives a whole answer and a `Control` for each ini, and
`Sequence` presses keys over the controls of several mods. It and the ask `Pressed` press by one rule, as `clicks` and
`Clicked` do. The first declaration and the last assignment of a shared constant follow the loader's order, in whatever order they are
asked for. What no run can tell of a press is in `State::unsaid`. `Mod::with_probes` says whether any part draws with a
constant held.

**A fixed mesh scale is told only where every write of it agrees** and none stands under a condition. It is
`Assignments::mesh_scale`. `Assignments::menu_limits` holds the highest place a menu's variable seems to reach, as its flips and
resets suggest. Neither proves that the place is reached, so both stay apart from the values that a run finds.

## Kept answers

**An answer is kept under what it was read from.** `Mod::ask_kept` names each by `READING`, the framework's table, and the
name and bytes of every ini. It keeps the questions beside the answer, and gives it back when today's replies are the
same. Several of the game's passes can share one store. Ask about the part being drawn first, so that a change to
another part cannot spoil an answer that never tested it.

**`READING` is Clef's own number.** It moves when an answer changes or is spelled otherwise, and only then. A test pins the
bytes of one answer beside it.

**The host keeps the bytes.** `Store` reads and writes by name. A name says all that its bytes rest on, so a host may lose
any and never holds a wrong one, and bytes damaged on the disk are found out by a digest before them. The digests are
FNV-1a of 128 bits: enough against chance, and somebody who works out two ini files of one name has only their own mod
read wrong.

**The bytes are a format of Clef's own**, `packed`. It writes each text once, and a number in as few bytes as it takes. A
general format writes a condition again wherever it stands: over real mods, postcard took five times the bytes. The types
write themselves through serde, so a field added is a field kept.

## How answers are checked

| Check | What it catches |
| :--- | :--- |
| Small ini files, with the answer expected of each | a rule that moved unseen |
| A second, simple run at one state (`xxmi-settle`), against the answer at that state, over ini files made at random | a wrong answer in any state |
| Damaged ini files | a panic |
| The loader's own log of an ini | an ini read otherwise than the loader reads it |
| Kept answers against fresh ones, over real mods | a field not written, a question left out |
| Real mods against the build before ([COMPARE](COMPARE.md)) | what the tests do not reach |

## What makes it fast

Each of these was measured on the heaviest mods known, and kept because it paid. The loader runs a mod's lists again every
frame. Clef does too, until a frame changes nothing more, and the mod is then *at rest*. A *way* to a draw is one path
through the lists that leads to it.

- **A program that only counts is at rest.** Where the frames go round and do nothing more than move counters by the
  same steps, each past every number a line or a key's condition tests it against, those after them would do it again,
  so no more are run. What else still moves after its frames is unknown from then on, and named.
- **A menu is kept beside its run**, as the conditions are, for the next folder that loads the same ini, and what one
  run joined the next one finds.
- **A question is answered without making its answer's diagram**: whether a condition is ever reached, whether two
  draws ever meet, what a draw ran under over every way to it.
- **An ini is read once for all the shaders it tells apart.** The runs under each go side by side, each to its own rest,
  and a section is run once for all of them that enter it holding alike what it reads and whose shader answers alike
  what it asks. The ini is then run under the shaders its parts are drawn by, which is the answer. Run whole for each
  shader, the heaviest mod known, of twelve, took over three times the work: three times as long on one thread, twice on
  four and as long on sixteen, which ran the shaders side by side.
- **What one ask worked out the next one finds.** The game's draw passes are asked of an open mod one by one, and most of
  what their runs come to is the same: a condition joined, a value compared, a path split by what its slots hold. Each
  depends only on the conditions it is worked out from, and never on what the game replied. So a run leaves them to every
  run begun after it, also under other replies, and any number of threads can read them at once. Runs side by side share
  the conditions they join as they go.
- **A section entered as in a frame before is not run again.** A run goes round its frames until it rests, and a menu is
  read by a frame a key it presses; what a section touched is noted as it runs, and one that enters it holding the same
  takes what it left, at a statement's cost of the work a run may do. Every page of a menu starts from the one run that came to rest.
- **A draw is read by itself, and what its ways hold alike is read once.** What a draw draws from and wears is worked out
  apart from every other draw, side by side, and what one says of the draws around it is put together after, in the
  order they are written. A draw may have thousands of ways, one for each combination of the choices its registers
  hang on, but few of what any one reading takes: its buffers, its shaders' inputs and its textures are each read once
  for all the ways that hold them alike, and only where each way holds is gathered way by way.

Not yet done:

- **One read for every pass of the game.** An ask about the outline or a shadow finds what the asks before it worked out, but
  still runs the ini files under its own replies.
- **One table of nodes for a mod.** Today each diagram owns its nodes, and only whole operations are remembered. With one
  table a node is made once, and two diagrams are equal when their numbers are. The table is Tacet's to grow.
- **A trial that runs only what its choice reaches.** A trial of a menu's choice at rest is skipped where the first run
  shows that it writes less. Any other starts from what the first run settled on, and runs every line again.

## Why not

- **Running the mod once for each combination of its switches.** A mod with ten switches has thousands, and the answers
  would still have to be joined into conditions.
- **An SMT solver or a general library of decision diagrams.** The values here are ranges of whole numbers and the leaves
  are files, not Booleans, and an answer must be the same bytes on every machine.
- **An answer's types beside the run that makes them**, behind a feature that leaves the run out. Every crate of the run
  would carry the feature, and nothing would keep the types clear of it.
- **A query engine such as Salsa.** It follows inputs that change inside one process. Kept answers must outlive it.

## Left out

- **Mods that are not XXMI ini files.**
- **What one ini's run cannot tell another.** Left open, so a draw may be said to be made in a state more than it is:
  what `[Present]`'s `post` lines change, but where they take back what an override wrote. Not told, so a draw may be
  missed: that another ini nulled a resource, what a variable held in the first frames alone, and what a second ini's
  `[Constants]` set a variable to that a third writes while it runs the lists of the ini declaring it. The inis made at
  random keep clear of those three.
- **What the evaluator does not run**, a `[Preset*]`, a `store`, a `[Clear*]` section or a list copied into another,
  writes nothing. A slot written by an expression or as a range binds nothing, and a `handling = abort` stops nothing.
  No real mod known uses them but `store`.
- **The name of a value that a clock moves, in a condition.** A draw behind `if $t > 5`, where `$t` is set from `time`, counts as made in any
  state, and nothing in the answer says that it hangs on `$t`.
- **A timer that stops by itself**, `if $t < 5` then `$t = $t + 1`, stands where it starts, as a counter does: what it
  shows once it has run out is not told. No real mod known has one.
- **A switch that can hold fractions.** Conditions use whole numbers. The symbolic run keeps the input slot for shader
  parameters and for locating a dragged window. In a condition its value is unknown. A draw or key that tests it
  names it in `given_up`. Other switches still constrain the draw.
- **A draw made twice in one pass at one state**, wearing another texture each time, plainly and by a shader or by two, is
  one draw wearing one of them: nothing tells it from a draw each pass makes one way.
- **A global spelled by the path of an ini that declares no namespace** is read as another variable.
- **A list that runs itself** is followed 16 deep, where the loader goes on to 256.

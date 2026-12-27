# Clef

**Status:** partly built, 2026-12-27. Steps 1 to 4 and 6 of [the steps](#steps) are built, 5 in part. What Clef is, the
interface it is moving to, how its answers are kept, held right and made fast.

## Today

The crates here began as Overtone's evaluator. They read a mod right, as measured by the tests they came with, behind the
one door below, and one thing about them is wrong:

- **The same work again.** A mod whose inis test the game's textures is run once for each pipeline of the game and once
  for its outline and its shadow. Those runs share what they worked out, but each still reads the inis and runs them.

## What Clef is

1. **It answers one question: what do these inis do.** It opens no file, writes none, reads no clock, setting or
   environment, and names no game. What the inis cannot say, it asks.
2. **It has one door.** A mod is opened from every ini of it and those lent to it, then asked. The open mod holds the
   work its asks share.

   ```rust
   let m = Mod::open(framework, inis)?;
   m.ask(&Whole { inis }, world)                       // draws, switches, keys and menus
   m.ask(&Draws { inis }, world)                       // the draws alone, for one more pipeline
   m.ask(&Held { ini, states }, world)                 // what draws with some variables held
   m.ask(&Clicked { inis, clicks }, world)             // where clicks on a menu end
   m.ask(&Pressed { inis, runs, guarding }, world)     // where runs of key presses end
   ```

   Each ask is a type of its own that names what it is answered, so a caller matches on nothing. The mod's inis are
   given at once and named by their paths; which of the others each is read beside is Clef's to work out.

   A mod may name what only another mod holds. `Mod::wants` says so after opening and `clef::wanted` before.
   `xxmi_syntax::namespace::ran_in` reads the namespaces a document runs lists or shaders in. Both grouping and
   the evaluator use that scanner. A caller that needs controls beside a complete answer asks `Mod::interactive`.
   It can replay them together ([KEYS](KEYS.md)) or query constants with `Mod::with_probes` without receiving a program.

3. **What an answer rests on is the inis and questions with recorded replies.** `World` is one method over one closed
   enum: a texture's format, size, target or picture at a register, what a shader's pass writes at rest, which ini
   parameter weighs it, which file refines another. A question is as narrow as the test that asks it. A new kind is a
   variant. What the inis' texts test is asked before they run and the rest as a run comes to it, and an answer's
   questions are written down in their own order, so they are the same at any number of threads. A question has no
   effect: asked for a vertex stream a pass lays, a host says what it would be, and writes it when it likes.
4. **An answer is plain data.** Its types are one crate, `xxmi-answer`, over the conditions and expressions they
   hold, so a caller that only reads answers builds nothing that runs an ini. What a whole read hands out together
   (`clef::Read` and the keys' presses) stays with what makes it. It holds no program: what a caller read off one, a
   key's section, a namespace, the
   registers tested, is told beside the draws (`Stated`). Each distinct condition, and each name, is written once in its
   bytes, whatever holds it.
5. **What cannot be worked out is unknown, and named.** Work is counted and charged by the size of what it uses, against
   limits fixed before it starts, so neither shared work nor threads move them. A value or an `if` that grows past them
   is unknown, so what it decides may happen in any state, and the answer names it; the rest is answered. Inis that nest
   too deep, run too much or join too much in one draw are refused whole, `Refused::TooLarge`: what is left of them
   would be a guess. A lent ini that alone is past them is read for the variables it declares, and `Mod::cut` names it.
   An ask works on a thread of its own, with room to recurse as deep as the limits let it.

## Kept answers

Framework tables describe evaluation. Exporter contracts live in Libretto because changing how an
authoring tool names objects or reads metadata has no effect on a cached answer.

6. **An answer is kept under what it was read from.** `Mod::ask_kept` keys each ask by `READING`, the framework
   table and every INI's name and bytes. It stores the questions each answer used and returns an answer when
   today's replies match. Several pipelines can share a cache. Ask about the part being drawn first so a
   change to another part cannot invalidate an answer that never tested it.
7. **`READING` is this library's own number.** It moves with a case's expected answer or with how an answer is spelled,
   and only with them. A test pins the bytes of one answer beside it.
8. **The host keeps the bytes.** `Store` is two methods, read and write by name. A name says all its bytes rest on, so a
   host may lose any and never holds a wrong one, and bytes spoiled on a disk are found out by a digest before them. The
   digests are FNV-1a of 128 bits: enough against chance, and somebody who works out two inis of one name has only
   their own mod read wrong.
9. **The bytes are Clef's own spelling** (`packed`): each text and each newtype's value once, a number in as few bytes as
   it takes. A format off the shelf writes a condition again wherever it stands: 117 real mods took postcard five times
   the bytes. The types write themselves through serde, so a field added is a field kept.

## Held right

| Held by | What it catches |
| :--- | :--- |
| Cases: inis, the replies given and the answer, as text | a rule that moved unseen |
| The plain run at random states, against the answer at that state (`xxmi-settle`'s `agreement`), over inis made at random, alone and three that run each other's lists | a wrong answer in any state |
| The loader's own log of an ini | the dialect read otherwise than the loader reads it |
| Kept answers against fresh ones, over real mods (`clef-digest --kept`) | a field not written, a question left out |
| The bytes of one answer, pinned beside `READING` | a rule or a spelling changed with no bump |
| Real mods, by hand, against the build before ([COMPARE](COMPARE.md)) | what the cases do not reach |

## Made fast

Each is measured on the heaviest mods known before and after, and kept only where it pays.

Built:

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
  shader, the heaviest mod known, of twelve, took over three times the work: three times as long on one hand, twice on
  four and as long on sixteen, which ran the shaders side by side.
- **What one ask worked out the next one finds.** The game's draw passes are asked of an open mod one by one, and most of
  what their runs come to is the same: a condition joined, a value compared, a path split by what its slots hold. Each
  such answer is of the diagrams it is worked out from alone, and of the values an input can hold where one is worked
  with, so a run that is over leaves its answers to every run over the same names begun after it, any number of which read
  them at once. What the game replied is part of none, so passes that hear other replies share them too. Runs side by
  side share their joins as they are made.
- **A section entered as in a frame before is not run again.** A run goes round its frames until it rests, and a menu is
  read by a frame a key it presses; what a section touched is noted as it runs, and one that enters it holding the same
  takes what it left, at a statement's cost of the work a run may do. Every page of a menu starts from the one run that came to rest.
- **A draw is read by itself, and what its ways hold alike is read once.** What a draw draws from and wears is worked out
  apart from every other draw, side by side, and what one says of the draws around it is put together after, in the
  order they are written. A draw may have thousands of ways, one for each combination of the choices its registers
  hang on, but few of what any one reading takes: its buffers, its shaders' inputs and its sheets are each read once
  for all the ways that hold them alike, and only where each way holds is gathered way by way.

To come:

- **One read for every pipeline.** An ask about the outline or a shadow finds what the asks before it worked out, but
  still runs the inis under its own replies, and lists their draws again even where it runs them to the same conditions.
- **One table of nodes a mod.** Every diagram of an open mod shares one table, a node made once, and equality is a
  number compared. This is how decision diagram libraries are built. Today each diagram owns its nodes, and only whole
  operations are remembered. The table is [Tacet](https://github.com/tonewright/tacet)'s to grow, where a cover is worked
  out in one already.
- **A trial runs what its choice reaches.** A trial of a menu choice at rest is skipped where the first run says it
  writes less: a key writes a value only while the choice is not where every line sets it, or only steps the choice.
  Any other starts from what the first run settled on, and runs every line again.

## Steps

| Step | Lands | Gate |
| :--- | :--- | :--- |
| 1 | The evaluator standing alone | its own tests, on nothing of Overtone's |
| 2 | The heaviest mods timed and their answers digested by one command | the baseline every later step is held to |
| 3 | The one door, `World`, the questions an answer rests on | the same answers, no slower |
| 4 | Answers as data, no program leaving, the layers cut by it (built) | the same answers |
| 5 | The fast parts, one at a time | the same answers, each timed |
| 6 | Kept answers (built) | the same answer back, and nothing run |
| 7 | The limits, and inis made at random (built) | no real mod reaches the limits; both runs agree on the inis |
| 8 | Overtone over to Clef, its own evaluator deleted | every description the same |

Steps 5 to 7 may change places. The Libretto integration takes declarations and opaque replay controls from one
selection. Independent test oracles still compare programs directly. The host writes its own descriptions.

## Interactions across selections

A host can join independently opened folders later. Mod::interactive returns the Whole answer and one opaque
Control per selected ini. Mod::sources resolves the same paths for source facts beside a kept answer.
The first declaration and last assignment of a shared constant follow loader order, even when requested
backwards. Sequence and the asks Pressed and Clicked press keys by one rule, so they leave the same. What no run
can tell of a press is State::unsaid, and a replay past the limits is none. clicks tries menu paths from rest.
A stored Whole needs only linking for replay, and a cold read shares its programs. Mod::with_probes asks whether any part
draws with a constant held, by the names of the original selection; it and Held tell a run's calls by one rule.

## Source analysis

Libretto takes the identity scanner and grouping by buffer set. Neither is used by the interpreter. Keep menu
effects and conditional texture bindings here, where evaluation needs them. Libretto can present those results
without loading a second program. Its data comes from xxmi-answer. The draw reader exports operations and
its own result, with no second API for the types, the interpreter or the key reader. A consumer needing declarations reads Stated from Whole in request order.
From reading 9, `Stated::assignments` uses resolved slots and held constants in place of text matching.
Only consistent, unconditional writes give a fixed mesh scale. Flips and resets suggest bounds of up to
64 positions by qualified name. These hints stay separate from the values the evaluator finds.

## Why not

- **Kept inside Overtone.** Its own changes would land on it several times a day, and only a check would hold the border.
- **Written afresh.** Every rule of the loader and every quirk of real mods in these crates was learned from a mod that
  drew wrong. The structure is rebuilt; the rules are carried over with their tests.
- **An SMT solver or another diagram library.** The values here are intervals of numbers and the leaves files, not
  Booleans, and an answer must be the same bytes on every machine. Measured again if step 5 falls short.
- **An answer's types beside the run that makes them**, behind a feature that leaves the run out. Every crate of the run
  would carry the feature, and nothing would hold a type clear of what runs an ini. A crate a subject would be ten of a
  hundred lines each. Each run's crate still gives its own types out, so a caller of it needs no second one.
- **A query engine such as Salsa.** It follows inputs that move inside one process. Kept answers must outlive it.
- **A time limit.** A slow machine would read another mod than a fast one.

## Left out

- **Hashing a texture's file, decoding its pixels, reading a vertex buffer.** A host does these and answers questions.
- **Mods that are not XXMI inis.**
- **What one ini's run cannot tell another.** Left open, so a draw may be said to be made in a state more than it is:
  what `[Present]`'s `post` lines change, but where they take back what an override wrote. Not told, so a draw may be
  missed: that another ini nulled a resource, what a variable held in the first frames alone, and what a second ini's
  `[Constants]` set a variable to that a third writes while it runs the lists of the ini declaring it. The inis made at
  random keep clear of those three.
- **What the evaluator does not run**, a `[Preset*]`, a `store`, a `[Clear*]` section or a list copied into another,
  writes nothing. A slot written by an expression or as a range binds nothing, and a `handling = abort` stops nothing.
  No real mod known uses them but `store`.
- **A timer that stops by itself**, `if $t < 5` then `$t = $t + 1`, stands where it starts, as a counter does: what it
  shows once it has run out is not told. No real mod known has one.
- **A test between two whole numbers.** A condition is over whole numbers, so a switch that holds fractions, where a draw
  or a key hangs by it, is named among what was given up.
- **A draw made twice in one pass at one state**, wearing another sheet each time, plainly and by a shader or by two, is
  one draw wearing one of them: nothing tells it from a draw each pass makes one way.
- **A global spelled by the path of an ini that declares no namespace** is read as another variable.
- **A list that runs itself** is followed 16 deep, where the loader goes on to 256.

# Clef

**Status:** partly built, 2026-12-24. Steps 1 to 3 of [the steps](#steps) are built and 5 is begun. What Clef is, the
interface it is moving to, how its answers are kept, held right and made fast.

## Today

The crates here are Overtone's evaluator, standing alone. They read a mod right, as measured by the tests they came
with, behind the one door below, and two things about them are wrong:

- **The same work again.** A mod whose inis test the game's textures is run once for each pipeline of the game and once
  for its outline and its shadow, almost all of each run the same. A persistent menu is tried again a choice at a time.
- **Types and run in one.** A caller that needs only a condition builds the whole evaluator, and an answer still holds
  the mod's programs, which a caller reads facts off.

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

3. **What an answer rests on is the inis and questions with recorded replies.** `World` is one method over one closed
   enum: a texture's format, size, target or picture at a register, what a shader's pass writes at rest, which ini
   parameter weighs it, which file refines another. A question is as narrow as the test that asks it. A new kind is a
   variant. What the inis' texts test is asked before they run and the rest as a run comes to it, and an answer's
   questions are written down in their own order, so they are the same at any number of threads. A question has no
   effect: asked for a vertex stream a pass lays, a host says what it would be, and writes it when it likes.
4. **An answer is plain data.** It names conditions by number in one table of nodes, each distinct node once, and holds
   what a caller reads off a program today. No program leaves Clef.
5. **What cannot be worked out is unknown, and named.** Work is counted and charged by the size of what it uses, against
   limits fixed before it starts, so neither shared work nor threads move them. A value or an `if` that grows past them
   is unknown, so what it decides may happen in any state, and the answer names it; the rest is answered. Inis that nest
   too deep, run too much or join too much in one draw are refused whole, `Refused::TooLarge`: what is left of them
   would be a guess. An ask works on a thread of its own, with room to recurse as deep as the limits let it.

## Kept answers

6. **An answer is kept under what it was read from.** Its key is `READING`, a digest of the framework's table, the inis
   by name and bytes, and the ask. Beside it lie its questions, each with a digest of its reply. It holds where every
   reply is the same today. Today a test of one part's register is asked of every part its inis
   draw; it is asked of its own part alone first, or an answer is thrown away for a part it never tested.
7. **`READING` is this library's own number.** It moves with a case's expected answer, and only with it.
8. **The host keeps the bytes.** Clef spells an answer and reads it back; where the bytes lie is `Store`'s to say.

## Held right

| Held by | What it catches |
| :--- | :--- |
| Cases: inis, the replies given and the answer, as text | a rule that moved unseen |
| The plain run at random states, against the answer at that state (`xxmi-settle`'s `agreement`) | a wrong answer in any state |
| The loader's own log of an ini | the dialect read otherwise than the loader reads it |
| Kept answers against fresh ones | a rule changed with no bump, a question left out |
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

To come:

- **One run for every pipeline.** Which pipeline draws becomes a variable of the run like any switch, so the texture
  tests of all of them are answered in one pass, and each pipeline's draws are read off the one answer.
- **What opening read is kept.** Each ask parses and links its inis again and builds their programs, though from one
  pipeline to the next only the replies differ. The open mod keeps them, and such an ask starts at the replies.
- **One table of nodes a mod.** Every diagram of an open mod shares one table, a node made once, its operations
  remembered in it. Equality is a number compared, and what one draw worked out the next one finds. This is how decision
  diagram libraries are built. Today each diagram owns its nodes and an operation is forgotten as it ends. The table is
  [Tacet](https://github.com/tonewright/tacet)'s to grow, where a cover is worked out in one already.
- **A trial runs what its choice reaches.** One starts from what the first run settled on, and runs every line again.
  Refusing one from the first run's answer alone was tried and dropped: each rule that kept it right kept a trial.

## Steps

| Step | Lands | Gate |
| :--- | :--- | :--- |
| 1 | The evaluator standing alone | its own tests, on nothing of Overtone's |
| 2 | The heaviest mods timed and their answers digested by one command | the baseline every later step is held to |
| 3 | The one door, `World`, the questions an answer rests on | the same answers, no slower |
| 4 | Answers as data, the layers cut by it, no program leaving | the same answers |
| 5 | The fast parts, one at a time | the same answers, each timed |
| 6 | Kept answers | the same bytes back, and nothing run |
| 7 | The limits (built), and inis made at random | no real mod reaches them |
| 8 | Overtone over to Clef, its own evaluator deleted | every description the same |

Overtone moves over at step 8 in one change. Steps 5 to 7 may change places.

## Why not

- **Kept inside Overtone.** Its own changes would land on it several times a day, and only a check would hold the border.
- **Written afresh.** Every rule of the loader and every quirk of real mods in these crates was learned from a mod that
  drew wrong. The structure is rebuilt; the rules are carried over with their tests.
- **An SMT solver or another diagram library.** The values here are intervals of numbers and the leaves files, not
  Booleans, and an answer must be the same bytes on every machine. Measured again if step 5 falls short.
- **A query engine such as Salsa.** It follows inputs that move inside one process. Kept answers must outlive it.
- **A time limit.** A slow machine would read another mod than a fast one.

## Left out

- **Hashing a texture's file, decoding its pixels, reading a vertex buffer.** A host does these and answers questions.
- **Mods that are not XXMI inis.**

# Clef

**Status:** partly built, 2026-12-24. Steps 1 and 2 of [the steps](#steps) are built. What Clef is, the interface it is
moving to, how its answers are kept, held right and made fast.

## Today

The crates here are Overtone's evaluator, standing alone. They read a mod right, as measured by the tests they came
with, and three things about them are wrong:

- **Many ways in.** A mod is read by one call of nine arguments, closures among them, and settled, clicked and pressed
  by others. A caller keeps whole programs to ask them more. Nobody can say what an answer was read from.
- **The same work again.** A mod whose inis test the game's textures is run once for each pipeline of the game and once
  for its outline and its shadow, almost all of each run the same. A persistent menu is tried again a choice at a time.
- **Types and run in one.** A caller that needs only a condition builds the whole evaluator.

## What Clef is

1. **It answers one question: what do these inis do.** It opens no file, writes none, reads no clock, setting or
   environment, and names no game. What the inis cannot say, it asks.
2. **It has one door.** A mod is opened from every ini of it and those lent to it, then asked. The open mod holds the
   work its asks share.

   ```rust
   let m = clef::open(&inis, framework, store);
   m.ask(&Ask::Whole(folder), world)            // draws, switches, keys and menus
   m.ask(&Ask::Draws(folder), world)            // the draws alone, for one more pipeline
   m.ask(&Ask::Held(constant, value), world)    // what draws with a constant held
   m.ask(&Ask::Clicked(buttons), world)         // where a menu's click ends
   m.ask(&Ask::Pressed(chord, state), world)    // where a key's press ends
   ```

3. **What an answer rests on is the inis and questions with recorded replies.** `World` is one method over one closed
   enum: a texture's format, size, target or picture at a register, what a shader's pass writes at rest, which ini
   parameter weighs it, which file refines another. A question is as narrow as the test that asks it. A new kind is a
   variant, which fails to build until it can be spelled, answered and kept. A question has no effect: a vertex stream
   a pass lays is stated in the answer, and the host lays it.
4. **An answer is plain data.** It names conditions by number in one table of nodes, each distinct node once, and holds
   what a caller reads off a program today. No program leaves Clef.
5. **What cannot be worked out is unknown, and named.** Work is counted and charged by the size of what it uses, against
   a budget fixed before it starts, so neither shared work nor threads move it. Past it, the values still growing are
   unknown, the answer names each, and the rest of the mod is answered.

## Kept answers

6. **An answer is kept under what it was read from.** Its key is `READING`, a digest of the framework's table, the inis
   by name and bytes, and the ask. Beside it lie its questions in order, each with a digest of its reply. It holds where
   every reply is the same today, tried in order and left at the first that differs.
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

- **One run for every pipeline.** Which pipeline draws becomes a variable of the run like any switch, so the texture
  tests of all of them are answered in one pass, and each pipeline's draws are read off the one answer.
- **One table of nodes a mod.** Every diagram of an open mod shares one table, a node made once, its operations
  remembered in it. Equality is a number compared, and what one draw worked out the next one finds. This is how decision
  diagram libraries are built. Today each diagram owns its nodes and an operation is forgotten as it ends.
- **A trial starts from what stands.** A menu's choice is tried from the run that found it, as it is today, and only what
  the choice can reach is run again.

## Steps

| Step | Lands | Gate |
| :--- | :--- | :--- |
| 1 | The evaluator standing alone | its own tests, on nothing of Overtone's |
| 2 | The heaviest mods timed and their answers digested by one command | the baseline every later step is held to |
| 3 | The one door, `World`, laid streams out of the run | the same answers, no slower |
| 4 | Answers as data, the layers cut by it, no program leaving | the same answers |
| 5 | The fast parts, one at a time | the same answers, each timed |
| 6 | Kept answers | the same bytes back, and nothing run |
| 7 | The budget, and inis made at random | no real mod reaches it |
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

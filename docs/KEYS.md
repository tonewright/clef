# The XXMI Loader's Keys

**Status:** built, 2026-12-27. How the XXMI loader reads a `[Key*]` section and what a press of one does; [LOADER](LOADER.md) names the files cited.

## Reading one (IH `RegisterPresetKeyBindings` 1632, OV `Override::ParseIniSection` 24, `KeyOverrideCycle::ParseIniSection` 230)

- `key` and `back` take every value written for them. A section with neither warns "Missing Key=" and is ignored.
- A key value is first read whole as one name, so `Num 1` is the keypad's 1 (input.cpp `RegisterKeyBinding` 431). Otherwise it is split on spaces into words, every one a button held at once, each a name or `no_` and a name that must be up; `no_modifiers` is `no_ctrl no_alt no_shift no_lwin no_rwin`. One word that is neither a key nor a gamepad button drops the binding with "UNABLE TO PARSE KEY BINDING" (`InputButtonList` 351).
- A name is a single letter or digit, `0x` and hex, or, with any `VK_` prefix gone, an entry of the name table, case ignored (vkeys.h `ParseVKey` 170). The table names punctuation by its character and its shifted one (`_` and `-`'s key are both 0xBD as `_`), and a bare `-`, `+`, `*` are the keypad's.
- `type` is `activate`, `hold`, `toggle` or `cycle`; `delay` and `release_delay` are ints.
- A line whose key is an ini param or begins with `$` sets it; a variable must exist.
- `transition`, `release_transition`, `transition_type`, `release_transition_type`, `condition` and `run` are single values outside a cycle, where the transitions are ints; `condition` is an expression with the restricted operands ([EXPRESSIONS](EXPRESSIONS.md)) and, outside a cycle, is cut at 259 characters; `run` names a CommandList section.
- In a `cycle` every one of those, and every param and variable, is a comma-separated list stepped together; `wrap` and `smart` are bools.
- A cycle has as many positions as its longest list, a transition's among them, and an entry that is no number still counts as one (`KeyOverrideCycle::ParseIniSection`). A shorter list holds its last entry at every later position, since `KeyOverrideCycleParam::next` leaves the entry it stopped on.
- Every setting is read from the first-wins map (LOADER §4).

## Pressing one (OV `Override::Activate`, `Override::Deactivate`, `KeyOverrideCycle::DownEvent`, `OverrideTransition::UpdateTransitions`)

- Keys are looked at once a frame, all of them, by the name each section is registered under.
- A key whose `condition` is false does nothing as it is pressed; letting go of a `hold` asks none. A cycle has stepped
  by then, as the condition is its new position's.
- A key runs its list at once, but what it sets waits until every key was looked at. So no list or condition sees what
  another key of the frame set; a cycle finding its place by `smart` does.
- The `post` lines of a cycle's and an `activate`'s list run after that, on the values set, or on the first step towards
  them where a `transition` takes time.
- A `hold` sets its values while it is down and puts them back as it is let go; a `toggle` does so at every second
  press. Letting go runs the list's `post` lines, on the values still held, and none of its others.
- A value two keys hold goes back to what it was before both, once the last of them lets go.
- A cycle steps to its next position, `back` to the one before; without `wrap` one at its end does nothing. `back` is no
  key of any other type. Under `smart` it first finds where it is: its own position while that one's values all hold,
  else the first whose do. One that has no position yet goes to its first, and by `back` to its last.
- A position of a cycle runs the `run` entries of every position before it too, the last again for each position past
  the list's end, as the loader never empties the list it adds them to. Clef runs the position's own alone.
- `release_transition` is only for a `hold` or a `toggle` let go.
- A `transition` moves a value through every number between over its time, so whatever hangs on such a variable may be
  seen at any of them.

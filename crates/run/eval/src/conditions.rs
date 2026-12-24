// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The condition over a program's inputs each of its lines runs under at rest,
//! from one run rather than one run per combination of them.
//!
//! An input is never given a value. A branch on one runs both ways, and what
//! the two ways write is joined case by case; a branch on anything else runs as
//! `xxmi_settle::settle` runs it. The condition a line runs under is only worked out
//! for a line that runs, so a table of flags set under thirty arms costs its
//! values and no conditions.

mod closed;
pub use xxmi_menu::{rows, Button, Clicks, Icon, Menu, Press, Row, Stands};
pub use machine::cursor_axis;
mod composes;
mod computes;
pub use computes::{Away, Computed};
mod exported;
mod held;
pub(crate) use exported::ITSELF;
mod known;
pub use known::Merged;
mod machine;
mod merged;
pub(crate) use machine::{away, saved::Saver};
mod pass;
mod pictures;
mod shader;
mod swapped;
pub use swapped::Swap;
pub use shader::{both_sides, Shader};
mod reading;
mod remapped;
mod ways;
pub use ways::whole;
pub use xxmi_pieces::Piece;
mod wrote;

pub(crate) use wrote::Wrote;
use xxmi_bound::Holding;
pub(crate) use xxmi_bound::{cell_of, game_slot, is_game, saved, slot_of, standing, unsaved_of, writer, wrote};

use std::borrow::Cow;
use std::collections::BTreeSet;

use std::sync::Arc;

use fx_hash::{FxMap, FxSet};

use crate::{Index, Program};
use super::symbolic::{Joins, Leaf, Sym};
use super::{Host, Importer};
use xxmi_logic::{Condition, Diagram, Rows};
use xxmi_syntax::{Register, Stage};

type When = Diagram<bool>;

/// What a resource holds, by the name each resource goes by across the load set.
pub type Holds = Diagram<String>;

#[derive(Default, Clone, PartialEq)]
pub(crate) struct Given {
    pub(crate) variables: FxMap<String, Sym>,
    pub(crate) held: FxMap<String, Holds>,
    pub(crate) starts: FxMap<String, f64>,
}

const HOME: u32 = u32::MAX;
const STATE: u32 = u32::MAX - 1;
const EARLIER: u32 = u32::MAX - 2;

/// The variables somebody moves, and what each can hold.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Inputs {
    /// Each variable somebody moves, and the values it is known to hold.
    pub values: FxMap<String, Vec<f64>>,
    /// The variables whose [`Self::values`] are all they ever hold: an arm no state of them reaches is never run.
    pub closed: FxSet<String>,
    /// Detected and not kept: what is on screen this frame, which a key's `condition` asks and nobody chooses.
    pub watching: FxSet<String>,
    /// The variables the loader's own registry holds, which no ini decides.
    pub hosted: FxSet<String>,
    /// Counters, an animation's clock, and menu choices nothing drawn needs: a run at rest takes none of their steps,
    /// only a number written to one, and a frame worked out from `time` as it is at 0.
    pub resting: FxSet<String>,
    /// Set by the frame to two numbers or more, under what the frame moves and by no switch: the loader reads it in
    /// play, so a key's guard leaves it unjudged where it rests at one number.
    pub framed: FxSet<String>,
    /// Each copy, by the variable it copies: a copy of a switch is read as that switch; another stands in for what it
    /// copies, held as one except after a run that surely makes it.
    pub copies: FxMap<String, String>,
    /// Variables no line reads before writing them, which a run joins only where a line still to come reads them.
    pub scratch: FxSet<String>,
    /// Variables no line of the mod reads: a write of one changes nothing it draws.
    pub unread: FxSet<String>,
    /// Variables of another mod whose namespace an ini read beside declares: none takes what that ini works out for it.
    pub theirs: FxSet<String>,
    /// A resource bound under a test only partly of game state holds what the way that writes it gave it, as under one
    /// wholly of it: where a draw that test leaves unknown is read again.
    pub takes_written: bool,
}

impl Inputs {
    pub(crate) fn only(&self, names: &FxSet<&str>) -> Self {
        let copies: FxMap<String, String> = self.copies.iter().filter(|(name, _)| names.contains(name.as_str())).map(|(name, of)| (name.clone(), of.clone())).collect();
        let names: FxSet<&str> = names.iter().copied().chain(copies.values().map(String::as_str)).collect();
        let kept = |set: &FxSet<String>| set.iter().filter(|name| names.contains(name.as_str())).cloned().collect();
        let values = self.values.iter().filter(|(name, _)| names.contains(name.as_str())).map(|(name, values)| (name.clone(), values.clone())).collect();
        let (watching, hosted, resting, framed) = (kept(&self.watching), kept(&self.hosted), kept(&self.resting), kept(&self.framed));
        let (scratch, unread, theirs, closed) = (kept(&self.scratch), kept(&self.unread), kept(&self.theirs), kept(&self.closed));
        Self { values, closed, watching, hosted, resting, framed, copies, scratch, unread, theirs, takes_written: self.takes_written }
    }

    pub(crate) fn switch(&self, name: &str) -> Option<&Vec<f64>> {
        self.values.get(name).filter(|_| !self.hosted.contains(name))
    }

    pub(crate) fn switch_copied(&self, name: &str) -> Option<&String> {
        self.copies.get(name).filter(|source| self.switch(source).is_some())
    }
}

/// What each line of a program ran under at rest.
#[derive(Debug, Clone)]
pub struct Conditions {
    index: Arc<Index>,
    /// By entry row and statement.
    ran: FxMap<usize, When>,
    /// By statement, from any row.
    anywhere: FxMap<usize, When>,
    /// Whether it came to rest.
    pub steady: bool,
    /// Worked out for no line: every one reads as always.
    unconditioned: bool,
    pub(crate) met_written: bool,
    pub(crate) binds: Vec<(crate::Range, u32, bool)>,
    /// Each `[Key*]`'s positions, by lowercased section.
    pressed: FxMap<String, Vec<Position>>,
    /// By entry row and statement: each way a draw was reached, and what the slots a command list bound held.
    shots: FxMap<(usize, u32, u32), Vec<Shot>>,
    /// By entry row, the other ini's position and the pass's section: each way a pass in another ini was run.
    away: FxMap<(usize, u32, u32), Vec<Shot>>,
    merged_away: FxMap<(usize, u32, u32), Vec<Shot>>,
    composes: composes::Composes,
    passes: Passes,
    pub(crate) shaders: Vec<Shader>,
    pub(crate) inputs: Vec<String>,
    pub(crate) params: FxMap<u32, String>,
    pub(crate) rest: FxMap<String, Sym>,
    pub(crate) held: FxMap<String, Holds>,
    pub(crate) holds: FxMap<String, Holds>,
    beyond: Vec<String>,
    pictures: Vec<xxmi_program::PictureFilter>,
    swaps: swapped::Swaps,
    expanded: ways::Expanded,
    savers: FxMap<usize, Saver>,
    passes_wrote: Wrote,
    given_up: Vec<String>,
    merged: FxMap<usize, Option<(usize, bool)>>,
}

/// One position of a `[Key*]`: when a press there is taken, and what it writes, as functions of the state it is
/// pressed at.
#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    /// Where the press is taken, over the inputs; always where the position states no condition.
    pub guard: When,
    /// What its `run` list writes before the values, each over the state the list starts from.
    pub before: Vec<(String, Sym)>,
    /// The values it sets.
    pub sets: Vec<(String, f64)>,
    /// What its `run` list writes after them, each over the state it then starts from, then what the frame after the
    /// press writes where `[Present]` resets a variable it sets.
    pub after: Vec<(String, Sym)>,
    /// Where it runs a list, everything a press writes over the state it is pressed at, but `unsaid`: groups of pieces
    /// that read no variable in common, each group's first piece whose `when` holds written.
    pub groups: Vec<Vec<Piece>>,
    /// What a list it runs writes that no piece can say: a value the state's known values give no number for.
    pub unsaid: Vec<String>,
    /// Whether its condition reads what the ini's own overrides set: whether one of its meshes is on screen.
    pub on_screen: bool,
    /// Whether it runs a list the load set holds, or the frame after it writes a preset.
    pub runs: bool,
}

/// A [`Piece`] spelled: where it holds as a condition, and the values it sets.
pub type Spelled = (Condition, Vec<(String, f64)>);

/// One position of a `[Key*]` with its guard and its pieces spelled as conditions.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    pub guard: Condition,
    /// Where a press there writes what.
    pub groups: Vec<Vec<Spelled>>,
    pub unsaid: Vec<String>,
    /// Whether its condition reads whether one of the ini's meshes is on screen.
    pub on_screen: bool,
    /// Whether it runs a list the load set holds, or the frame after it writes a preset.
    pub runs: bool,
}

/// A draw reached one way: the branches around it, and each bound slot's value.
type Shot = (When, Holding);

// A shot of a run of a compute pass holds the variables the framework's passes read at these positions past
// every slot, so they are enumerated with the slots; a reader of a shot's slots stops before them.
const WATCHED: u32 = u32::MAX - 8;
// A shot of a draw holds the custom shaders it is drawn under past SHADED, outermost first, and the ini parameters set
// when it draws past PARAMS, each at its variable's slot.
const SHADED: u32 = WATCHED - 64;
const PARAMS: u32 = SHADED - (1 << 20);
const TESTED: u32 = u32::MAX;

fn positions(slot: &str) -> bool {
    Register::Vertex.spells(0, slot)
}

/// What an ini parameter holds at a draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Param<'a> {
    Number(f64),
    /// The value of a variable, by its name.
    Variable(&'a str),
    /// The loader's `time` in seconds, times this.
    Time(f64),
    /// A side of the picture the draw renders into, in pixels.
    Screen(xxmi_logic::symbolic::Side),
    Unknown,
}

/// One way a draw happens: when, and what each slot a command list bound holds for it.
///
/// Borrowed from the conditions it came out of, and its `when` is spelled only where a caller asks for it with
/// [`Conditions::condition`]. A real library replays 21,822 draws, and all but a few hundred bind one buffer per
/// slot whichever branch they came through: spelling all those conditions cost more than working them out did.
#[derive(Debug, Clone, PartialEq)]
pub struct Run<'a> {
    /// When it happens.
    pub when: Cow<'a, When>,
    /// By slot, as a position in the bindings the program named, sorted; see [`Conditions::slot`].
    pub bound: Vec<(u32, Binding<'a>)>,
    /// The custom shaders it is drawn under, outermost first.
    pub shaders: Vec<&'a Shader>,
    /// The ini parameters set when it draws, by name, each by condition, the same for every way of one path to it:
    /// one row that always holds where it takes one value, and unknown where it takes an unknown one on that path.
    pub params: Vec<(&'a str, Rows<Param<'a>>)>,
    /// Whether it lies under a test of the game's shader: a way through an arm [`crate::derived::shader_derived`] marked.
    pub tested: bool,
    /// By slot, sorted: the statement whose pass last wrote what the slot holds, where a pass wrote it.
    pub wrote: Vec<(u32, usize)>,
    /// By slot, sorted, the table of each slot its game texture's own identity decides,
    /// read by [`Conditions::swap`]: `bound` holds what it holds where the game binds a texture no section names.
    pub swaps: Vec<(u32, u32)>,
    values: Vec<Option<f64>>,
}

/// One run of the framework's remappers: its line, its pass as [`crate::Framework::remapper_pass`] says, whether the
/// framework's own rather than a copy a mod ships, and the numbers each variable of [`crate::Remapper`] holds there
/// across the ways the loader reaches it, each once and ascending; none where a way holds it unread, or at a run it never
/// reaches.
#[derive(Debug, Clone, PartialEq)]
pub struct Remapped {
    pub line: usize,
    /// The statement running it, which [`Run::wrote`] names.
    pub run: usize,
    pub pass: Importer,
    pub framework: bool,
    pub map: Vec<f64>,
    pub count: Vec<f64>,
    pub length: Vec<f64>,
    pub weights: Vec<f64>,
    /// Whether a way to it writes the map it reads: none, and a forward run reads its whole table from its start.
    pub written: bool,
    /// What each way to a forward run bound at its registers.
    pub palettes: Vec<Palette>,
}

/// What a run of a forward remapper bound at its map, at the merged skeleton it reads and at the palette it writes,
/// each the resource it names there, lowercased.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub table: Option<String>,
    pub skeleton: Option<String>,
    pub palette: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Passes {
    pub(crate) runs: Vec<(usize, String, bool)>,
    pub(crate) merger_at: Option<usize>,
    pub(crate) remapper_at: Option<usize>,
    pub(crate) forward: Option<crate::Forward>,
    pub(crate) known: FxMap<usize, (crate::Known, bool)>,
    pub(crate) copies_away: FxMap<(u32, u32), String>,
    pub(crate) merged_copies: FxSet<(u32, u32)>,
    pub(crate) slots: computes::Slots,
}

/// What a slot holds at a draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Binding<'a> {
    /// What the game bound, which no line replaced.
    Game,
    Null,
    /// A `[Resource*]`, lowercased.
    Resource(&'a str),
    /// What the game bound at another register, saved and bound back here: that register, as a binding names it, and
    /// the row of the override that alone saved it, where one did.
    Saved(&'a str, Option<usize>),
    /// [`Self::Saved`] copied at `[Present]` into a resource read the frame after: what the game bound there in the
    /// frame before.
    Kept(&'a str, Option<usize>),
    /// The framework merger's skeleton at a constant buffer, bound from a pool it writes or a copy of one slot for slot:
    /// this frame's merge, or where `before` that of the frame before's bones.
    Merged { before: bool },
    /// Something the run cannot tell.
    Unknown,
}

impl Conditions {
    /// Every line as always, for a reader asking what an ini holds rather than when it runs.
    pub fn none() -> Self {
        Self {
            index: Arc::default(),
            ran: FxMap::default(),
            anywhere: FxMap::default(),
            steady: true,
            unconditioned: true,
            savers: FxMap::default(),
            passes_wrote: Wrote::default(),
            given_up: Vec::new(),
            merged: FxMap::default(),
            met_written: false,
            binds: Vec::new(),
            pressed: FxMap::default(),
            shots: FxMap::default(),
            away: FxMap::default(),
            merged_away: FxMap::default(),
            composes: composes::Composes::default(),
            passes: Passes::default(),
            shaders: Vec::new(),
            inputs: Vec::new(),
            params: FxMap::default(),
            rest: FxMap::default(),
            held: FxMap::default(),
            holds: FxMap::default(),
            beyond: Vec::new(),
            pictures: Vec::new(),
            swaps: swapped::Swaps::default(),
            expanded: ways::Expanded::default(),
        }
    }

    pub(crate) fn renumbered(mut self, programs: &[usize]) -> Self {
        if programs.iter().enumerate().all(|(at, &q)| at == q) {
            return self;
        }
        let at = |q: u32| if q == HOME { HOME } else { programs[q as usize] as u32 };
        self.shots = self.shots.into_iter().map(|((row, q, line), shots)| ((row, at(q), line), shots)).collect();
        self.away = self.away.into_iter().map(|((row, q, section), shots)| ((row, at(q), section), shots)).collect();
        self.merged_away = self.merged_away.into_iter().map(|((row, q, line), shots)| ((row, at(q), line), shots)).collect();
        self.composes.last.iter_mut().for_each(|one| one.program = at(one.program));
        self.composes.guarded.iter_mut().filter_map(|(away, _)| away.as_mut()).for_each(|program| *program = programs[*program]);
        self.passes.copies_away = std::mem::take(&mut self.passes.copies_away).into_iter().map(|((q, line), target)| ((at(q), line), target)).collect();
        self.passes.merged_copies = std::mem::take(&mut self.passes.merged_copies).into_iter().map(|(q, line)| (at(q), line)).collect();
        self.passes.slots.renumbered(&at);
        self.passes_wrote.away.iter_mut().for_each(|(program, _)| *program = programs[*program]);
        self.shaders.iter_mut().filter(|shader| shader.program != usize::MAX).for_each(|shader| shader.program = programs[shader.program]);
        self
    }

    /// The resources `resource` holds at rest where a copy fills it, by the name it goes by across the load set: a
    /// texture an ini fills once from a file and its own shader then writes reads as that file.
    pub fn holds(&self, resource: &str) -> Option<&Holds> {
        self.holds.get(resource)
    }

    /// Every way the draw on `line` happened when the loader entered `entry`, with what each bound slot held.
    pub fn runs(&self, entry: Option<usize>, line: usize) -> Vec<Run<'_>> {
        self.runs_beside(entry, line, None)
    }

    /// [`Self::runs`] for a draw in a list another ini of the load set holds, by that ini and the draw's line in it,
    /// reached from the `run` on `line`.
    pub fn runs_beside(&self, entry: Option<usize>, line: usize, beside: Option<(usize, usize)>) -> Vec<Run<'_>> {
        let (Some(row), Some(id)) = (entry, self.id(line)) else { return Vec::new() };
        let (program, theirs) = beside.map_or((HOME, HOME), |(program, theirs)| (program as u32, theirs as u32));
        let Some(shots) = self.shots.get(&(row * self.index.statements + id, program, theirs)) else { return Vec::new() };
        let mut out: Vec<Run<'_>> = Vec::new();
        self.ways(shots, &mut out);
        out
    }

    /// What `line` of another program ran under where `line` of this one ran its list, joined over every way it took.
    pub fn within_beside(&self, entry: Option<usize>, line: usize, beside: (usize, usize)) -> Option<Condition> {
        let mut runs = self.runs_beside(entry, line, Some(beside)).into_iter();
        let first = runs.next()?.when.into_owned();
        Some(Condition::of(&runs.fold(first, |all, run| all.or(&run.when))))
    }

    fn known_as<'s>(&'s self, want: impl Fn(crate::Known) -> bool + 's) -> impl Iterator<Item = (usize, crate::Known, bool)> + 's {
        self.passes.runs.iter().filter_map(move |(id, ..)| self.passes.known.get(id).filter(|(known, _)| want(*known)).map(|&(known, theirs)| (*id, known, theirs)))
    }

    /// The registers the framework's palette pass reads its table and skeleton at and writes its palette at.
    pub fn forward(&self) -> Option<&crate::Forward> {
        self.passes.forward.as_ref()
    }

    /// What the custom shader `section`, lowercased, draws into, where it is a texture of the mod's own that a
    /// register is bound to, a bind the program leaves out.
    pub fn renders(&self, section: &str) -> Option<&xxmi_program::Rendered> {
        self.index.rendered(section)
    }

    /// The lines of every draw the loader reached when it entered `entry`, in some state: a draw of the program's own,
    /// never the range the game draws that an override matches.
    pub fn drawn_from(&self, entry: Option<usize>) -> Vec<usize> {
        let Some(row) = entry.filter(|_| !self.unconditioned) else { return Vec::new() };
        let ran = |id: usize| self.ran.get(&(row * self.index.statements + id)).is_some_and(|when| !when.is_never());
        let draws = |id: u32| id != u32::MAX && self.index.draws.get(id as usize).copied().unwrap_or(false);
        self.index.lines.iter().enumerate().filter(|(_, &id)| draws(id) && ran(id as usize)).map(|(line, _)| line).collect()
    }

    /// What each pass of the mod's own that nothing knows runs, lowercased, where a draw the loader reached when it
    /// entered `entry` binds what it writes as an index, a vertex buffer or a vertex shader's constants.
    pub fn computed_into(&self, entry: Option<usize>) -> Vec<&str> {
        let unknown: Vec<&(usize, String, bool)> = self.passes.runs.iter().filter(|(id, _, local)| *local && !self.passes.known.contains_key(id)).collect();
        let Some(row) = entry.filter(|_| !unknown.is_empty()) else { return Vec::new() };
        let drawing = |held: Register| matches!(held, Register::Index | Register::Vertex | Register::Constants(Stage::Vertex));
        let draws: Vec<usize> = (0..self.index.statements).filter(|&id| self.index.draws.get(id).copied().unwrap_or(false)).collect();
        let drawn: FxSet<&str> = draws.into_iter().flat_map(|id| self.bound_at(id, row, &|slot| xxmi_syntax::slot(slot).is_some_and(|(held, _)| drawing(held)))).collect();
        let written = |id: usize| (0..=self.index.rows).any(|row| self.bound_at(id, row, &|slot| self.passes.slots.runs.reaches(id, slot)).iter().any(|name| drawn.contains(name)));
        unknown.into_iter().filter(|(id, ..)| written(*id)).map(|(_, target, _)| target.as_str()).collect()
    }

    fn bound_at(&self, id: usize, row: usize, slot: &dyn Fn(&str) -> bool) -> BTreeSet<&str> {
        let mut out = BTreeSet::new();
        if let Some(shots) = self.shots.get(&(row * self.index.statements.max(1) + id, HOME, HOME)) {
            self.ever_held(shots, slot, &mut out);
        }
        out
    }

    /// Which slot a name is, for a caller that asks the same few of every run.
    pub fn slot(&self, name: &str) -> Option<u32> {
        self.bindings().position(|had| had == name).map(|at| at as u32)
    }

    /// What a resource written `written`, lowercased, binds as: the pool where a character's instance indexes its slot,
    /// else itself.
    pub fn bound_as<'n>(&'n self, written: &'n str) -> &'n str {
        self.index.pooled.iter().find(|(had, _)| had == written).map_or(written, |(_, pool)| pool.as_str())
    }

    /// Whether any draw was reached under a custom shader that sets anything.
    pub fn shaded(&self) -> bool {
        !self.shaders.is_empty()
    }

    /// The binding at `slot`, as [`Run::bound`] numbers it: a register or a `[Resource*]`, lowercased.
    pub fn named(&self, slot: u32) -> Option<&str> {
        self.bindings().nth(slot as usize).map(String::as_str)
    }

    /// Each binding's `ps-tN` register, by its position among the program's bindings.
    pub fn sheet_registers(&self) -> Vec<Option<u32>> {
        self.bindings().map(|name| xxmi_syntax::pixel_texture(name)).collect()
    }

    fn bindings(&self) -> impl Iterator<Item = &String> {
        self.index.bindings.iter().chain(&self.beyond)
    }

    /// Each binding a library's list sets a role in for the draws after it, by its position among the program's
    /// bindings and those of the inis it runs lists of: the namespace and spelling of the role, and the resource it
    /// copies, which a draw holds where nothing bound that resource.
    pub fn sheet_roles(&self) -> Vec<Option<(&str, &str, &str)>> {
        let names: Vec<&str> = self.bindings().map(String::as_str).collect();
        let mut out = vec![None; names.len()];
        for a in crate::applied(&names) {
            out[a.slot] = Some((a.namespace, a.spelled, names[a.resource]));
        }
        out
    }

    /// A run's condition, spelled.
    pub fn condition(&self, when: &When) -> Condition {
        Condition::of(when)
    }

    fn run<'a>(&'a self, when: Cow<'a, When>, params: Vec<(&'a str, Rows<Param<'a>>)>, bound: &[(u32, Sym)], leaves: &[Leaf]) -> Run<'a> {
        let mut run = Run { when, bound: Vec::new(), shaders: Vec::new(), params, tested: false, wrote: Vec::new(), swaps: Vec::new(), values: Vec::new() };
        let mut shaded: Vec<(u32, &Shader)> = Vec::new();
        let mut leaves = leaves.iter();
        for slot in bound.iter().map(|(slot, _)| slot).filter(|slot| ways::cased(**slot)) {
            let Some(&leaf) = leaves.next() else { break };
            match *slot {
                TESTED => run.tested = true,
                at if at >= WATCHED => run.values.push(number(leaf)),
                at if at >= SHADED => shaded.extend(number(leaf).and_then(|n| self.shaders.get(n as usize)).map(|shader| (at, shader))),
                at => {
                    run.swaps.extend(self.swaps.table(leaf).map(|table| (at, table)));
                    let leaf = self.swaps.otherwise(leaf);
                    if let Leaf::Num(n) = leaf {
                        run.wrote.extend(writer(n).map(|by| (at, by)));
                    }
                    run.bound.push((at, self.held_at(at, leaf)));
                }
            }
        }
        run.bound.sort_by_key(|(slot, _)| *slot);
        run.wrote.sort_unstable();
        run.swaps.sort_unstable();
        shaded.sort_by_key(|(at, _)| *at);
        run.shaders = shaded.into_iter().map(|(_, shader)| shader).collect();
        run
    }

    /// Each position of the key `section` as conditions over the state: where a press there is taken, and where it runs a
    /// list, what it writes where.
    pub fn taken(&self, section: &str) -> Vec<Taken> {
        let piece = |p: &Piece| (Condition::of(&p.when), p.sets.clone());
        self.pressed(section).iter().map(|p| Taken { guard: Condition::of(&p.guard), groups: p.groups.iter().map(|g| g.iter().map(piece).collect()).collect(), unsaid: p.unsaid.clone(), on_screen: p.on_screen, runs: p.runs }).collect()
    }

    /// The variables and slots whose value grew past what the run follows, so what they decide reads as unknown, as
    /// the ini spells them (`$name`, `ps-t100`).
    pub fn given_up(&self) -> &[String] {
        &self.given_up
    }

    /// Each position of the key `section`, in the order a press steps them; none for a section it does not know.
    pub fn pressed(&self, section: &str) -> &[Position] {
        self.pressed.get(&section.to_ascii_lowercase()).map_or(&[], Vec::as_slice)
    }

    /// The condition `line` ran under when the loader entered `entry`; never where it did not run.
    pub fn at(&self, entry: &str, line: usize) -> Condition {
        self.within(self.entry(entry), line)
    }

    /// Where the loader enters the section `entry`, for [`Conditions::within`]: a reader walking a section's lines
    /// looks it up once.
    pub fn entry(&self, entry: &str) -> Option<usize> {
        if self.unconditioned {
            return None;
        }
        self.index.sections.get(&entry.to_ascii_lowercase()).and_then(|&at| self.index.entries[at])
    }

    /// [`Index::followed`]: a line of the second section is run in the first's draw, as [`Conditions::runs`] of the first's
    /// entry gives it.
    pub fn followed(&self) -> Vec<(&str, &str)> {
        self.index.followed()
    }

    /// [`Conditions::at`], for a section [`Conditions::entry`] found.
    pub fn within(&self, entry: Option<usize>, line: usize) -> Condition {
        if self.unconditioned {
            return Condition::always();
        }
        let found = entry.and_then(|row| {
            let id = self.id(line)?;
            self.ran.get(&(row * self.index.statements + id))
        });
        found.map_or_else(Condition::never, Condition::of)
    }

    /// The condition `line` ran under from any section; never where it did not run.
    pub fn line(&self, line: usize) -> Condition {
        if self.unconditioned {
            return Condition::always();
        }
        let found = self.id(line).and_then(|id| self.anywhere.get(&id));
        found.map_or_else(Condition::never, Condition::of)
    }

    fn id(&self, line: usize) -> Option<usize> {
        self.index.lines.get(line).filter(|&&id| id != u32::MAX).map(|&id| id as usize)
    }
}

fn watched(bound: &[(u32, Sym)], at: Option<usize>) -> [Option<Vec<f64>>; 4] {
    let mut out = std::array::from_fn(|_| None);
    let Some(at) = at else { return out };
    let first = WATCHED + at as u32;
    for (slot, value) in bound.iter().filter(|(slot, _)| (first..first + 4).contains(slot)) {
        out[(slot - first) as usize] = value.leaves().map(|leaf| number(*leaf)).collect();
    }
    out
}

fn number(leaf: Leaf) -> Option<f64> {
    match leaf.modelled() {
        Leaf::Num(n) => Some(n),
        Leaf::Unknown | Leaf::Input(_) | Leaf::Clock(_) | Leaf::Sighted(_) | Leaf::Screen(..) | Leaf::Either(_) => None,
    }
}

/// Run `program` over `inputs` to rest, the overrides drawn as `host` says.
///
/// A section nothing in the file runs — a command list a key or another ini
/// calls — is run once more on its own, so its lines carry the conditions inside it.
pub fn conditions(program: &Program, host: &dyn Host, inputs: &Inputs) -> Conditions {
    pass::run(&[program], &[host], &[crate::Reach::default()], 0, (inputs, &Given::default()), None)
}

pub(crate) fn conditions_given(programs: &[&Program], hosts: &[&dyn Host], reach: &[crate::Reach], at: usize, given: (&Inputs, &Given), joins: Option<&Joins>) -> Conditions {
    pass::run(programs, hosts, reach, at, given, joins)
}

pub(crate) fn clicks_given(programs: &[&Program], hosts: &[&dyn Host], reach: &[crate::Reach], at: usize, inputs: &Inputs, given: &Given, tables: &[Clicks]) -> Menu {
    let mut menu = xxmi_menu::paged(&|page| machine::clicked(programs[at], hosts[at], inputs, given, machine::Beside::of(programs, hosts, reach, at, None), (tables, at, page)));
    if !menu.over {
        menu.waits = tables.get(at).into_iter().flat_map(|table| &table.waits).map(|&slot| programs[at].index.names[slot].clone()).collect();
    }
    menu
}

#[cfg(test)]
mod tests;

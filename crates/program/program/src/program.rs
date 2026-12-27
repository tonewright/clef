// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! An ini read as the program the loader runs: sections of statements, with
//! the `if` blocks nested rather than flattened.
//!
//! Every variable and host name is a slot, every statement that matters an id,
//! every `run` its target's position, all fixed at reading — so a run indexes
//! vectors and never hashes a name. Reading is one pass that lowercases only
//! the names it keeps and skips what can never run: `[Resource*]` bodies, and
//! lines that neither set, call, draw nor bind.

use std::sync::Arc;

use fx_hash::{FxMap, FxSet};
use serde::{Deserialize, Serialize};

use xxmi_logic::expr::{Expr, Names, Node};
use super::filters::Tags;
use xxmi_cycle::Stepping;
use xxmi_facts::Facts;
use super::names::{is_parameter, Namer, PARAMETER};
use xxmi_syntax::{link::run_target, Register, SectionKind};

/// One ini, ready to run.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Program {
    /// Every section, in file order.
    pub sections: Vec<Section>,
    /// Whether a slot starts at 0 when nothing has written it yet: a global some
    /// statement assigns, or an ini parameter. Anything else asks the host.
    pub zero: Vec<bool>,
    /// Whether a section other than `[Constants]` writes a slot.
    pub written_past_constants: Vec<bool>,
    /// Whether `[Constants]` declares a slot `persist`.
    pub persist: Vec<bool>,
    pub(crate) globals: Vec<bool>,
    pub(crate) keys: Vec<Key>,
    /// The namespace the file declares, keyed as the loader keys it.
    pub(crate) namespace: Option<String>,
    pub(crate) declared: Option<String>,
    /// Every expression's nodes.
    pub nodes: Vec<Node>,
    /// Its names and positions, shared with every run's answer.
    pub index: Arc<Index>,
    /// Each `run` of a list the ini does not hold, by statement id, as the run names it: one another ini holds.
    pub elsewhere: FxMap<usize, String>,
    pub(crate) tags: Tags,
    /// By expression node: whether a condition there is false wherever the shader-derived variables it reads rest,
    /// as `xxmi-eval`'s `derived` marks it.
    pub unreached: Vec<bool>,
    pub(crate) seen: Facts,
    pub(crate) layouts: Vec<(usize, LayoutOverride)>,
    pub(crate) pictures: crate::pictures::Pictures,
    pub(crate) fed: crate::fed::Fed,
    /// The sections a `checktextureoverride` runs in the draw.
    pub checks: crate::Checks,
}

/// An input-layout override a list makes: the element `semantic` `index` of vertex buffer `slot`, read at another
/// format or offset for the draws after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutOverride {
    pub slot: u32,
    /// Lowercase, as the loader matches it.
    pub semantic: String,
    /// `None` where the ini gives it as an expression.
    pub index: Option<u32>,
    pub change: LayoutChange,
    /// The line, as written.
    pub line: String,
}

/// What a [`LayoutOverride`] changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutChange {
    /// The `DXGI_FORMAT` the element is read at.
    Format(u32),
    /// The byte the element starts at in its record; `None` where it is not a whole number.
    Offset(Option<u32>),
}

/// Names to positions, shared with every run's answer.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Index {
    /// Resolved variable name to slot. A local is keyed by its section too.
    pub slots: FxMap<String, usize>,
    /// Every variable's name, by slot.
    pub names: Vec<String>,
    /// Every slot or resource a command list binds, lowercased, by binding position.
    pub bindings: Vec<String>,
    /// Lowercased host names, by atom slot.
    pub atoms: Vec<String>,
    /// By atom slot: whether it is a sighting, the format of a render target the game draws into, `oN->format`,
    /// which tells a form apart and no fact states yet.
    pub sighted: Vec<bool>,
    /// By atom slot: the binding a name read on its own is, where it is a resource a command list binds
    /// (`ResourceX === null`), and whether its section declares nothing, so it is null until a line fills it.
    pub resources: Vec<Option<(u32, bool)>>,
    /// Each binding that is a render target or the depth, `oN` and `od`, by its position among the bindings: what a
    /// custom shader puts back as it returns.
    pub targets: Vec<u32>,
    /// What a line binding `this` binds, the target of the check that runs it, by its position among the bindings.
    pub this: Option<u32>,
    /// Each section's position, by its lowercased name.
    pub sections: FxMap<String, usize>,
    /// Each section's name as the ini writes it, by its lowercased name, where the two differ.
    pub spelled: FxMap<String, String>,
    /// By section: its row in a run's record of what ran, for the sections a frame enters.
    pub entries: Vec<Option<usize>>,
    /// How many sections a frame enters.
    pub rows: usize,
    /// By file line: the statement read from it.
    pub lines: Vec<u32>,
    /// How many statements it holds.
    pub statements: usize,
    /// Each binding of a pool's slot a character's instance indexes, as written and lowercased, beside the pool it
    /// binds as.
    pub pooled: Vec<(String, String)>,
    pub(crate) instance_pools: Vec<String>,
    /// By statement: whether it draws or binds a texture, which is what somebody sees.
    pub(crate) shows: Vec<bool>,
    /// By statement: whether it draws, rather than matching the range the game draws.
    pub draws: Vec<bool>,
    /// By statement: the count and first index of a `drawindexed` that reads either from a variable.
    pub ranged: FxMap<u32, [Expr; 2]>,
    /// The same for every entry row, as bits laid out the way a run records what ran.
    pub mask: Vec<u64>,
    /// Each part's section beside an override of its mesh that draws in its draw after it, by section position.
    pub follows: Vec<(usize, usize)>,
    /// The custom shaders of the mod's own that draw into a texture a register is bound to, by shader: binds of it
    /// the program leaves out, as the host does not run them, so a register keeps what it held.
    pub rendered: Vec<crate::Rendered>,
    /// The custom shaders of the mod's own composing textures of its own, by shader.
    pub composed: Vec<crate::Composed>,
    /// Each draw of a count of vertices and no index, by statement: `draw` or `drawinstanced`.
    pub unbuffered: FxSet<u32>,
    /// Each custom shader of the mod's own that draws or dispatches, by section, as what it writes.
    pub passes: Vec<crate::Pass>,
    /// Each `run` of a section another ini holds, by statement, as what it hands that section to write.
    pub handed: Vec<crate::Handed>,
}

impl Index {
    /// What the custom shader `section`, lowercased, draws into, where it is a texture of the mod's own that a register
    /// is bound to, a bind the program leaves out.
    pub fn rendered(&self, section: &str) -> Option<&crate::Rendered> {
        self.rendered.binary_search_by(|had| had.shader.as_str().cmp(section)).ok().map(|at| &self.rendered[at])
    }

    /// What the custom shader `section`, lowercased, composes, where it does.
    pub fn composed(&self, section: &str) -> Option<&crate::Composed> {
        self.composed.binary_search_by(|had| had.shader.as_str().cmp(section)).ok().map(|at| &self.composed[at])
    }

    /// A section's name as the ini writes it, from its lowercased name.
    pub fn spelled<'a>(&'a self, section: &'a str) -> &'a str {
        self.spelled.get(section).map_or(section, String::as_str)
    }

    pub(crate) fn number(&mut self, shows: bool, draws: bool) -> usize {
        self.shows.push(shows);
        self.draws.push(draws);
        self.statements += 1;
        self.statements - 1
    }

    /// By atom, the slot an ini param line `x87 = …` writes where the atom reads `x87`: what the loader reads back.
    pub fn parameters(&self) -> Vec<Option<usize>> {
        self.atoms.iter().map(|atom| self.slots.get(&format!("{PARAMETER}{atom}")).copied()).collect()
    }
}

/// One section of the ini, lowered.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// Lowercased.
    pub name: String,
    /// What its name makes it, as the loader matches it.
    pub kind: SectionKind,
    /// Its statements, in order.
    pub body: Vec<Stmt>,
    /// Whether it draws or binds a texture, anywhere in it or what it runs.
    pub shows: bool,
    /// Whether it draws geometry, rather than binding a texture to somebody else's.
    pub geometry: bool,
    /// Whether it is matched by a shape, a component or an index range, rather than by a hash alone.
    pub shaped: bool,
    /// Whether it is a custom shader that dispatches: a compute pass.
    pub computes: bool,
    /// What a custom shader that draws sets for the draws it reaches, as its lines spell it: each setting's key,
    /// lowercased, and its value. Empty for any other section.
    pub shading: Vec<(String, String)>,
    /// The slots of its locals, which a call starts afresh.
    pub locals: Vec<usize>,
    /// The index range it matches, where it names one: what a register test it runs reads the draw of.
    pub(crate) range: Option<xxmi_facts::Range>,
    /// An override's match, its `hash` and `match_*` settings, or a `[ShaderRegex*]`'s model and pattern.
    pub matched: Option<String>,
    pub(crate) described: Vec<(u32, u32)>,
    pub(crate) cleared: Vec<crate::Cleared>,
}

impl Section {
    /// The index range it matches, where it names one.
    pub fn range(&self) -> Option<xxmi_facts::Range> {
        self.range
    }

    /// Whether it sets a variable, anywhere in it.
    pub fn sets(&self) -> bool {
        Stmt::any(&self.body, &|stmt| matches!(stmt, Stmt::Set { .. }))
    }

    /// Whether it does nothing but set variables, with no condition on any.
    pub fn raises(&self) -> bool {
        !self.body.is_empty() && self.body.iter().all(|stmt| matches!(stmt, Stmt::Set { .. }))
    }

    /// The hash an override matches, where it names one.
    pub fn hash(&self) -> Option<&str> {
        self.matched.as_deref()?.split(';').find_map(|key| key.strip_prefix("hash="))
    }

    /// Its `match_priority`, 0 where it states none: the loader runs the sections on one texture by it, then by name.
    pub fn priority(&self) -> i64 {
        self.matched.as_deref().and_then(|matched| matched.split(';').find_map(|key| key.strip_prefix("match_priority="))).and_then(|p| p.trim().parse().ok()).unwrap_or(0)
    }

    /// The override's match with a range of its mesh left out, so every part of one mesh matches alike.
    pub fn matched_whole(&self) -> Option<String> {
        let keys = self.matched.as_deref()?.split(';');
        Some(keys.filter(|key| !key.starts_with("match_first_index=") && !key.starts_with("match_index_count=")).collect::<Vec<_>>().join(";"))
    }
}

/// One statement of a section, as a run executes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// Every arm in order; `None` is the `else`.
    If(Vec<(Option<Expr>, Vec<Stmt>)>),
    Set {
        slot: usize,
        /// `None` where the right-hand side is not one this reads.
        value: Option<Expr>,
        post: bool,
        id: usize,
    },
    Run {
        /// The section it runs, where the ini holds one.
        to: Option<usize>,
        post: bool,
        /// A `run` of a `[CommandList*]` that names no phase: it runs the list's lines of each phase in the caller's
        /// phase of the same name, where `pre run` and `post run` run both at once (LOADER §5).
        split: bool,
        id: usize,
    },
    /// A draw, a texture, a `handling`, an `ib =`. Kept so a caller can ask whether it ran.
    Line { post: bool, id: usize, shows: bool, draws: bool, ranged: bool },
    /// A `dispatch` of the section's compute shader.
    Dispatch { post: bool, id: usize },
    /// `checktextureoverride = ps-t0`: the sections the game's texture there matches run in the draw, by the binding it names.
    Check { target: u32, post: bool, id: usize },
    /// `ib = ResourceX`, `vb0 = ref ResourceBypassVB0`, `ResourceY = copy ps-t0`: what a slot or a resource holds
    /// from here on.
    Bind {
        to: u32,
        from: Source,
        /// `unless_null`: a source holding nothing leaves the destination as it was.
        unless_null: bool,
        post: bool,
    },
    /// `ps-t[FilterFoo] = ref ResourceBar`: `from` bound at the slots whose picture is nearest the filter's, nothing
    /// where `= null`, the filter by the binding it stands for, as the line runs.
    Picture { filter: u32, from: Option<u32>, post: bool },
    /// `run = SnapshotInitialTextures`, or `RestoreInitialTextures` where `restore`.
    Snapshot { restore: bool, post: bool },
}

impl Stmt {
    /// Each statement of `body` in order, an `if` before the statements of its arms.
    pub fn each<'p>(body: &'p [Stmt], visit: &mut dyn FnMut(&'p Stmt)) {
        for stmt in body {
            visit(stmt);
            if let Stmt::If(arms) = stmt {
                arms.iter().for_each(|(_, body)| Self::each(body, visit));
            }
        }
    }

    /// Whether `pick` takes a statement of `body`, those of an `if`'s arms among them and the `if` itself not.
    pub fn any(body: &[Stmt], pick: &dyn Fn(&Stmt) -> bool) -> bool {
        body.iter().any(|stmt| match stmt {
            Stmt::If(arms) => arms.iter().any(|(_, inner)| Self::any(inner, pick)),
            other => pick(other),
        })
    }
}

/// What a binding takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `null`, which unbinds the slot.
    Null,
    /// Whatever that slot or resource holds when the line runs.
    Binding(u32),
    /// What the binding held before any line bound it: a filter `= null` stands for itself again.
    Own,
    /// What the compute pass run by statement `run` wrote into it at the unordered register `at`: what it held,
    /// marked as that run's.
    Written { run: u32, at: u32 },
    /// A pool's slot bound at a constant buffer (`vs-cb4 = ref PoolX[$i]`): a binding only where the framework's merger
    /// writes that pool, which `xxmi-eval` reads against its row; elsewhere the line binds nothing.
    Pool(u32),
}

impl Stmt {
    /// Whether it runs after the draw (`post`), where it is one that runs on one side of it.
    pub fn post(&self) -> Option<bool> {
        match self {
            Self::If(_) | Self::Run { split: true, .. } => None,
            Self::Set { post, .. } | Self::Run { post, .. } | Self::Line { post, .. } | Self::Dispatch { post, .. } | Self::Bind { post, .. } => Some(*post),
            Self::Picture { post, .. } | Self::Snapshot { post, .. } | Self::Check { post, .. } => Some(*post),
        }
    }

    /// For a `run` the caller reaches in its `post` phase or its pre phase, whether the called list's post half or
    /// its pre half runs there: `None` where both run at once.
    pub fn half(&self, post: bool) -> Option<bool> {
        matches!(self, Self::Run { split: true, .. }).then_some(post)
    }
}

const KINDS: [&str; 4] = ["swap", "toggle", "key", "cycle"];

/// Whether a name is a numbered slot rather than a word, as `key_8` and `swapvar_toggle_36` are: a key's kind or
/// nothing at all before its number, once its namespace and `swapvar_` are off.
pub fn numbered(name: &str) -> bool {
    let word = xxmi_syntax::namespace::word(name).trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches(['_', '-', ' ']);
    !word.chars().any(char::is_alphabetic) || KINDS.iter().any(|k| word.eq_ignore_ascii_case(k))
}

/// One `[Key*]` section: what a press does, read as the loader reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    /// Lowercased.
    pub section: String,
    /// As the ini spells it.
    pub name: String,
    /// Every `key =`, as written.
    pub keys: Vec<String>,
    pub back: Vec<String>,
    pub kind: ToggleKind,
    /// Whether a cycle goes from its last position to its first (`wrap`).
    pub wrap: bool,
    /// Whether a cycle finds its position from the values before it steps (`smart`).
    pub smart: bool,
    /// Each position's `condition`, where it states one.
    pub conditions: Vec<Option<Expr>>,
    /// Every variable it moves and the values it steps through; a non-cycle's one value. A value that is not a number
    /// leaves its list out.
    pub lists: Vec<(usize, Vec<f64>)>,
    /// Every variable a line moves by a value that is not a number.
    pub unread: Vec<usize>,
    /// Whether its values move over a `transition` time, through every value between them.
    pub glides: bool,
    /// Each position's `run`, where the ini holds the section it names.
    pub runs: Vec<Option<usize>>,
    /// Each position's `run` of a list another ini holds, as the target names it.
    pub away: Vec<Option<String>>,
    pub(super) targets: Vec<Option<String>>,
}

impl Key {
    /// The word the section goes by: its name with `KeyToggle`, `KeySwap` or `Key` off, else, for a section named for
    /// nothing but its kind (`[KeySwap]`, `[KeyCycle]`), the first variable it steps through more than one value, without
    /// its namespace.
    pub fn word(&self, program: &Program) -> String {
        let name = self.name.trim();
        let bare = ["KeyToggle", "KeySwap", "Key"].iter().find_map(|p| name.get(..p.len()).filter(|head| head.eq_ignore_ascii_case(p)).map(|_| &name[p.len()..])).unwrap_or(name).trim();
        let kind = KINDS.iter().any(|k| bare.eq_ignore_ascii_case(k));
        match bare.chars().any(char::is_alphabetic) && !kind {
            true => bare.to_string(),
            false => {
                let stepped = program.key_lists(self).into_iter().find(|(_, values)| values.len() > 1);
                stepped.map_or_else(|| name.to_string(), |(variable, _)| xxmi_syntax::namespace::bare(variable).to_string())
            }
        }
    }

    /// The section a position's `run` names, lowercased; `Index::spelled` gives it as the ini writes it.
    pub fn run(&self, at: usize) -> Option<&str> {
        self.targets.get(at)?.as_deref()
    }

    /// Whether a position of it runs a list its own ini holds, which may write anything from anything.
    pub fn runs_a_list(&self) -> bool {
        self.runs.iter().any(Option::is_some)
    }

    /// How many positions a press steps through: the longest of its lists, conditions and runs, and one for a key
    /// that is not a cycle.
    pub fn positions(&self) -> usize {
        let lists = self.lists.iter().map(|(_, values)| values.len());
        lists.chain([self.conditions.len(), self.runs.len(), 1]).max().unwrap_or(1)
    }

    /// How a cycle goes from one of its positions to the next.
    pub fn stepping(&self) -> Stepping {
        Stepping { positions: self.positions(), smart: self.smart, wrap: self.wrap }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToggleKind {
    /// Writes its values on a press: the loader's default.
    #[default]
    Activate,
    /// Advances one position a press.
    Cycle,
    /// Active only while the key is held.
    Hold,
    /// Writes its values on one press and puts back what they were on the next.
    Toggle,
}

impl ToggleKind {
    /// From a `[Key*]` section's `type =`; a word the loader does not know is its default.
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cycle" => Self::Cycle,
            "hold" => Self::Hold,
            "toggle" => Self::Toggle,
            _ => Self::Activate,
        }
    }
}

/// What `body`, `[Constants]` as it is lowered, leaves each variable at that a line of its own sets to a number: the last
/// such line's, a declaration standing before every other line.
pub(crate) fn started(body: &[Stmt], nodes: &[Node]) -> Vec<(usize, f64)> {
    let mut out: Vec<(usize, f64)> = Vec::new();
    let mut at: FxMap<usize, usize> = FxMap::default();
    for stmt in body {
        let Stmt::Set { slot, value: Some(value), .. } = stmt else { continue };
        let Some(number) = value.number(nodes) else { continue };
        match at.get(slot) {
            Some(&at) => out[at].1 = number,
            None => {
                at.insert(*slot, out.len());
                out.push((*slot, number));
            }
        }
    }
    out
}

/// The number of the first of `starts` called `name`, in any namespace.
pub fn declared_among<'a>(mut starts: impl Iterator<Item = (&'a str, f64)>, name: &str) -> Option<f64> {
    starts.find(|(declared, _)| *declared == name || xxmi_syntax::namespace::bare(declared) == name).map(|(_, number)| number)
}

impl Program {
    /// The position of the section `name`, lowercased, where the ini holds one.
    pub fn section(&self, name: &str) -> Option<usize> {
        self.index.sections.get(name).copied()
    }

    /// The number `[Constants]` starts a variable at, by its name in any namespace.
    pub fn declared(&self, name: &str) -> Option<f64> {
        declared_among(self.starts().into_iter().map(|(slot, number)| (self.index.names[slot].as_str(), number)), name)
    }

    /// Each variable `[Constants]` starts at a number, once, by slot, with the number, in file order.
    pub fn starts(&self) -> Vec<(usize, f64)> {
        started(self.section("constants").map_or(&[][..], |at| &self.sections[at].body[..]), &self.nodes)
    }

    /// Every variable `[Constants]` declares, by its name in the program, and whether it is `persist`.
    pub fn globals(&self) -> impl Iterator<Item = (&str, bool)> {
        self.index.names.iter().zip(&self.globals).zip(&self.persist).filter(|((_, declared), _)| **declared).map(|((name, _), persist)| (name.as_str(), *persist))
    }

    /// The sections that run when the game draws what they match, with their positions.
    pub fn overrides(&self) -> impl Iterator<Item = (usize, &Section)> {
        self.sections.iter().enumerate().filter(|(_, s)| s.kind.is_override())
    }

    /// The hash each override that sets a variable matches, lowercased, once: what a program can tell from which meshes
    /// are on screen.
    pub fn hashes(&self) -> std::collections::BTreeSet<String> {
        self.overrides().filter(|(_, s)| s.sets()).filter_map(|(_, s)| s.hash()).map(str::to_ascii_lowercase).collect()
    }

    /// The names of the overrides that match one of `hashes`: what a scene with those on screen draws.
    pub fn sections_of(&self, hashes: &std::collections::BTreeSet<String>) -> std::collections::BTreeSet<String> {
        self.overrides().filter(|(_, s)| s.hash().is_some_and(|h| hashes.contains(&h.to_ascii_lowercase()))).map(|(_, s)| s.name.clone()).collect()
    }

    /// Every `[Key*]` section, in file order.
    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    /// The namespace the file declares, keyed as the loader keys it ([`xxmi_syntax::namespace::key`]); none where it
    /// declares none.
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// The namespace the file declares, verbatim and empty included ([`xxmi_syntax::Document::declared_namespace`]);
    /// none where it declares none.
    pub fn declared_namespace(&self) -> Option<&str> {
        self.declared.as_deref()
    }

    /// Every variable and ini param `key` moves, by its name in the program, with the values it steps through.
    pub fn key_lists<'a>(&'a self, key: &'a Key) -> Vec<(&'a str, &'a [f64])> {
        key.lists.iter().map(|(slot, values)| (self.index.names[*slot].as_str(), values.as_slice())).collect()
    }

    /// This program with each variable `named` names called that instead: the class a mod reads it as.
    pub fn renamed(mut self, named: &dyn Fn(&str) -> Option<String>) -> Self {
        let index = Arc::make_mut(&mut self.index);
        let mut changed = false;
        for name in &mut index.names {
            if let Some(class) = named(name).filter(|class| class != name) {
                *name = class;
                changed = true;
            }
        }
        if changed {
            index.slots = index.names.iter().enumerate().map(|(slot, name)| (name.clone(), slot)).collect();
        }
        self
    }
}

/// What every reading ends with: `run`s pointed at their sections, the slots that start at zero, and
/// which statements show, through the sections they run.
pub(super) fn finish(mut program: Program, mut index: Index, namer: Namer, targets: &[Option<String>], persist: FxMap<usize, bool>, empty: &dyn Fn(&str) -> bool) -> Program {
    let Namer { slots, names, atom_names, nodes, namespace, mut binding_names, sighted, .. } = namer;
    add_role_slots(&mut binding_names);
    crate::pictures::add_snapshot(&mut binding_names);
    let targets: Vec<Option<String>> = targets.iter().map(|t| t.as_deref().map(|t| run_target(t, namespace.as_deref()))).collect();
    let targets = &targets[..];
    program.namespace = namespace;
    program.nodes = nodes;
    let (mut assigned, mut past) = (vec![false; names.len()], vec![false; names.len()]);
    for section in &mut program.sections {
        let into = if section.kind == SectionKind::Constants { &mut assigned } else { &mut past };
        resolve(&mut section.body, targets, &index.sections, into);
    }
    program.elsewhere = targets.iter().enumerate().filter_map(|(id, t)| t.as_ref().filter(|t| !index.sections.contains_key(*t)).map(|t| (id, t.clone()))).collect();
    for key in &mut program.keys {
        let targets = key.targets.iter().map(|t| t.as_deref().map(|t| run_target(t, program.namespace.as_deref())));
        (key.runs, key.away) = targets.map(|t| match t.as_ref().and_then(|t| index.sections.get(t)) {
            Some(&at) => (Some(at), None),
            None => (None, t),
        }).unzip();
    }
    program.zero = names.iter().enumerate().map(|(slot, name)| assigned[slot] || past[slot] || is_parameter(name)).collect();
    program.written_past_constants = past;
    program.persist = (0..names.len()).map(|slot| persist.get(&slot) == Some(&true)).collect();
    program.globals = (0..names.len()).map(|slot| persist.contains_key(&slot)).collect();
    let mut rows = 0;
    let entries = program
        .sections
        .iter()
        .map(|s| {
            let kind = s.kind;
            let enters = matches!(kind, SectionKind::Constants | SectionKind::Present) || kind.is_override();
            enters.then(|| {
                rows += 1;
                rows - 1
            })
        })
        .collect();
    index.entries = entries;
    index.rows = rows;
    index.follows = crate::follows::follows(&program);
    crate::spread::bounded(&program);
    through_runs(&mut program, &mut index);
    index.mask = vec![0; (index.rows * index.statements).div_ceil(64)];
    let showing: Vec<usize> = (0..index.statements).filter(|&id| index.shows[id]).collect();
    for row in 0..index.rows {
        for &id in &showing {
            let at = row * index.statements + id;
            index.mask[at / 64] |= 1 << (at % 64);
        }
    }
    index.slots = slots;
    index.names = names;
    index.targets = binding_names.iter().enumerate().filter(|(_, name)| matches!(xxmi_syntax::slot(name), Some((Register::Output | Register::Depth, Some(_))))).map(|(at, _)| at as u32).collect();
    index.resources = crate::same::alone(&atom_names, &binding_names, program.namespace.as_deref(), empty);
    index.bindings = binding_names;
    index.sighted = (0..atom_names.len()).map(|atom| sighted.contains(&atom)).collect();
    index.atoms = atom_names;
    program.index = Arc::new(index);
    program
}

fn add_role_slots(bindings: &mut Vec<String>) {
    for resource in 0..bindings.len() {
        let Some((namespace, spelled)) = crate::role::role_resource(&bindings[resource]) else { continue };
        let name = crate::role::set_into(namespace, spelled);
        if !bindings.contains(&name) {
            bindings.push(name);
        }
    }
}

/// One line of a `[Key*]` section, as its key and its value; `single`, a non-cycle's value as the loader reads it.
pub(super) fn key_line(key: &mut Key, left: &str, right: &str, single: Option<f64>, namer: &mut Namer) {
    let left = left.trim();
    let slot = match left.strip_prefix('$') {
        Some(name) => Some(namer.variable(name)),
        None => xxmi_syntax::ini_param(left.as_bytes()).then(|| namer.parameter(left)),
    };
    if let Some(slot) = slot {
        let values: Option<Vec<f64>> = match key.kind {
            ToggleKind::Cycle => xxmi_cycle::cycle(right).into_iter().collect(),
            _ => single.map(|v| vec![v]),
        };
        match values.filter(|v| !v.is_empty()) {
            Some(values) if !key.lists.iter().any(|(had, _)| *had == slot) => key.lists.push((slot, values)),
            Some(_) => {}
            None => key.unread.push(slot),
        }
        return;
    }
    let right = right.trim();
    if left.eq_ignore_ascii_case("key") && !right.is_empty() {
        key.keys.push(right.to_string());
    } else if left.eq_ignore_ascii_case("back") && !right.is_empty() {
        key.back.push(right.to_string());
    } else if xxmi_syntax::statement::key_runs(left) && key.targets.is_empty() {
        key.targets = match key.kind {
            ToggleKind::Cycle => xxmi_cycle::entries(right).into_iter().map(|t| Some(t.to_ascii_lowercase()).filter(|t| !t.is_empty())).collect(),
            _ => vec![Some(right.to_ascii_lowercase())],
        };
    }
}

pub(super) fn key_settings(key: &mut Key, entries: &[(&str, &str)]) {
    let first = |name: &str| entries.iter().find(|(left, _)| left.trim().eq_ignore_ascii_case(name)).map(|(_, right)| right.trim());
    key.kind = first("type").map_or(ToggleKind::Activate, ToggleKind::parse);
    key.wrap = first("wrap").and_then(boolean).unwrap_or(true);
    key.smart = first("smart").and_then(boolean).unwrap_or(true);
    key.glides = first("transition").is_some_and(|time| time.parse::<f64>() != Ok(0.0));
}

fn boolean(word: &str) -> Option<bool> {
    match word.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Point every `run` at its section, and note which slots a statement assigns.
fn resolve(body: &mut [Stmt], targets: &[Option<String>], sections: &FxMap<String, usize>, assigned: &mut [bool]) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter_mut().for_each(|(_, inner)| resolve(inner, targets, sections, assigned)),
            Stmt::Run { to, id, .. } => *to = targets[*id].as_ref().and_then(|t| sections.get(t)).copied(),
            Stmt::Set { slot, .. } => assigned[*slot] = true,
            Stmt::Line { .. } | Stmt::Dispatch { .. } | Stmt::Bind { .. } | Stmt::Picture { .. } | Stmt::Snapshot { .. } | Stmt::Check { .. } => {}
        }
    }
}

/// A `run` shows what the section it runs shows.
///
/// By what that section holds and not by its name: `CustomShader\WWMIv1\ShapeKeyLoader`
/// is WWMI's compute pass, in no mod's ini, and counting every `CustomShader` as
/// a draw called nine in ten runs of a real library a guess about a picture.
fn through_runs(program: &mut Program, index: &mut Index) {
    let calls: Vec<Vec<(usize, usize)>> = program
        .sections
        .iter()
        .map(|s| {
            let mut out = Vec::new();
            Stmt::each(&s.body, &mut |stmt| if let Stmt::Run { to: Some(to), id, .. } = stmt { out.push((*id, *to)) });
            out
        })
        .collect();
    if calls.iter().all(Vec::is_empty) {
        return;
    }
    loop {
        let mut changed = false;
        for (at, called) in calls.iter().enumerate() {
            for &(id, to) in called {
                let (shows, geometry) = (program.sections[to].shows, program.sections[to].geometry);
                if shows && !index.shows[id] {
                    index.shows[id] = true;
                    changed = true;
                }
                let section = &mut program.sections[at];
                if (shows && !section.shows) || (geometry && !section.geometry) {
                    section.shows |= shows;
                    section.geometry |= geometry;
                    changed = true;
                }
            }
        }
        if !changed {
            return;
        }
    }
}

// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `[Key*]` section: what presses it, and what each of its positions sets and runs.

use xxmi_cycle::Stepping;
use xxmi_logic::expr::{Expr, Names as _};
use xxmi_syntax::{Document, Kind, Names, Nodes, Span};

use crate::{names::Namer, Lowered};
pub use xxmi_answer::key::ToggleKind;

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
    /// Every variable a line moves by a value that is not a number, and how many it lists.
    pub unread: Vec<(usize, usize)>,
    /// Whether its values move over a `transition` time, through every value between them.
    pub glides: bool,
    /// Each position's `run`, where the ini holds the section it names.
    pub runs: Vec<Option<usize>>,
    /// Each position's `run` of a list another ini holds, as the target names it.
    pub away: Vec<Option<String>>,
    pub(super) targets: Vec<Option<String>>,
    pub(super) timed: usize,
}

impl Key {
    /// The word the section goes by: its name with `KeyToggle`, `KeySwap` or `Key` off, else, for a section named for
    /// nothing but its kind (`[KeySwap]`, `[KeyCycle]`), the first variable it steps through more than one value, without
    /// its namespace.
    pub fn word(&self, program: &Lowered) -> String {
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

    /// How many positions a press steps through: the longest of its lists, conditions, runs and transitions, and one for a key
    /// that is not a cycle.
    pub fn positions(&self) -> usize {
        let lists = self.lists.iter().map(|(_, values)| values.len());
        lists.chain(self.unread.iter().map(|(_, count)| *count)).chain([self.conditions.len(), self.runs.len(), self.timed, 1]).max().unwrap_or(1)
    }

    /// How a cycle goes from one of its positions to the next.
    pub fn stepping(&self) -> Stepping {
        Stepping { positions: self.positions(), smart: self.smart, wrap: self.wrap }
    }
}

pub(crate) fn read(document: &Document, at: u32, names: &dyn Names, (namer, scratch): (&mut Namer, &mut Nodes)) -> Key {
    let source = document.source();
    let text = |span: Span| std::str::from_utf8(&source[span.from as usize..span.to as usize]).unwrap_or_default();
    let name = text(document.sections()[at as usize].name).to_ascii_lowercase();
    namer.section.clone_from(&name);
    namer.range = None;
    namer.has_locals = false;
    let mut key = Key {
        name: text(document.sections()[at as usize].name).to_string(),
        section: name,
        keys: Vec::new(),
        back: Vec::new(),
        kind: ToggleKind::default(),
        wrap: true,
        smart: true,
        conditions: Vec::new(),
        lists: Vec::new(),
        unread: Vec::new(),
        glides: false,
        runs: Vec::new(),
        away: Vec::new(),
        targets: Vec::new(),
        timed: 0,
    };
    let entries: Vec<(Span, Span)> = document
        .body(at)
        .filter_map(|(_, line)| match line.kind {
            Kind::Entry { key: left, value } => Some((left, value)),
            _ => None,
        })
        .collect();
    let spelled: Vec<(&str, &str)> = entries.iter().map(|(left, value)| (text(*left), text(*value))).collect();
    settings(&mut key, &spelled);
    let mut stated = false;
    // The loader goes over the lines and looks each one's value up by its key, so of two lines spelled alike the first
    // gives the value, and of two spellings of one name the last.
    let valued = |left: Span| entries.iter().find(|(had, _)| text(*had).trim().eq_ignore_ascii_case(text(left).trim())).map(|&(_, value)| value);
    for &(left, value) in &entries {
        if glides(key.kind, text(left).trim()) && valued(left) == Some(value) {
            key.glides |= float_setting(document.source(), value, names, namer, scratch).is_some_and(|time| time.trunc() != 0.0);
        } else if !text(left).trim().eq_ignore_ascii_case("condition") {
            let written = text(left).trim().starts_with('$') || xxmi_syntax::ini_param(text(left).trim().as_bytes());
            let value = if written { valued(left).unwrap_or(value) } else { value };
            let single = (written && key.kind != ToggleKind::Cycle).then(|| float_setting(document.source(), value, names, namer, scratch)).flatten();
            line(&mut key, text(left), text(value), single, namer);
        } else if !stated {
            stated = true;
            let spans = match key.kind {
                ToggleKind::Cycle => xxmi_cycle::entries(text(value)).into_iter().map(|one| within(value, text(value), one)).collect(),
                _ => vec![Span { to: text(value).char_indices().nth(CONDITION).map_or(value.to, |(cut, _)| value.from + cut as u32), ..value }],
            };
            key.conditions = spans.into_iter().map(|span| (span.from < span.to).then(|| key_condition(document.source(), span, names, namer, scratch)).flatten()).collect();
        }
    }
    key
}

fn float_setting(source: &[u8], value: Span, names: &dyn Names, namer: &mut Namer, scratch: &mut Nodes) -> Option<f64> {
    let whole = std::str::from_utf8(&source[value.from as usize..value.to as usize]).ok()?.trim();
    if let Some(number) = whole.parse::<f64>().ok().filter(|n| n.is_finite()) {
        return Some(number);
    }
    let expr = key_condition(source, value, names, namer, scratch)?;
    let atoms = vec![xxmi_logic::expr::Value::Unknown; namer.atom_names.len()];
    match xxmi_logic::expr::eval(&namer.nodes, expr, &|_| xxmi_logic::expr::Value::Unknown, &atoms) {
        xxmi_logic::expr::Value::Num(n) if n.is_finite() => Some(n),
        _ => None,
    }
}

fn within(span: Span, whole: &str, part: &str) -> Span {
    let from = span.from + (part.as_ptr() as usize - whole.as_ptr() as usize) as u32;
    Span { from, to: from + part.len() as u32 }
}

// The loader reads a condition that is not a cycle's into a buffer of MAX_PATH.
const CONDITION: usize = 259;

fn key_condition(source: &[u8], value: Span, names: &dyn Names, namer: &mut Namer, scratch: &mut Nodes) -> Option<Expr> {
    let context = xxmi_syntax::Context { source, names, locals: None };
    let root = xxmi_syntax::expr::parse(&context, value, scratch).ok()?;
    Some(crate::tree::lower(scratch, root, source, namer, 0))
}

fn line(key: &mut Key, left: &str, right: &str, single: Option<f64>, namer: &mut Namer) {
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
        let place = key.lists.iter().position(|(had, _)| *had == slot);
        key.unread.retain(|(had, _)| *had != slot);
        match (values.filter(|v| !v.is_empty()), place) {
            (Some(values), Some(place)) => key.lists[place].1 = values,
            (Some(values), None) => key.lists.push((slot, values)),
            (None, place) => {
                place.map(|place| key.lists.remove(place));
                key.unread.push((slot, if key.kind == ToggleKind::Cycle { xxmi_cycle::entries(right).len() } else { 1 }));
            }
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

fn settings(key: &mut Key, entries: &[(&str, &str)]) {
    let first = |name: &str| entries.iter().find(|(left, _)| left.trim().eq_ignore_ascii_case(name)).map(|(_, right)| right.trim());
    key.kind = first("type").map_or(ToggleKind::Activate, kind_of);
    key.wrap = first("wrap").and_then(boolean).unwrap_or(true);
    key.smart = first("smart").and_then(boolean).unwrap_or(true);
    if key.kind == ToggleKind::Cycle {
        let timed = ["transition", "release_transition", "transition_type", "release_transition_type"];
        key.timed = timed.into_iter().filter_map(first).map(|times| xxmi_cycle::entries(times).len()).max().unwrap_or(0);
        key.glides = first("transition").is_some_and(|times| xxmi_cycle::entries(times).into_iter().any(takes_time));
    }
}

// Read as `%i`.
fn takes_time(entry: &str) -> bool {
    let digits = entry.trim_start_matches(['+', '-']);
    let (digits, base) = match digits.as_bytes() {
        [b'0', b'x' | b'X', ..] => (&digits[2..], 16),
        [b'0', ..] => (digits, 8),
        _ => (digits, 10),
    };
    digits.chars().map_while(|c| c.to_digit(base)).any(|digit| digit != 0)
}

// The loader gives back what a key held only where it lets go of one.
fn glides(kind: ToggleKind, setting: &str) -> bool {
    match kind {
        ToggleKind::Cycle => false,
        ToggleKind::Activate => setting.eq_ignore_ascii_case("transition"),
        ToggleKind::Hold | ToggleKind::Toggle => ["transition", "release_transition"].into_iter().any(|one| setting.eq_ignore_ascii_case(one)),
    }
}

fn boolean(word: &str) -> Option<bool> {
    match word.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn kind_of(raw: &str) -> ToggleKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "cycle" => ToggleKind::Cycle,
        "hold" => ToggleKind::Hold,
        "toggle" => ToggleKind::Toggle,
        _ => ToggleKind::Activate,
    }
}

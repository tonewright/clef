// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which of the shaders a part was tried under it is drawn by.

use std::collections::BTreeSet;

use xxmi_host::filters::Pinned;
use xxmi_logic::expr::Value;
use xxmi_logic::symbolic::{Leaf, Sym};

use crate::{Key, Part, Shot, When};

type Sheet<'a> = (Key, At, Option<&'a str>);
type Worn<'a> = ((usize, usize, usize), Vec<Sheet<'a>>);

/// Where a slot puts a sheet: at one of the game's registers, or in a role.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum At {
    /// The register.
    Register(u32),
    /// The slot that is the role.
    Role(usize),
}

/// How what a draw's slots hold is read.
pub struct Read<'r> {
    /// By slot, where it puts a sheet; none for a slot that puts one nowhere.
    pub places: &'r [Option<At>],
    /// The sheet a value is, by name, or none by any name; `None` for what is no sheet.
    pub sheet: &'r dyn Fn(&Sym) -> Option<Option<&'r str>>,
    /// Whether a value is one sheet whatever texture the game binds.
    pub plain: &'r dyn Fn(&Sym) -> bool,
    /// Whether the game binds a texture at a register in the part.
    pub binds: &'r dyn Fn(u32) -> bool,
}

/// What the part whose `trials` these are, by what each of them was `given`, is drawn under: the way that wears most of
/// its sheets, the `base` shader's of those as good, and unknown where they differ in what they do.
pub fn chosen(read: &Read, (made, of): (&[Part], &[usize]), given: &[&Pinned], base: &[f64]) -> Pinned {
    let (places, binds) = (read.places, read.binds);
    let common = |key: &Key| made.iter().all(|of| of.shots.contains_key(key));
    let worn: Vec<Worn> = made
        .iter()
        .map(|of| {
            let (mut out, mut score) = (Vec::new(), (0, 0, 0));
            for (key, ways) in of.shots.iter().filter(|(key, _)| common(key)) {
                for (_, bound) in ways.iter() {
                    let at = |slot: u32| places.get(slot as usize).copied().flatten();
                    let set_at = |value: &Sym| bound.iter().any(|(slot, held)| held == value && matches!(at(*slot), Some(At::Register(_))));
                    let placed = |slot: u32, value: &Sym| at(slot).filter(|at| matches!(at, At::Register(_)) || !set_at(value));
                    let way: Vec<(At, Option<&str>, bool)> = bound.iter().filter_map(|(slot, value)| Some((placed(*slot, value)?, (read.sheet)(value)?, (read.plain)(value)))).collect();
                    // An outline's `ps-t0 = ref ps-t3` must not tie with the pass it copies, nor a mask bound at the
                    // register of each build lose to a pass binding it once.
                    let again = |at: usize, (_, sheet, plain): &(At, Option<&str>, bool)| *plain && sheet.is_some() && way[..at].iter().any(|(_, other, also)| *also && other == sheet);
                    score.0 += way.iter().enumerate().filter(|(at, one)| !again(*at, one)).count();
                    score.1 += way.len();
                    score.2 += way.iter().filter(|(at, _, _)| matches!(at, At::Register(_))).count();
                    out.extend(way.iter().map(|&(at, sheet, _)| (*key, at, sheet)));
                }
            }
            out.sort_unstable();
            out.dedup();
            (score, out)
        })
        .collect();
    let best = worn.iter().map(|(score, _)| *score).max().unwrap_or_default();
    let worn = |t: usize| &worn[of[t]];
    let parts = |t: usize| &made[of[t]];
    let tied: Vec<usize> = (0..of.len()).filter(|&t| worn(t).0 == best).collect();
    let shader = |name: &str| name == "ps" || name == "vs";
    let in_base = |t: usize| given[t].iter().filter(|(name, _)| shader(name)).all(|(_, value)| matches!(value, Value::Num(n) if base.contains(n)));
    let based: Vec<usize> = tied.iter().copied().filter(|&t| in_base(t)).collect();
    let named = |t: usize| worn(t).1.iter().all(|(_, _, resource)| resource.is_some());
    let same = |a: usize, b: usize| named(a) && named(b) && same(&worn(a).1, &worn(b).1);
    let alike = best.1 > 0 && tied.iter().all(|&a| tied.iter().all(|&b| same(a, b)));
    let rest = |t: usize| given[t].iter().filter(|(name, _)| !shader(name));
    let varied = || -> Vec<usize> { (0..of.len()).filter(|&b| in_base(b) && tied.iter().all(|&t| rest(b).eq(rest(t)) && variant(&worn(b).1, &worn(t).1, binds))).collect() };
    let set = || -> Vec<usize> { (0..of.len()).filter(|&b| in_base(b) && worn(b).0.0 == best.0 && tied.iter().all(|&t| rest(b).eq(rest(t)) && same(b, t))).collect() };
    // A filter that only adds sheets to the base's is the base's pass with a texture more, and the part draws by both:
    // a mod may run its skin layers in one and wear its visibility mask in the other. Left open, every
    // filter's branch runs, so none may do what neither of the two does.
    let widened = || -> Vec<usize> {
        let both = |b: usize, t: usize| rest(b).eq(rest(t)) && adds(places, parts(t), parts(b)) && (0..of.len()).all(|k| !rest(k).eq(rest(t)) || does_no_more(places, parts(k), [parts(b), parts(t)]));
        (0..of.len()).filter(|&b| in_base(b) && !worn(b).1.is_empty() && tied.iter().all(|&t| both(b, t))).collect()
    };
    let winners = match (alike, based.is_empty()) {
        (true, false) => based,
        (_, true) => [set(), varied(), [tied.clone(), widened()].concat()].into_iter().find(|of| !of.is_empty()).unwrap_or_default(),
        _ => tied,
    };
    let first = winners.first().copied().unwrap_or(0);
    if winners.iter().all(|&t| parts(t) == parts(first)) {
        return given[first].clone();
    }
    let agreed = |(name, value): &(String, Value)| winners.iter().all(|&t| given[t].iter().any(|(n, v)| n == name && v == value));
    given[first].iter().map(|pin| (pin.0.clone(), if agreed(pin) { pin.1 } else { Value::Unknown })).collect()
}

fn holds(places: &[Option<At>], outer: &[&Shot], inner: &[&Shot]) -> bool {
    let kept = |all: &[(u32, Sym)], (slot, value): &(u32, Sym)| match all.iter().find(|(at, _)| at == slot) {
        Some((_, held)) => held == value || (untouched(*slot, value) && sheeted(held)),
        None => untouched(*slot, value) || places.get(*slot as usize).copied().flatten().is_none(),
    };
    outer.len() == inner.len() && outer.iter().zip(inner).all(|((when, all), (also, some))| when == also && some.iter().all(|one| kept(all, one)))
}

fn untouched(slot: u32, value: &Sym) -> bool {
    matches!(value.constant(), Some(&Leaf::Num(n)) if xxmi_bound::game_slot(n) == Some(slot as usize))
}

fn sheeted(value: &Sym) -> bool {
    value.constant().is_none_or(|leaf| !matches!(leaf, Leaf::Num(n) if xxmi_bound::standing(*n).is_none()))
}

fn adds(places: &[Option<At>], to: &Part, base: &Part) -> bool {
    base.shots.iter().all(|(key, ways)| to.shots.get(key).is_none_or(|more| holds(places, more, ways)))
}

fn does_no_more(places: &[Option<At>], of: &Part, than: [&Part; 2]) -> bool {
    let ran = |part: &Part, at: &usize, when: &When| part.ran.get(at) == Some(when);
    of.shots.iter().all(|(key, ways)| than.iter().any(|part| part.shots.get(key).is_some_and(|more| holds(places, more, ways)))) && of.ran.iter().all(|(at, when)| than.iter().any(|part| ran(part, at, when)))
}

// The facts read a part's pass without a variant's input more (FACTS §2), so a register only the variant binds names
// another texture there: a glow mask was once worn as a ramp for it. A register the game binds nothing at is the
// mod's own, as a cutout mask at t117 is.
fn variant(base: &[Sheet], filtered: &[Sheet], binds: &dyn Fn(u32) -> bool) -> bool {
    let register = |(_, at, _): &Sheet| if let At::Register(register) = at { Some(*register) } else { None };
    let Some(last) = base.iter().filter_map(register).max() else { return false };
    let more: Vec<_> = filtered.iter().filter(|one| !base.contains(one)).collect();
    !more.is_empty() && base.iter().all(|one| filtered.contains(one)) && more.iter().all(|one| register(one).is_some_and(|register| register > last && binds(register)))
}

fn same<'a>(a: &[Sheet<'a>], b: &[Sheet<'a>]) -> bool {
    let sheets = |worn: &[Sheet<'a>]| -> BTreeSet<(Key, Option<&'a str>)> { worn.iter().map(|&(key, _, sheet)| (key, sheet)).collect() };
    let only = |worn: &[Sheet<'a>], other: &[Sheet<'a>], by_register: bool| worn.iter().filter(|one| !other.contains(one)).all(|(_, at, _)| matches!(at, At::Register(_)) == by_register);
    a == b || (sheets(a) == sheets(b) && (only(a, b, true) && only(b, a, false) || only(a, b, false) && only(b, a, true)))
}

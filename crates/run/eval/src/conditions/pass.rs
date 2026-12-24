// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::super::expr::Value;
use super::super::filters::Pins;
use crate::Filters;
use crate::Reach;
use crate::{Program, Stmt};
use fx_hash::FxSet;
use super::super::symbolic::{Joins, Leaf, Sym};
use super::super::Host;
use super::machine::{self, away, Beside, Under};
use super::{Binding, Conditions, Given, Inputs, Shot, When, HOME};

type Key = (usize, u32, u32);
type Sheet<'a> = (&'a Key, At, Option<&'a str>);
type Worn<'a> = ((usize, usize, usize), Vec<Sheet<'a>>);
type Places = Vec<Option<At>>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum At {
    Register(u32),
    Role(usize),
}

#[derive(PartialEq)]
struct Part<'a> {
    shots: Vec<(&'a Key, &'a Vec<Shot>)>,
    ran: Vec<(&'a usize, &'a When)>,
}

type Pinned = Vec<(String, Value)>;

pub(super) fn run(programs: &[&Program], hosts: &[&dyn Host], reach: &[Reach], at: usize, (inputs, given): (&Inputs, &Given), joins: Option<&Joins>) -> Conditions {
    let mut found = settled(programs, hosts, reach, at, (inputs, given), joins);
    found.passes.slots = super::computes::Slots::of(programs, reach, at, &found.away);
    found
}

fn settled(programs: &[&Program], hosts: &[&dyn Host], reach: &[Reach], at: usize, (inputs, given): (&Inputs, &Given), joins: Option<&Joins>) -> Conditions {
    let once = |pins: Option<&Pins>, joins: Option<&Joins>| machine::run(programs[at], hosts[at], inputs, given, Beside::of(programs, hosts, reach, at, pins), Under { pins, joins });
    let under = super::super::filters::of(hosts[at]);
    let choices = choices(programs, under, reach, at);
    let runs = choices.iter().map(Vec::len).max().unwrap_or(1);
    if runs < 2 {
        return once(None, joins);
    }
    let own = Joins::default();
    let joins = joins.or(Some(&own));
    let pins = |k: usize| -> Vec<Pinned> { choices.iter().map(|of| of[k % of.len()].clone()).collect() };
    let mut tried: Vec<Conditions> = side_by_side::side_by_side(&(0..runs).collect::<Vec<_>>(), |&k| once(Some(&pins(k)), joins));
    let parts = choices.len();
    let unread = unread_sets(programs[at], inputs);
    let parted: Vec<Vec<Part>> = tried.iter().map(|found| by_part(found, programs[at], &unread, parts)).collect();
    let ranges = programs[at].ranges();
    let asked = RefCell::new(Vec::new());
    let placed: Vec<Places> = tried.iter().map(places).collect();
    let picked: Vec<Pinned> = (0..parts)
        .map(|part| {
            let of: Vec<&Pinned> = (0..runs).map(|k| &choices[part][k % choices[part].len()]).collect();
            let range = part.checked_sub(1).and_then(|k| ranges.get(k).copied()).unwrap_or((None, None));
            let binds = |register: u32| {
                let binds = programs[at].game_binds(range, register);
                asked.borrow_mut().push((range, register, binds));
                binds
            };
            chosen((&tried, &placed), &parted.iter().map(|found| &found[part]).collect::<Vec<_>>(), &of, under.shader_base(), &binds)
        })
        .collect();
    let met_written = tried.iter().any(|found| found.met_written);
    let mut found = match (0..runs).find(|&k| pins(k) == picked) {
        Some(k) => tried.swap_remove(k),
        None => once(Some(&picked), joins),
    };
    found.met_written |= met_written;
    found.binds = asked.into_inner();
    found
}

fn choices(programs: &[&Program], under: &Filters, reach: &[Reach], at: usize) -> Vec<Vec<Pinned>> {
    let (shader, vertex) = candidates(programs, under, reach, at);
    let home = programs[at];
    std::iter::once(None)
        .chain(home.ranges().into_iter().map(Some))
        .map(|entry| {
            let mut open: Vec<(String, Vec<f64>)> = vec![(String::from("ps"), shader.clone())];
            if vertex.len() > under.shader_base().len() {
                open.push((String::from("vs"), vertex.clone()));
            }
            open.extend(entry.map(|range| home.open_atoms(under, range)).unwrap_or_default());
            open.iter().fold(vec![Vec::new()], |sets: Vec<Pinned>, (name, values)| {
                sets.iter().flat_map(|set| values.iter().map(move |&value| [set.clone(), vec![(name.clone(), Value::Num(value))]].concat())).collect()
            })
        })
        .collect()
}

fn candidates(programs: &[&Program], under: &Filters, reach: &[Reach], at: usize) -> (Vec<f64>, Vec<f64>) {
    let away = if reach[at].is_empty() { vec![false; programs.len()] } else { away(reach, at) };
    let (mut pixel, mut vertex) = (under.shader_base().to_vec(), under.shader_base().to_vec());
    for program in programs.iter().enumerate().filter(|(q, _)| *q == at || away[*q]).map(|(_, program)| program) {
        for (found, values) in [(&mut pixel, program.shader_filters().to_vec()), (&mut vertex, program.vertex_filters())] {
            for value in values {
                if !found.contains(&value) {
                    found.push(value);
                }
            }
        }
    }
    (pixel, vertex)
}

fn chosen((tried, placed): (&[Conditions], &[Places]), parts: &[&Part], given: &[&Pinned], base: &[f64], binds: &dyn Fn(u32) -> bool) -> Pinned {
    let common = |key: &Key| parts.iter().all(|of| of.shots.iter().any(|(k, _)| *k == key));
    let worn: Vec<Worn> = tried
        .iter()
        .zip(placed)
        .zip(parts)
        .map(|((found, places), of)| {
            let (mut out, mut score) = (Vec::new(), (0, 0, 0));
            for (key, ways) in of.shots.iter().filter(|(key, _)| common(key)) {
                for (_, bound) in ways.iter() {
                    let at = |slot: u32| places.get(slot as usize).copied().flatten();
                    let set_at = |value: &Sym| bound.iter().any(|(slot, held)| held == value && matches!(at(*slot), Some(At::Register(_))));
                    let placed = |slot: u32, value: &Sym| at(slot).filter(|at| matches!(at, At::Register(_)) || !set_at(value));
                    let way: Vec<(At, Option<&str>, bool)> = bound.iter().filter_map(|(slot, value)| Some((placed(*slot, value)?, sheet(found, value)?, plain(found, value)))).collect();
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
    let tied: Vec<usize> = (0..tried.len()).filter(|&t| worn[t].0 == best).collect();
    let shader = |name: &str| name == "ps" || name == "vs";
    let in_base = |t: usize| given[t].iter().filter(|(name, _)| shader(name)).all(|(_, value)| matches!(value, Value::Num(n) if base.contains(n)));
    let based: Vec<usize> = tied.iter().copied().filter(|&t| in_base(t)).collect();
    let named = |t: usize| worn[t].1.iter().all(|(_, _, resource)| resource.is_some());
    let same = |a: usize, b: usize| named(a) && named(b) && same(&worn[a].1, &worn[b].1);
    let alike = best.1 > 0 && tied.iter().all(|&a| tied.iter().all(|&b| same(a, b)));
    let rest = |t: usize| given[t].iter().filter(|(name, _)| !shader(name));
    let varied = || -> Vec<usize> { (0..tried.len()).filter(|&b| in_base(b) && tied.iter().all(|&t| rest(b).eq(rest(t)) && variant(&worn[b].1, &worn[t].1, binds))).collect() };
    let set = || -> Vec<usize> { (0..tried.len()).filter(|&b| in_base(b) && worn[b].0.0 == best.0 && tied.iter().all(|&t| rest(b).eq(rest(t)) && same(b, t))).collect() };
    // A filter that only adds sheets to the base's is the base's pass with a texture more, and the part draws by both:
    // a Hsin mod runs its skin layers in one and wears its visibility mask in the other. Left open, every
    // filter's branch runs, so none may do what neither of the two does.
    let widened = || -> Vec<usize> {
        let both = |b: usize, t: usize| rest(b).eq(rest(t)) && adds(&placed[0], parts[t], parts[b]) && (0..tried.len()).all(|k| !rest(k).eq(rest(t)) || does_no_more(&placed[0], parts[k], [parts[b], parts[t]]));
        (0..tried.len()).filter(|&b| in_base(b) && !worn[b].1.is_empty() && tied.iter().all(|&t| both(b, t))).collect()
    };
    let winners = match (alike, based.is_empty()) {
        (true, false) => based,
        (_, true) => [set(), varied(), [tied.clone(), widened()].concat()].into_iter().find(|of| !of.is_empty()).unwrap_or_default(),
        _ => tied,
    };
    let first = winners.first().copied().unwrap_or(0);
    if winners.iter().all(|&t| parts[t] == parts[first]) {
        return given[first].clone();
    }
    let agreed = |(name, value): &(String, Value)| winners.iter().all(|&t| given[t].iter().any(|(n, v)| n == name && v == value));
    given[first].iter().map(|pin| (pin.0.clone(), if agreed(pin) { pin.1 } else { Value::Unknown })).collect()
}

fn by_part<'a>(found: &'a Conditions, home: &Program, unread: &FxSet<usize>, parts: usize) -> Vec<Part<'a>> {
    let mut of_row = vec![0; home.index.rows];
    for (at, row) in home.index.entries.iter().enumerate() {
        if let Some(row) = row {
            of_row[*row] = crate::set_of(home, at, parts);
        }
    }
    let statements = found.index.statements.max(1);
    let mut out: Vec<Part<'a>> = (0..parts).map(|_| Part { shots: Vec::new(), ran: Vec::new() }).collect();
    for (key, shots) in found.shots.iter().filter(|(key, _)| key.1 != HOME || key.2 == HOME) {
        if let Some(&part) = of_row.get(key.0 / statements) {
            out[part].shots.push((key, shots));
        }
    }
    for (at, when) in found.ran.iter().filter(|(at, _)| !unread.contains(&(*at % statements))) {
        if let Some(&part) = of_row.get(at / statements) {
            out[part].ran.push((at, when));
        }
    }
    for part in &mut out {
        part.shots.sort_by_key(|(key, _)| **key);
        part.ran.sort_by_key(|(at, _)| **at);
    }
    out
}

fn unread_sets(home: &Program, inputs: &Inputs) -> FxSet<usize> {
    let mut out = FxSet::default();
    for section in &home.sections {
        Stmt::each(&section.body, &mut |stmt| match stmt {
            Stmt::Set { slot, id, .. } if inputs.unread.contains(&home.index.names[*slot]) => drop(out.insert(*id)),
            _ => {}
        });
    }
    out
}

fn drawn<'a>(of: &Part<'a>, key: &Key) -> Option<&'a Vec<Shot>> {
    of.shots.binary_search_by_key(key, |(key, _)| **key).ok().map(|at| of.shots[at].1)
}

fn holds(places: &[Option<At>], outer: &[Shot], inner: &[Shot]) -> bool {
    let kept = |all: &[(u32, Sym)], (slot, value): &(u32, Sym)| match all.iter().find(|(at, _)| at == slot) {
        Some((_, held)) => held == value || (untouched(*slot, value) && sheeted(held)),
        None => untouched(*slot, value) || places.get(*slot as usize).copied().flatten().is_none(),
    };
    outer.len() == inner.len() && outer.iter().zip(inner).all(|((when, all), (also, some))| when == also && some.iter().all(|one| kept(all, one)))
}

fn untouched(slot: u32, value: &Sym) -> bool {
    matches!(value.constant(), Some(&Leaf::Num(n)) if super::game_slot(n) == Some(slot as usize))
}

fn sheeted(value: &Sym) -> bool {
    value.constant().is_none_or(|leaf| !matches!(leaf, Leaf::Num(n) if *n < 2.0))
}

fn adds(places: &[Option<At>], to: &Part, base: &Part) -> bool {
    base.shots.iter().all(|(key, ways)| drawn(to, key).is_none_or(|more| holds(places, more, ways)))
}

fn does_no_more(places: &[Option<At>], of: &Part, than: [&Part; 2]) -> bool {
    let ran = |part: &Part, at: &usize, when: &When| part.ran.binary_search_by_key(&at, |(at, _)| *at).is_ok_and(|found| part.ran[found].1 == when);
    of.shots.iter().all(|(key, ways)| than.iter().any(|part| drawn(part, key).is_some_and(|more| holds(places, more, ways)))) && of.ran.iter().all(|(at, when)| than.iter().any(|part| ran(part, at, when)))
}

// The facts read a part's pass without a variant's input more (FACTS §2), so a register only the variant binds names
// another texture there: Suoming - Bunny Girl's glow mask was worn as her ramp. A register the game binds
// nothing at is the mod's own, as Hiyuki - Nocturne Veil's cutout mask at t117 is.
fn variant(base: &[Sheet], filtered: &[Sheet], binds: &dyn Fn(u32) -> bool) -> bool {
    let register = |(_, at, _): &Sheet| if let At::Register(register) = at { Some(*register) } else { None };
    let Some(last) = base.iter().filter_map(register).max() else { return false };
    let more: Vec<_> = filtered.iter().filter(|one| !base.contains(one)).collect();
    !more.is_empty() && base.iter().all(|one| filtered.contains(one)) && more.iter().all(|one| register(one).is_some_and(|register| register > last && binds(register)))
}

fn same<'a>(a: &[Sheet<'a>], b: &[Sheet<'a>]) -> bool {
    let sheets = |worn: &[Sheet<'a>]| -> BTreeSet<(&'a Key, Option<&'a str>)> { worn.iter().map(|&(key, _, sheet)| (key, sheet)).collect() };
    let only = |worn: &[Sheet<'a>], other: &[Sheet<'a>], by_register: bool| worn.iter().filter(|one| !other.contains(one)).all(|(_, at, _)| matches!(at, At::Register(_)) == by_register);
    a == b || (sheets(a) == sheets(b) && (only(a, b, true) && only(b, a, false) || only(a, b, false) && only(b, a, true)))
}

fn places(found: &Conditions) -> Places {
    let both = found.sheet_registers().into_iter().zip(found.sheet_roles());
    both.enumerate().map(|(slot, (register, role))| register.map(At::Register).or_else(|| role.map(|_| At::Role(slot)))).collect()
}

fn plain(found: &Conditions, value: &Sym) -> bool {
    value.constant().is_some_and(|&leaf| found.swaps.table(leaf).is_none())
}

fn sheet<'a>(found: &'a Conditions, value: &Sym) -> Option<Option<&'a str>> {
    let Some(&leaf) = value.constant() else { return Some(None) };
    let named = |binding: Binding<'a>| match binding {
        Binding::Resource(name) => Some(name),
        _ => None,
    };
    if let Some(table) = found.swaps.table(leaf) {
        let (at, row) = &found.swaps.tables[table as usize];
        return row[1..].iter().chain(&row[..1]).find_map(|&leaf| named(found.held_at(*at, leaf))).map(Some);
    }
    match leaf {
        Leaf::Num(n) if n >= 2.0 => Some(named(found.binding(leaf))),
        _ => None,
    }
}

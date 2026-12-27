// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use xxmi_framework_table::fixture::LOADER;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};
use xxmi_program::Program;
use xxmi_settle::agreement::random::{text, wrong, Section};
use xxmi_settle::agreement::states;
use xxmi_settle::{settle_drawn, Bound};

const REGISTERS: u32 = 3;

type Sheets = BTreeSet<Option<String>>;

// A slot either side cannot tell is left out: `None` is the game's own there, and `null` a slot emptied.
fn against(source: &str) -> Vec<String> {
    let program = Program::read(source);
    let found = inputs(&kinds(&LOADER, &[&program]), &Scene::at_rest(&LOADER));
    let (host, read) = (Scene::drawing(&LOADER, &program), xxmi_ini::draws(&LOADER, source));
    if !found.resting.is_empty() || !read.given_up.is_empty() {
        return Vec::new();
    }
    let draws: Vec<(usize, &str)> = source.lines().enumerate().filter(|(_, line)| line.contains("drawindexed")).collect();
    let mut out = Vec::new();
    for state in states(&program, &found, &host, 24) {
        let settled = settle_drawn(&program, &host, &state);
        if !settled.steady || settled.guessed || settled.order_dependent {
            continue;
        }
        let at: BTreeMap<String, i32> = state.iter().map(|(name, value)| (name.clone(), *value as i32)).collect();
        for (entry, part) in &read.parts {
            for &(line, written) in &draws {
                let first: u32 = written.split(',').nth(1).and_then(|n| n.trim().parse().ok()).expect("a first index");
                let ways = settled.drawn(entry, line);
                let calls: Vec<_> = read.calls.iter().chain(&read.layers).filter(|call| (call.component, call.first_index) == (*part, first) && call.condition.holds(&at)).collect();
                if ways.is_empty() != calls.is_empty() {
                    out.push(format!("{entry}: {written}: drawn {} times, read as {} at {at:?}", ways.len(), calls.len()));
                }
                // What a line run twice in one frame wears is one call's, under both its ways.
                if ways.len() != 1 || calls.is_empty() {
                    continue;
                }
                let own = calls.iter().any(|call| call.shaded.is_some());
                for register in 0..REGISTERS {
                    let slot = format!("ps-t{register}");
                    let ran: Sheets = ways.iter().map(|way| way.iter().find(|(name, _)| *name == slot).and_then(|(_, held)| match held {
                        Bound::Resource(at) => Some(program.index.bindings[*at as usize].clone()),
                        // A draw under a shader of the mod's own tells a slot emptied among that shader's inputs.
                        Bound::Null => (!own).then(|| String::from("null")),
                        Bound::Unknown => Some(String::from("?")),
                        Bound::Game => None,
                    })).collect();
                    let bound = calls.iter().flat_map(|call| call.bound.iter().flatten()).filter(|way| way.condition.holds(&at));
                    let mut said: Sheets = bound.map(|way| way.registers.iter().find(|(at, _)| *at == register).map(|(_, held)| held.clone().unwrap_or(String::from("?")))).collect();
                    if own && said.remove(&Some(String::from("null"))) {
                        said.insert(None);
                    }
                    said.extend(calls.iter().filter(|call| call.bound.as_ref().is_some_and(Vec::is_empty)).map(|_| None));
                    let untold = |sheets: &Sheets| sheets.contains(&Some(String::from("?")));
                    if ran != said && !untold(&ran) && !untold(&said) {
                        out.push(format!("{entry}: {written}: {slot} held {ran:?}, read as {said:?} at {at:?}"));
                    }
                }
            }
        }
    }
    out
}

// A draw into a target of the mod's own, or on the game's index buffer beside one of the mod's, is told apart from a part's draws.
fn drawn(sections: &[Section]) -> String {
    text(sections).lines().filter(|line| !["o0 = ", "ib = "].iter().any(|bind| line.contains(bind))).map(|line| format!("{line}\n")).collect()
}

fn shaded(sections: &[Section]) -> String {
    drawn(sections).replace("CommandListL1", "CustomShaderL1").replace("[CustomShaderL1]", "[CustomShaderL1]\nps = a.hlsl\ncull = none")
}

fn unspaced(sections: &[Section]) -> String {
    drawn(sections).replace("drawindexed = ", "drawindexed=")
}

// An even seed's ini tests what only the game tells, which a reading leaves open and a run does not.
fn found(count: u64) -> Vec<String> {
    [&shaded as &dyn Fn(&[Section]) -> String, &unspaced].into_iter().flat_map(|spelled| wrong((0..count).map(|n| n * 2 + 1), &|sections| against(&spelled(sections)), spelled)).collect()
}

#[test]
fn an_ini_made_at_random_is_read_as_the_draws_a_concrete_run_makes_and_what_each_wears() {
    let found = found(20);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
#[ignore = "as many inis as CLEF_INIS says"]
fn as_many_inis_made_at_random_as_asked_are_read_as_the_draws_a_concrete_run_makes() {
    let count = std::env::var("CLEF_INIS").ok().and_then(|n| n.parse().ok()).expect("set CLEF_INIS to a number");
    let found = found(count);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

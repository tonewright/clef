// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use xxmi_framework_table::fixture::LOADER;
use xxmi_eval::{load_set, Conditions};
use xxmi_host::{Host, Scene};
use xxmi_program::Program;
use xxmi_logic::Condition;
use xxmi_kinds::{inputs, kinds};

use super::random::{text, written, wrong, Section};
use super::{World, WORLDS};
use crate::{settle_together, Settled};

const NAMES: [&str; 3] = ["a", "b", "c"];

fn owner(header: &str) -> usize {
    match header.starts_with("[CommandList") || header.starts_with("[CustomShader") || header.starts_with("[TextureOverride") || header.starts_with("[Present") {
        true => header.bytes().fold(7usize, |all, byte| all.wrapping_mul(31).wrapping_add(usize::from(byte))) % NAMES.len(),
        false => 0,
    }
}

// An ini reads what another leaves a variable at the end of a frame, and what it writes itself as if it alone did: only
// `[Present]` writes what the others read, a list, which any may run, writes nothing, and each binds resources of its own.
// None nulls a resource, as no ini is told that another did.
// An override starts what it writes afresh, as it would keep what another ini left for the first frames alone.
fn named(line: &str, (at, header): (usize, &str)) -> String {
    let (present, list) = (header == "[Present]", header.starts_with("[CommandList") || header.starts_with("[CustomShader"));
    let writes = ["pre ", "post "].iter().fold(line, |line, phase| line.strip_prefix(phase).unwrap_or(line)).starts_with("$flag");
    let nulls = line.contains("Resource") && line.ends_with(" = null");
    if nulls || list && (writes || line.contains("Resource") && !line.starts_with("if") && !line.starts_with("else")) {
        return String::new();
    }
    let mut parts = line.split("$flag");
    let mut out = parts.next().expect("a first part").to_string();
    for (nth, part) in parts.enumerate() {
        let (flag, rest) = part.split_at(1);
        let of = match (present, writes && nth == 0 || flag == "0" && !list) {
            (true, _) if writes && nth == 0 || flag == "0" => NAMES[at].to_string(),
            (true, _) => NAMES[(at + flag.parse::<usize>().expect("a flag's number")) % NAMES.len()].to_string(),
            (false, true) => format!("{}own", NAMES[at]),
            (false, false) => NAMES[(at + flag.parse::<usize>().expect("a flag's number")) % NAMES.len()].to_string(),
        };
        out += &format!("$\\a\\flag{flag}{of}{rest}");
    }
    out.replace("$switch", "$\\a\\switch").replace("Resource", &format!("Resource\\{}\\", NAMES[at])) + "\n"
}

fn apart(sections: &[Section]) -> Vec<String> {
    let mut out: Vec<String> = NAMES.iter().map(|name| format!("namespace = {name}\n")).collect();
    let lists: Vec<(String, usize)> = sections.iter().filter_map(|section| Some((section.header.strip_prefix("[CommandList")?.trim_end_matches(']').to_string(), owner(&section.header)))).collect();
    for section in sections {
        let (at, own) = (owner(&section.header), text(std::slice::from_ref(section)));
        let (header, body) = own.split_once('\n').expect("a header");
        let mut body: String = match header {
            "[Constants]" => body.lines().flat_map(|line| match line.strip_prefix("global $flag") {
                Some(flag) => NAMES.iter().flat_map(|name| ["", "own"].map(|own| format!("global $flag{}{name}{own}{}\n", &flag[..1], &flag[1..]))).collect(),
                None => vec![format!("{line}\n")],
            }).collect(),
            _ => {
                let local = body.contains("local $tmp");
                let lines = body.lines().filter(|line| local || !line.starts_with("$tmp ="));
                lines.map(|line| named(line, (at, header))).map(|line| if local { line } else { line.replace("$tmp", "$\\a\\tmp") }).collect()
            }
        };
        for (list, holds) in &lists {
            let shader = format!("CustomShaderC{}", &list[1..]);
            body = body.replace(&shader, &format!("CustomShader\\{}\\C{}", NAMES[owner(&format!("[{shader}]"))], &list[1..]));
            body = body.replace(&format!("CommandList{list}"), &format!("CommandList\\{}\\{list}", NAMES[*holds]));
        }
        if header.starts_with("[TextureOverridePart") {
            body.insert_str(0, &(0..3).map(|flag| format!("$\\a\\flag{flag}{}own = 0\n", NAMES[at])).collect::<String>());
        }
        match header.starts_with("[Resource") {
            true => out.iter_mut().for_each(|ini| *ini += &own),
            false => out[at] += &format!("{header}\n{body}"),
        }
    }
    // One ini sets what another declares, where no third writes it.
    let set = |line: &str| Some(format!("$\\a\\{} =", line.strip_prefix("global $")?.strip_suffix(" = 1")?));
    let sets: String = out[0].lines().filter_map(set).filter(|set| !out.iter().any(|ini| ini.contains(set.as_str()))).map(|set| format!("{set} 2\n")).collect();
    out[2] += &format!("[Constants]\n{sets}");
    out
}

fn draws(source: &str) -> Vec<usize> {
    source.lines().enumerate().filter(|(_, line)| line.contains("drawindexed")).map(|(at, _)| at).collect()
}

fn held(found: &Conditions, entry: &str, (home, runs): (usize, &[usize]), (program, line): (usize, usize)) -> Vec<Option<Condition>> {
    if program == home {
        return vec![Some(found.at(entry, line))];
    }
    runs.iter().map(|&run| found.within_beside(found.entry(entry), run, (program, line))).collect()
}

fn holding(when: &Condition, at: &BTreeMap<String, i32>, untold: bool) -> bool {
    when.clauses().iter().any(|clause| clause.iter().all(|term| at.get(&term.variable).map_or(untold, |&value| term.compare.holds(value, term.value))))
}

fn disagreements(sources: &[String], (at_most, exact): (usize, bool)) -> Vec<String> {
    let named: Vec<(&str, &str)> = NAMES.iter().zip(sources).map(|(name, source)| (*name, source.as_str())).collect();
    let programs = Program::read_beside(&[], &named);
    let all: Vec<&Program> = programs.iter().collect();
    let inputs = inputs(&kinds(&LOADER, &all), &Scene::at_rest(&LOADER));
    if !inputs.resting.is_empty() || !inputs.copies.is_empty() {
        return Vec::new();
    }
    let worked = Default::default();
    let read = load_set::read(&LOADER, &programs, &inputs, &worked);
    let scenes: Vec<Scene> = programs.iter().map(|program| Scene::drawing(&LOADER, program)).collect();
    let told = programs.iter().zip(&scenes).zip(&read.found).all(|((program, host), found)| {
        found.given_up().is_empty() && program.index.atoms.iter().all(|atom| host.atom(atom).is_some()) && program.overrides().all(|(_, section)| host.drawn(&section.name, section.shows).is_some())
    });
    let runs: Vec<Vec<usize>> = sources.iter().map(|source| source.lines().enumerate().filter(|(_, line)| line.contains("run = ")).map(|(at, _)| at).collect()).collect();
    let mut out = Vec::new();
    for mut state in super::states(&programs[0], &inputs, &scenes[0], at_most) {
        state.retain(|name, _| inputs.closed.contains(name));
        let at: BTreeMap<String, i32> = state.iter().map(|(name, value)| (name.clone(), *value as i32)).collect();
        for seed in 0..if told { 1 } else { WORLDS } {
            let worlds: Vec<World> = scenes.iter().map(|host| World { host, seed }).collect();
            let hosts: Vec<&dyn Host> = worlds.iter().map(|world| world as &dyn Host).collect();
            let settled = settle_together(&all, &hosts, &vec![&state; programs.len()]);
            for (home, (ran, found)) in settled.iter().zip(&read.found).enumerate() {
                let sure = sure(ran, &programs[home], (home, &draws(&sources[home])));
                for (_, section) in programs[home].overrides().chain(programs[home].section("present").map(|at| (at, &programs[home].sections[at]))) {
                    for (program, source) in sources.iter().enumerate() {
                        for line in draws(source) {
                            let when = held(found, &section.name, (home, &runs[home]), (program, line));
                            let holds = |untold: bool| when.iter().any(|when| when.as_ref().map_or(untold, |when| holding(when, &at, untold)));
                            let drew = sure.contains(&(section.name.to_ascii_lowercase(), program, line));
                            if drew && !holds(true) || exact && section.kind.is_override() && holds(false) && !drew && told && ran.steady {
                                out.push(format!("{} of {} runs line {line} of {} at {at:?}: {drew} concretely, {when:?}", section.name, NAMES[home], NAMES[program]));
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

fn sure(ran: &Settled, program: &Program, (home, own): (usize, &[usize])) -> BTreeSet<(String, usize, usize)> {
    let entries = program.overrides().map(|(_, section)| section.name.to_ascii_lowercase()).chain([String::from("present")]);
    let own = entries.flat_map(|entry| own.iter().filter(|&&line| ran.surely(&entry, line)).map(|&line| (entry.clone(), home, line)).collect::<Vec<_>>());
    own.chain(ran.crossed().into_iter().filter(|(.., sure)| *sure).map(|(entry, program, line, _)| (entry.to_string(), program, line))).collect()
}

fn missed(sections: &[Section]) -> Vec<String> {
    disagreements(&apart(sections), (24, false))
}

// The door keeps a run for the inis given what it was; nothing it answers may turn on that.
fn kept(sections: &[Section]) -> Vec<String> {
    let sources = apart(sections);
    let named: Vec<(&str, &str)> = NAMES.iter().zip(&sources).map(|(name, source)| (*name, source.as_str())).collect();
    let programs = Program::read_beside(&[], &named);
    let inputs = inputs(&kinds(&LOADER, &programs.iter().collect::<Vec<_>>()), &Scene::at_rest(&LOADER));
    let (worked, keeping) = (load_set::Worked::default(), load_set::Worked::keeping());
    let (plain, kept) = (load_set::read(&LOADER, &programs, &inputs, &worked), load_set::read(&LOADER, &programs, &inputs, &keeping));
    let mut out = Vec::new();
    for (home, (one, two)) in plain.found.iter().zip(&kept.found).enumerate() {
        if one.given_up() != two.given_up() {
            out.push(format!("{} gives up {:?}, kept {:?}", NAMES[home], one.given_up(), two.given_up()));
        }
        for (_, section) in programs[home].overrides() {
            for line in draws(&sources[home]) {
                let said = |found: &Conditions| format!("{:?} {:?}", found.at(&section.name, line), found.runs(found.entry(&section.name), line));
                if said(one) != said(two) {
                    out.push(format!("{} of {} line {line}: {}, kept {}", section.name, NAMES[home], said(one), said(two)));
                }
            }
        }
    }
    out
}

#[test]
fn a_set_of_inis_is_answered_the_same_with_its_runs_kept() {
    let found = wrong(0..200, &kept, &|sections| apart(sections).join("-----\n"));
    assert!(found.is_empty(), "{}", found.join("\n"));
}

// What one ini cannot tell another is open there, so a set of inis may be said to draw in a state more than it does.
#[test]
fn inis_made_at_random_that_run_each_others_lists_miss_no_draw_and_few_are_said_to_draw_more() {
    let found = wrong(0..200, &missed, &|sections| apart(sections).join("-----\n"));
    assert!(found.is_empty(), "{}", found.join("\n"));
    let more = (0..200).filter(|&seed| !disagreements(&apart(&written(seed)), (24, true)).is_empty()).count();
    assert!(more <= 5, "{more} of 200 are said to draw more");
}

#[test]
#[ignore = "as many as CLEF_INIS says"]
fn as_many_sets_of_inis_as_asked_miss_no_draw() {
    let count = std::env::var("CLEF_INIS").ok().and_then(|n| n.parse().ok()).expect("set CLEF_INIS to a number");
    let mut found = wrong(0..count, &missed, &|sections| apart(sections).join("-----\n"));
    found.extend(wrong(0..count, &kept, &|sections| apart(sections).join("-----\n")));
    assert!(found.is_empty(), "{}", found.join("\n"));
}

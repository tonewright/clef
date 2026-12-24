// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet, HashMap};

use xxmi_eval::{Program, Scene};
use xxmi_settle::{settle, Settled};
use xxmi_frameworks::WWMI;

use crate::{DrawCall, Draws};

const EXPORTER: &str = r"
[Constants]
global persist $swapvar_hair = 0
global $object_detected = 0
global $mod_enabled = 0
global $mod_id = -1000
global $draw_component_1 = 1

[Present]
if $object_detected
    if $mod_enabled
        post $object_detected = 0
        run = CommandListUpdateMergedSkeleton
    else
        if $mod_id == -1000
            run = CommandListRegisterMod
        endif
    endif
endif

[CommandListRegisterMod]
$mod_id = $\WWMIv1\mod_id
if $mod_id >= 0
    $mod_enabled = 1
endif

[CommandListUpdateMergedSkeleton]
run = CommandListToggles

[CommandListToggles]
$draw_component_1 = ($swapvar_hair == 0)

[TextureOverrideComponent1]
hash = aaaaaaaa
$object_detected = 1
if $mod_enabled
    if ResourceMergedSkeleton !== null
        if $draw_component_1
            drawindexed = 100, 0, 0
        endif
    endif
endif
";

#[derive(Default)]
struct Parity {
    checks: usize,
    agreed: usize,
    ran_where_read_says_not: usize,
    held_where_run_says_not: usize,
    guessed: usize,
    unsteady: usize,
    order: usize,
    settles: usize,
    settles_guessed: usize,
    settles_unsteady: usize,
    settles_order: usize,
    shown: BTreeMap<String, (usize, String)>,
}

fn domain(variable: &str, draws: &Draws, source: &str) -> Vec<i32> {
    let mut out: BTreeSet<i32> = BTreeSet::from([0]);
    let declared = draws.constants.iter().find(|c| c.name == variable);
    out.extend(declared.map(|c| c.value));
    for call in &draws.calls {
        for term in call.condition.clauses().iter().flatten().filter(|t| t.variable == variable) {
            out.extend([term.value - 1, term.value, term.value + 1]);
        }
    }
    let program = xxmi_eval::Program::read(source);
    for key in program.keys() {
        for (name, values) in program.key_lists(key) {
            if name == variable {
                out.extend(values.iter().map(|&v| v as i32));
            }
        }
    }
    out.into_iter().collect()
}

fn states(variables: &[&str], draws: &Draws, source: &str) -> Vec<BTreeMap<String, i32>> {
    let domains: Vec<Vec<i32>> = variables.iter().map(|v| domain(v, draws, source)).collect();
    let product: usize = domains.iter().map(Vec::len).product();
    if product <= 64 {
        let mut out = vec![BTreeMap::new()];
        for (name, values) in variables.iter().zip(&domains) {
            out = out
                .into_iter()
                .flat_map(|state| {
                    values.iter().map(move |v| {
                        let mut next = state.clone();
                        next.insert(name.to_string(), *v);
                        next
                    })
                })
                .collect();
        }
        return out;
    }
    let base: BTreeMap<String, i32> = variables.iter().zip(&domains).map(|(n, d)| (n.to_string(), d[0])).collect();
    let mut out = Vec::new();
    for (name, values) in variables.iter().zip(&domains) {
        for v in values {
            let mut next = base.clone();
            next.insert(name.to_string(), *v);
            out.push(next);
        }
    }
    out
}

fn parity(source: &str, name: &str, into: &mut Parity) {
    let draws = crate::fixture::draws(source);
    let program = Program::read(source);
    let lines = crate::draw_line_numbers(source);
    let mut cache: HashMap<Vec<(String, i32)>, Settled> = HashMap::new();
    let mut sites: BTreeMap<(u32, usize), Vec<&DrawCall>> = BTreeMap::new();
    for call in &draws.calls {
        let Some(line) = call.ordinal.and_then(|o| lines.get(o)).copied() else { continue };
        sites.entry((call.component, line)).or_default().push(call);
    }
    for ((component, line), calls) in sites {
        let entry = format!("textureoverridecomponent{component}");
        let variables: Vec<&str> = calls
            .iter()
            .flat_map(|c| c.condition.variables())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let call = calls[0];
        for state in states(&variables, &draws, source) {
            let key: Vec<(String, i32)> = state.clone().into_iter().collect();
            let settled = cache.entry(key).or_insert_with(|| {
                let pinned = state.iter().map(|(k, v)| (k.clone(), f64::from(*v))).collect();
                let settled = settle(&program, &Scene::drawing(&WWMI, &program), &pinned);
                into.settles += 1;
                into.settles_guessed += usize::from(settled.guessed);
                into.settles_unsteady += usize::from(!settled.steady);
                into.settles_order += usize::from(settled.order_dependent);
                settled
            });
            into.checks += 1;
            let ran = settled.ran(&entry, line);
            let holds = calls.iter().any(|c| c.condition.holds(&state));
            if ran == holds {
                into.agreed += 1;
                continue;
            }
            if ran {
                into.ran_where_read_says_not += 1;
            } else {
                into.held_where_run_says_not += 1;
            }
            into.guessed += usize::from(settled.guessed);
            into.unsteady += usize::from(!settled.steady);
            into.order += usize::from(settled.order_dependent);
            let seen = into.shown.entry(name.to_string()).or_insert((0, String::new()));
            seen.0 += 1;
            if seen.1.is_empty() {
                seen.1 = format!(
                    "{name}:{}  when {:?}  at {state:?}  ran {ran}  guessed {}  steady {}  order {}",
                    line + 1,
                    call.condition,
                    settled.guessed,
                    settled.steady,
                    settled.order_dependent
                );
            }
        }
    }
}

#[test]
fn running_the_exporter_s_shape_agrees_with_reading_it() {
    let mut found = Parity::default();
    parity(EXPORTER, "exporter", &mut found);
    assert!(found.checks > 0);
    assert_eq!(found.agreed, found.checks, "{:#?}", found.shown);
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn running_a_real_library_agrees_with_reading_it() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY");
    };
    let mut stack = vec![std::path::PathBuf::from(&root)];
    let mut found = Parity::default();
    let mut inis = 0;
    let started = std::time::Instant::now();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")) {
                let Ok(bytes) = std::fs::read(&path) else { continue };
                inis += 1;
                let name = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
                parity(&String::from_utf8_lossy(&bytes), &name, &mut found);
            }
        }
    }
    println!(
        "{inis} inis in {:?}: {} checks, {} agree; ran where the read says not {}, held where the run says not {}; \
         of the disagreements {} guessed, {} unsteady, {} order-dependent",
        started.elapsed(),
        found.checks,
        found.agreed,
        found.ran_where_read_says_not,
        found.held_where_run_says_not,
        found.guessed,
        found.unsteady,
        found.order
    );
    println!(
        "{} settles: {} guessed, {} unsteady, {} order-dependent",
        found.settles, found.settles_guessed, found.settles_unsteady, found.settles_order
    );
    for (n, example) in found.shown.values() {
        println!("  {n:4}  {example}");
    }
}

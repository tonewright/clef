// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a program holds at rest: a detected variable while nothing it watches for is on screen, and a key before
//! anybody presses it.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_framework_table::Framework;
use xxmi_host::{Host, Scene};
use xxmi_program::Program;
use xxmi_logic::expr::Value;
use xxmi_kinds::{Kind, Variable};

use super::{settle, settle_together};

/// Each detected variable's `default` replaced by its value at rest with nothing detected, from the first program that
/// writes it, and each key's and menu choice's by its value at rest with the model drawn and nothing pressed or clicked.
pub fn at_rest(framework: &Framework, programs: &[&Program], variables: &mut [Variable]) {
    detected_at_rest(framework, programs, variables);
    keys_at_rest(framework, programs, variables);
    super::sighted::sighted(framework, programs, variables);
}

fn keys_at_rest(framework: &Framework, programs: &[&Program], variables: &mut [Variable]) {
    let keys: Vec<usize> = (0..variables.len())
        .filter(|&at| matches!(variables[at].kind, Kind::Key | Kind::Menu) && programs.iter().any(|program| program.index.slots.get(&variables[at].name).is_some_and(|&slot| program.written_past_constants[slot])))
        .collect();
    if keys.is_empty() {
        return;
    }
    let scenes: Vec<Scene> = programs.iter().map(|program| Scene::drawing(framework, program)).collect();
    let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
    let none = BTreeMap::new();
    let pinned = vec![&none; programs.len()];
    let settled = settle_together(programs, &hosts, &pinned);
    for at in keys {
        let name = &variables[at].name;
        let rested = programs.iter().zip(&settled).filter(|(program, s)| s.steady && program.index.slots.contains_key(name)).find_map(|(_, s)| match s.value(name) {
            Value::Num(n) => Some(n),
            _ => None,
        });
        let Some(n) = rested.filter(|&n| n != variables[at].default) else { continue };
        let declared = variables[at].default;
        if !programs.iter().any(|program| cycles_through(program, name, declared)) {
            variables[at].values.retain(|&v| v != declared);
        }
        if !variables[at].values.contains(&n) {
            variables[at].values.push(n);
            variables[at].values.sort_by(f64::total_cmp);
        }
        variables[at].default = n;
    }
}

fn cycles_through(program: &Program, name: &str, value: f64) -> bool {
    let Some(&slot) = program.index.slots.get(name) else { return false };
    program.keys().iter().flat_map(|key| &key.lists).any(|(at, values)| *at == slot && values.contains(&value))
}

fn detected_at_rest(framework: &Framework, programs: &[&Program], variables: &mut [Variable]) {
    let mut open: BTreeSet<usize> = (0..variables.len()).filter(|&at| variables[at].kind == Kind::Detected).collect();
    for program in programs {
        if open.is_empty() {
            return;
        }
        let writes: Vec<usize> = open
            .iter()
            .copied()
            .filter(|&at| program.index.slots.get(&variables[at].name).is_some_and(|&slot| program.zero[slot]))
            .collect();
        if writes.is_empty() {
            continue;
        }
        let undetected = settle(program, &Scene::undetected(framework, program), &BTreeMap::new());
        let blank = std::cell::OnceCell::new();
        let shown = std::cell::OnceCell::new();
        for at in writes {
            let settled = match variables[at].through_drawing {
                true => blank.get_or_init(|| settle(program, &Scene::blank(framework, program), &BTreeMap::new())),
                false => &undetected,
            };
            if let Value::Num(n) = settled.value(&variables[at].name) {
                variables[at].default = n;
                variables[at].drawn = match shown.get_or_init(|| settle(program, &Scene::drawing(framework, program), &BTreeMap::new())).value(&variables[at].name) {
                    Value::Num(drawn) if drawn != n => Some(drawn),
                    _ => None,
                };
                open.remove(&at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xxmi_framework_table::fixture::{LOADER, RING};
    use xxmi_kinds::kinds;

    const MASTER: &str = r"
namespace = fll\Master
[Constants]
global persist $swapvar = 0
global $active1 = 0
[TextureOverrideComponentDa]
hash = 703ef664
$active1 = 8
$swapvar = 2
[Present]
if $active1 > 0
    $active1 = $active1 - 1
endif
if $active1 <= 0
    $swapvar = 1
endif
";

    const VARIANT: &str = r"
[TextureOverrideComponent0]
hash = aabbccdd
match_first_index = 0
match_index_count = 12
if $\fll\master\swapvar == 1
    drawindexed = 12, 0, 0
endif
";

    fn rested(sources: &[&str]) -> Vec<Variable> {
        let programs: Vec<Program> = sources.iter().map(|s| Program::read(s)).collect();
        let every: Vec<&Program> = programs.iter().collect();
        let mut variables = kinds(&LOADER, &every);
        at_rest(&LOADER, &every, &mut variables);
        variables
    }

    fn named<'a>(variables: &'a [Variable], name: &str) -> &'a Variable {
        variables.iter().find(|v| v.name == name).unwrap_or_else(|| panic!("no {name} in {variables:?}"))
    }

    #[test]
    fn a_detected_variant_rests_where_the_mod_falls_back_with_nothing_detected() {
        let variables = rested(&[MASTER, VARIANT]);
        let swapvar = named(&variables, r"\fll\master\swapvar");
        assert_eq!(swapvar.kind, Kind::Detected);
        assert_eq!(swapvar.default, 1.0);
    }

    #[test]
    fn a_detected_variable_says_what_it_holds_while_its_own_mod_is_drawn() {
        let liber = "namespace = redcoat\n[Constants]\nglobal $object_detected = 0\nglobal persist $redcoatactive = 0\n[Present]\nif $object_detected == 0\n\t$redcoatactive = 0\nelse\n\t$redcoatactive = 1\nendif\n[TextureOverrideComponent0]\nhash = 4e4dc18e\nmatch_first_index = 0\n$object_detected = 1\ndrawindexed = 3, 0, 0\n";
        let variables = rested(&[liber]);
        let active = named(&variables, r"\redcoat\redcoatactive");
        assert_eq!((active.kind, active.default, active.drawn), (Kind::Detected, 0.0, Some(1.0)));
    }

    #[test]
    fn a_flag_the_loaders_own_detection_decides_rests_where_nothing_is_drawn() {
        let variables = rested(&[RING]);
        assert_eq!((named(&variables, r"\ring\ultactive").default, named(&variables, r"\ring\glow").default), (0.0, 0.0));
    }

    #[test]
    fn a_key_or_a_menus_choice_rests_where_present_puts_it_before_anybody_presses_or_clicks() {
        let text = r"
[Constants]
global persist $lower = 1
global persist $stockings = -1
global persist $shoes = 2
[KeyLower]
key = VK_1
type = cycle
$lower = 0,1
[KeyStockings]
key = VK_2
type = cycle
$stockings = 0,1
[KeyShoes]
key = VK_3
type = cycle
$shoes = 0,1,2
[Present]
if $stockings < 0
    $stockings = $lower
endif
";
        let menu = "namespace = menu\n[Constants]\nglobal persist $look = 2\nglobal $button_x = 100\n[KeyClick]\nkey = VK_LBUTTON\nrun = CommandListClicked\n[CommandListClicked]\nif cursor_x > $button_x && cursor_x < $button_x + 40\n    $look = $look + 1\nendif\n[Present]\nif $look > 1\n    $look = 0\nendif\n[TextureOverrideComponent4]\nhash = cccccccc\nif $look == 0\n    drawindexed = 10, 0, 0\nendif\n";
        let variables = rested(&[text, menu]);
        assert_eq!(named(&variables, "stockings").values, vec![0.0, 1.0]);
        assert_eq!(named(&variables, "stockings").default, 1.0);
        assert_eq!(named(&variables, "shoes").default, 2.0);
        let look = named(&variables, r"\menu\look");
        assert_eq!((look.kind, look.default, look.values.contains(&2.0)), (Kind::Menu, 0.0, false));
    }

    #[test]
    fn a_detected_variable_nothing_puts_back_rests_at_its_declared_value() {
        let text = "[Constants]\nglobal persist $seen = 3\n[TextureOverrideWatch]\nhash = 01\n$seen = 5\n";
        let variables = rested(&[text]);
        let seen = named(&variables, "seen");
        assert_eq!(seen.kind, Kind::Detected);
        assert_eq!(seen.default, 3.0);
    }
}

// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_answer::texture::{Effect, Given};

use super::state;
use crate::fixture::draws;

fn numbers(effect: &Effect) -> Vec<(&str, Option<f64>, bool)> {
    effect.numbers.iter().map(|(name, Given { rests, moves, .. })| (name.as_str(), *rests, *moves)).collect()
}

#[test]
fn a_glow_s_run_reads_the_numbers_set_before_it_by_each_case_and_leaves_all_but_how_much_it_shifts_by_at_zero() {
    let read = draws(
        r"[Constants]
global persist $lit = 1
global $half = 0.5
[KeyLit]
key = 1
type = cycle
$lit = 0,1
[TextureOverrideComponent4]
hash = aa
$\RabbitFX\interpolate = 0.25
if $lit == 1
    Resource\RabbitFX\GlowMap = ref ResourceWarm
    $\RabbitFX\brightness = 20 * $half
else
    Resource\RabbitFX\GlowMap = ref ResourceCold
    $\RabbitFX\brightness = 30
    $\RabbitFX\h = time * 10
endif
run = CommandList\RabbitFX\Run
drawindexed = 10, 0, 0
run = CommandList\RabbitFX\Clear
Resource\RabbitFX\GlowMap = ref ResourceCold
$\RabbitFX\h = $lit * 90
run = CommandList\RabbitFX\Run
run = CommandList\RabbitFX\Run
drawindexed = 20, 10, 0
[ResourceWarm]
filename = Warm.dds
[ResourceCold]
filename = Cold.dds
",
    );
    let glows = |name: &str| read.effects.iter().filter(|effect| effect.resource == name).collect::<Vec<_>>();
    let [warm] = glows("resourcewarm")[..] else { panic!("{:?}", read.effects) };
    assert_eq!((warm.role.word(), warm.library.as_str(), warm.components.as_deref(), numbers(warm)), ("glow", "rabbitfx", Some(&[4][..]), vec![("brightness", Some(10.0), false), ("interpolate", Some(0.25), false)]));
    assert_eq!([0, 1].map(|lit| warm.condition.holds(&state(&[("lit", lit)]))), [false, true]);
    let [cold, again] = glows("resourcecold")[..] else { panic!("{:?}", read.effects) };
    assert_eq!(numbers(cold), [("brightness", Some(30.0), false), ("h", None, true), ("interpolate", Some(0.25), false)]);
    assert_eq!([0, 1].map(|lit| cold.condition.holds(&state(&[("lit", lit)]))), [true, false]);
    assert_eq!(numbers(again), [("brightness", Some(0.0), false), ("h", Some(90.0), true), ("s", Some(0.0), false), ("v", Some(0.0), false), ("interpolate", Some(0.25), false)]);
    assert!(again.condition.is_always());
}

#[test]
fn a_list_s_run_is_of_the_parts_that_reach_it_and_a_run_with_no_glow_named_is_none() {
    let read = draws(
        r"[TextureOverrideComponent2]
hash = aa
run = CommandListLines
drawindexed = 10, 0, 0
[TextureOverrideComponent3]
hash = bb
$\RabbitFX\brightness = 5
run = CommandList\RabbitFX\Run
drawindexed = 10, 20, 0
[CommandListLines]
Resource\RabbitFX\GlowMap = ref ResourceLines
$\RabbitFX\brightness = 5
run = CommandList\RabbitFX\Run
[CommandListUnrun]
Resource\RabbitFX\GlowMap = ref ResourceLines
$\RabbitFX\brightness = 9
run = CommandList\RabbitFX\Run
[ResourceLines]
filename = Lines.dds
",
    );
    let found: Vec<_> = read.effects.iter().map(|effect| (effect.resource.as_str(), effect.components.as_deref(), numbers(effect))).collect();
    assert_eq!(found, [("resourcelines", Some(&[2][..]), vec![("brightness", Some(5.0), false)]), ("resourcelines", None, vec![("brightness", Some(9.0), false)])]);
}

#[test]
fn parts_lit_alike_at_states_of_their_own_keep_them_apart() {
    let part = |id: u32, hash: &str, when: &str| format!("[TextureOverrideComponent{id}]\nhash = {hash}\nResource\\RabbitFX\\GlowMap = ref ResourceLines\nif {when}\n$\\RabbitFX\\brightness = 8\nelse\n$\\RabbitFX\\brightness = 2\nendif\nrun = CommandList\\RabbitFX\\Run\ndrawindexed = 10, {id}0, 0\n");
    let text = format!("[Constants]\nglobal persist $a = 0\nglobal persist $b = 0\n[KeyA]\nkey = 1\ntype = cycle\n$a = 0, 1\n[KeyB]\nkey = 2\ntype = cycle\n$b = 0, 1\n{}{}{}[ResourceLines]\nfilename = Lines.dds\n", part(2, "aa", "$a == 1"), part(3, "bb", "$b == 1"), part(4, "cc", "$b == 1"));
    let read = draws(&text);
    let parts = |bright: f64, lit: &[(&str, i32)]| {
        let held = read.effects.iter().filter(|effect| numbers(effect)[0].1 == Some(bright) && effect.condition.holds(&state(lit)));
        let mut parts: Vec<u32> = held.flat_map(|effect| effect.components.clone().unwrap()).collect();
        parts.sort_unstable();
        parts
    };
    for (a, b, bright, dim) in [(0, 0, &[][..], &[2, 3, 4][..]), (1, 0, &[2], &[3, 4]), (0, 1, &[3, 4], &[2])] {
        assert_eq!((&parts(8.0, &[("a", a), ("b", b)])[..], &parts(2.0, &[("a", a), ("b", b)])[..]), (bright, dim));
    }
    assert_eq!(read.effects.len(), 4);
}

#[test]
fn a_glow_map_bound_at_the_register_the_library_reads_is_handed_its_numbers_too() {
    let read = draws(
        r"[TextureOverrideComponent2]
hash = aa
$\RabbitFX\brightness = 50
ps-t17 = ResourceLines
run = CommandList\RabbitFX\Run
drawindexed = 10, 0, 0
[ResourceLines]
filename = Lines.dds
",
    );
    let found: Vec<_> = read.effects.iter().map(|effect| (effect.resource.as_str(), effect.role.word(), effect.components.as_deref(), numbers(effect))).collect();
    assert_eq!(found, [("resourcelines", "glow", Some(&[2][..]), vec![("brightness", Some(50.0), false)])]);
}

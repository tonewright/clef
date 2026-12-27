// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::{Program, Stmt};
use xxmi_kinds::{kinds, Kind, Variable};
use xxmi_logic::{Compare, Condition};

use super::conditions::{line_of, run};

fn found(source: &str) -> Vec<Variable> {
    kinds(&LOADER, &[&Program::read(source)])
}

fn kind(found: &[Variable], name: &str) -> (Kind, Vec<f64>) {
    let v = found.iter().find(|v| v.name == name).unwrap_or_else(|| panic!("no {name} in {found:?}"));
    (v.kind, v.values.clone())
}

const COUNTDOWN: &str = r"
[Constants]
global $key_c = 1
global $active1 = 0
global persist $swapvar = 1
global $mod_active = 0

[TextureOverrideSelf]
hash = aaaaaaaa
$mod_active = 2

[TextureOverrideUltHair]
hash = f0c34a19
$key_c = 2
this = ResourceUlt

[TextureOverrideSeen]
hash = 703ef664
$active1 = 8
$swapvar = 2

[Present]
post $key_c = $key_c - 1
post $mod_active = $mod_active - 1
if $active1 > 0
    $active1 = $active1 - 1
endif
if $active1 <= 0
    $swapvar = 1
endif

[TextureOverrideComponent1]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 3
if $key_c > 0
    ps-t0 = ResourceUlt
else
    ps-t0 = ResourceRest
endif
drawindexed = 3, 0, 0

[ResourceUlt]
filename = ult.dds

[ResourceRest]
filename = rest.dds
";

#[test]
fn a_countdown_an_override_sets_and_present_runs_down_with_no_floor_is_what_the_game_drew_and_one_with_a_floor_or_on_the_mods_own_hash_is_not() {
    let ult = run(&[COUNTDOWN])[0].at("TextureOverrideComponent1", line_of(COUNTDOWN, "ps-t0 = ResourceUlt"));
    assert_eq!(ult, Condition::term("key_c", Compare::Eq, 1));
    let found = found(COUNTDOWN);
    assert_eq!(kind(&found, "key_c"), (Kind::Detected, vec![0.0, 1.0]));
    assert_ne!(kind(&found, "active1").0, Kind::Detected);
    assert_ne!(kind(&found, "mod_active").0, Kind::Detected);
}

const STAMP: &str = r"
[Constants]
global $check_val = 0
global $check_count = 0
global $shoet_time
global $ever = 0

[TextureOverridePosition]
hash = 0b71b442
if $check_val == 0
    $check_count = time + 3.2
    $shoet_time = time
endif
$check_val = 1
$ever = time + 1

[TextureOverrideComponent3]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 3
if $check_count > time
    drawindexed = 3, 0, 0
endif
if $check_count < time
    drawindexed = 3, 3, 0
endif
if time - $shoet_time < 10
    drawindexed = 3, 6, 0
endif
if $ever > 0
    drawindexed = 3, 9, 0
endif
";

#[test]
fn a_time_stamp_an_override_writes_is_what_the_game_drew_where_each_read_compares_it_with_the_time() {
    let conditions = &run(&[STAMP])[0];
    let at = |text| conditions.at("TextureOverrideComponent3", line_of(STAMP, text));
    assert_eq!(at("drawindexed = 3, 0, 0"), Condition::term("check_count", Compare::Eq, 1));
    assert_eq!(at("drawindexed = 3, 3, 0"), Condition::term("check_count", Compare::Eq, 0));
    assert_eq!(at("drawindexed = 3, 6, 0"), Condition::term("shoet_time", Compare::Eq, 1));
    let found = found(STAMP);
    assert_eq!(kind(&found, "check_count"), (Kind::Detected, vec![0.0, 1.0]));
    assert_ne!(kind(&found, "ever").0, Kind::Detected);
}

const REFUSED: &str = r"
[Constants]
global $shader = 0
global $bound = 0
global $twice = 0
global $copied = 0
global $other = 0
global $once = 0
global $odd = 0

[ShaderOverrideBody]
hash = 0123456789abcdef
$shader = 2

[TextureOverrideBound]
hash = 22222222
$bound = time + 1
this = ResourceRest

[TextureOverrideTwice]
hash = 33333333
$twice = 2

[TextureOverrideCopied]
hash = 44444444
$copied = 2

[TextureOverrideOnce]
hash = 55555555
$once = 1

[TextureOverrideOdd]
hash = 66666666
$odd = time * time

[Present]
post $shader = $shader - 1
post $twice = $twice - 2
post $copied = $copied - 1
$other = $copied
post $once = $once - 1

[TextureOverrideComponent1]
hash = aaaaaaaa
match_first_index = 0
match_index_count = 3
if $shader > 0 && $bound > time && $twice > 0 && $copied > 0 && $once > 0 && $odd > time
    drawindexed = 3, 0, 0
endif

[ResourceRest]
filename = rest.dds
";

fn spelled(program: &Program, section: &str, name: &str) -> Vec<Option<f64>> {
    let section = program.sections.iter().find(|s| s.name == section).unwrap_or_else(|| panic!("no {section}"));
    let named = |slot: usize| program.index.names[slot] == name;
    section.body.iter().filter_map(|stmt| match stmt {
        Stmt::Set { slot, value, .. } if named(*slot) => Some(value.and_then(|v| v.number(&program.nodes))),
        _ => None,
    }).collect()
}

#[test]
fn a_flag_is_read_as_what_the_game_drew_only_where_every_write_and_read_of_it_is_the_latchs() {
    let program = Program::read(REFUSED);
    for (section, name) in [("shaderoverridebody", "shader"), ("textureoverridetwice", "twice"), ("textureoverridecopied", "copied")] {
        assert_eq!(spelled(&program, section, name), [Some(2.0)], "{name}");
    }
    assert_eq!(spelled(&program, "present", "once"), [None]);
    assert_eq!(spelled(&program, "textureoverridebound", "bound"), [None]);
    assert_eq!(spelled(&program, "textureoverrideodd", "odd"), [None]);
}

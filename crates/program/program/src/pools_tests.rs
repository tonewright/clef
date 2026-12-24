// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::expr::Node;

use crate::{Program, Stmt};

const POOLS: &str = r"namespace = Mods\Moon

[Constants]
global $instance_id = 0
global $count = 0
global $seen = 0
global $named = 0
global $other = 0
global $unread = 0

[PoolForm]
pool_size = 3
pool_variable_default_value = -1

[PoolCounted]
pool_size = 3

[PoolPlain]
pool_size = 3

[Present]
$PoolForm[*] = 0

[TextureOverrideBody]
hash = 12345678
$instance_id = @vs-cb2
$count = $count + 1
$PoolForm[$instance_id] = 1
$PoolPlain[$count] = 1
if $count == 2
    $PoolCounted[$count] = 1
    $PoolCounted[$count + 1] = 1
endif
$seen = $PoolForm[$instance_id]
$named = $PoolForm[$\Mods\Moon\instance_id]
$other = $PoolForm[$count]
$unread = $PoolCounted[$instance_id]
";

fn sets(program: &Program, section: &str) -> Vec<(String, String)> {
    let index = &program.index;
    let mut out = Vec::new();
    Stmt::each(&program.sections[index.sections[section]].body, &mut |stmt| {
        let Stmt::Set { slot, value, .. } = stmt else { return };
        let value = match value.map(|value| &program.nodes[value.0 as usize]) {
            Some(Node::Num(n)) => n.to_string(),
            Some(Node::Var(slot)) => format!("${}", index.names[*slot as usize]),
            Some(Node::Atom(atom)) => index.atoms[*atom as usize].clone(),
            _ => String::from("?"),
        };
        out.push((index.names[*slot].clone(), value));
    });
    out
}

#[test]
fn a_pool_slot_her_instance_indexes_is_one_variable_from_its_default_and_a_pool_another_index_writes_is_unread_and_an_index_no_variable_spells_names_none() {
    let program = Program::read(POOLS);
    let pair = |slot: &str, value: &str| (slot.to_string(), value.to_string());
    let constants = sets(&program, "constants");
    assert_eq!(constants[0], pair("poolform", "-1"), "{constants:?}");
    assert!(!constants.iter().any(|(slot, _)| slot == "poolcounted" || slot == "poolplain"), "{constants:?}");
    assert_eq!(sets(&program, "present"), [pair("poolform", "0")]);
    assert!(!program.index.names.iter().any(|name| name.contains('+')), "{:?}", program.index.names);
    let ns = r"\mods\moon\";
    assert_eq!(sets(&program, "textureoverridebody")[2..], [
        pair("poolform", "1"),
        pair(&format!("{ns}seen"), "$poolform"),
        pair(&format!("{ns}named"), "$poolform"),
        pair(&format!("{ns}other"), "$poolform[$count]"),
        pair(&format!("{ns}unread"), "$poolcounted[$instance_id]"),
    ]);
}

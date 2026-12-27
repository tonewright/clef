// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Ini;

/// Every `[Key*]` section of a mod, as its ini and its place among the ini's keys, in the order the loader registers
/// them and a press runs them: by full name, `Key\<namespace>\<rest>`, case ignored (IH `RegisterPresetKeyBindings`).
pub fn order(inis: &[Ini]) -> Vec<(usize, usize)> {
    let mut named: Vec<(String, usize, usize)> = Vec::new();
    for (at, ini) in inis.iter().enumerate() {
        let namespace = xxmi_syntax::namespace::of_file(ini.program.declared_namespace(), ini.loaded);
        for (key, section) in ini.program.keys().iter().enumerate() {
            named.push((xxmi_syntax::link::registered(&section.section, namespace), at, key));
        }
    }
    named.sort();
    named.into_iter().map(|(_, ini, key)| (ini, key)).collect()
}

#[cfg(test)]
mod tests {
    use super::order;
    use crate::Ini;
    use xxmi_program::Program;

    #[test]
    fn keys_run_by_their_full_names_a_declared_namespace_standing_for_the_path() {
        let a = Program::read("[KeySwapB]\nkey = 1\n[KeySwapA]\nkey = 1\n");
        let b = Program::read("namespace = Aaa\n[KeyZ]\nkey = 1\n");
        let c = Program::read("[KeyA]\nkey = 1\n");
        let inis = [
            Ini { loaded: r"Mods\Hair\Two.ini", path: "Two.ini", program: &a },
            Ini { loaded: r"Mods\Hair\One.ini", path: "One.ini", program: &b },
            Ini { loaded: r"Mods\hair\one.ini", path: "one.ini", program: &c },
        ];
        assert_eq!(order(&inis), [(1, 0), (2, 0), (0, 1), (0, 0)]);
    }
}

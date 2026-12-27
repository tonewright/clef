// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use key_chord::Key;
use xxmi_program::ToggleKind;

use crate::{fired, fires, Fit, Ini};

/// Every section of `inis` a press of `chord` fires, in the order the loader looks at them: its ini, its place among
/// the ini's keys and whether it steps back.
pub fn pressed(inis: &[Ini], chord: Key) -> Vec<(usize, usize, bool)> {
    let fits = |specs: &[String]| specs.iter().any(|spec| fires(spec, chord));
    let each = order(inis).into_iter().filter_map(|(at, k)| {
        let key = &inis[at].program.keys()[k];
        let back = key.kind == ToggleKind::Cycle && fits(&key.back);
        Some((at, k, fired(Fit { forward: fits(&key.keys), back, held: false })?))
    });
    each.collect()
}

// By full name, `Key\<namespace>\<rest>`, case ignored (IH `RegisterPresetKeyBindings`).
fn order(inis: &[Ini]) -> Vec<(usize, usize)> {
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
    use key_chord::{named, Key};

    use super::{order, pressed};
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

    #[test]
    fn a_press_fires_every_section_bound_to_exactly_it_a_held_one_too_and_steps_only_a_cycle_back() {
        let text = "[KeyA]\nkey = ctrl 1\ntype = cycle\n[KeyB]\nkey = ctrl alt 1\ntype = cycle\n[KeyC]\nkey = no_shift 1\ntype = cycle\n[KeyD]\nkey = ctrl alt 1\ntype = hold\n\
                    [KeyE]\nkey = k\nback = ctrl alt 1\ntype = cycle\n[KeyF]\nkey = k\nback = ctrl alt 1\n[KeyG]\nkey = no_ctrl VK_LBUTTON\ntype = hold\n[KeyH]\nkey = VK_LBUTTON\nkey = VK_RBUTTON\n";
        let program = Program::read(text);
        let inis = [Ini { loaded: r"Mods\One\Part.ini", path: "Part.ini", program: &program }];
        let of = |chord: Key| pressed(&inis, chord).into_iter().map(|(_, key, back)| (key, back)).collect::<Vec<_>>();
        let one = |ctrl: bool, alt: bool, shift: bool| of(Key { vk: 0x31, ctrl, alt, shift });
        assert_eq!(one(true, true, false), [(1, false), (3, false), (4, true)]);
        assert_eq!((one(true, false, false), one(false, false, false)), (vec![(0, false)], vec![(2, false)]));
        assert_eq!((one(true, false, true), one(true, true, true)), (Vec::new(), Vec::new()));
        assert_eq!(of(Key::bare(named("LBUTTON").unwrap())), [(6, false), (7, false)]);
    }
}

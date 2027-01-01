// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The order one frame enters the sections of the programs run together in.

use xxmi_program::Program;
use xxmi_syntax::SectionKind;

use super::Host;

/// The sections one frame enters, each with whether it is certainly drawn.
///
/// Geometry, then the textures bound to it, then what watches for something
/// else: a texture override runs in the draw its geometry already made, so
/// `$object_detected` is set by the time `if $object_detected / this = …` asks.
/// Reversed within each, which is all the order the game leaves open. A section of a shader the game draws with once the
/// scene is lit comes after all of them, whatever it draws.
pub fn order(programs: &[&Program], hosts: &[&dyn Host], reversed: bool) -> Vec<(usize, usize, bool)> {
    let mut classes: [Vec<(usize, usize, bool)>; 4] = Default::default();
    for (p, (program, host)) in programs.iter().zip(hosts).enumerate() {
        for (at, section) in program.overrides() {
            let after = section.kind == SectionKind::ShaderOverride && section.hash().is_some_and(|hash| host.framework().scene_at(hash).is_some());
            let class = match host.drawn(&section.name, section.shows) {
                Some(false) => continue,
                Some(true) if after => 3,
                Some(true) if section.geometry || (section.raises() && host.raises_first()) => 0,
                Some(true) => 1,
                None => 2,
            };
            classes[class].push((p, at, class != 2));
        }
    }
    if reversed {
        classes.iter_mut().for_each(|c| c.reverse());
    }
    let present = programs.iter().enumerate().filter_map(|(p, program)| program.section("present").map(|at| (p, at, true)));
    classes.into_iter().flatten().chain(present).collect()
}

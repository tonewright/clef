// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_frameworks::WWMI;
use xxmi_syntax::link::{Beside, File, LoadSet};
use xxmi_syntax::{Document, Names, Origin, Referent, Variable};

fn reading<R>(ask: impl FnOnce(&Beside) -> R) -> R {
    let set = LoadSet::new(vec![File { path: String::from(r"Mods\A\mod.ini"), document: Document::parse(b"", Origin::Included), origin: Origin::Included }]);
    let registries = [(WWMI.names)()];
    ask(&Beside { own: set.resolver(0), registries: &registries })
}

#[test]
fn wwmi_registers_its_cores_names_and_rabbitfxs_and_nothing_of_modmanageragl() {
    reading(|names| {
        assert_eq!(names.variable(br"$\WWMIv1\vg_offset"), Variable::Free);
        assert_eq!(names.variable(br"$\WWMIv1\blend_remap_bone_count"), Variable::Free);
        assert_eq!(names.variable(br"$\RabbitFX\isLightmap"), Variable::Free);
        assert!(names.section(Referent::CommandList, br"CommandList\WWMIv1\SetShapeKey"));
        assert!(names.section(Referent::Resource, br"Resource\RabbitFX\Diffuse"));
        assert!(names.section(Referent::CommandList, b"BuiltInCommandListUnbindAllRenderTargets"));
        assert_eq!(names.variable(br"$\modmanageragl\group_9\active_slot"), Variable::Missing);
    });
}

#[test]
fn a_name_the_framework_does_not_declare_is_missing() {
    reading(|names| assert_eq!(names.variable(br"$\WWMIv1\not_a_global"), Variable::Missing));
}

#[test]
fn the_registry_is_built_once() {
    assert!(std::ptr::eq((WWMI.names)(), (WWMI.names)()));
}

#[test]
fn a_list_that_cuts_sets_the_role_it_cuts_by() {
    for (word, framework) in xxmi_frameworks::NAMED {
        for list in framework.libraries.iter().flat_map(|library| library.lists) {
            if let xxmi_framework_table::Does::Cuts(role) = list.does {
                assert!(list.sets.contains(&role), "{word}: {} cuts by {}", list.name, role.word());
            }
        }
    }
}

// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a way to a draw binds through each picture filter: the latest bind of each since the snapshot, `null` where it
//! unbinds.

use xxmi_eval::{Binding, Run};
use xxmi_program::PictureFilter;

pub(super) type Pictures = Vec<(PictureFilter, Option<String>)>;

pub(super) fn worn(run: &Run, pictures: &[Option<&PictureFilter>]) -> Pictures {
    let mut out: Pictures = run
        .bound
        .iter()
        .filter_map(|(slot, held)| {
            let filter = pictures.get(*slot as usize).copied().flatten()?;
            match held {
                Binding::Resource(name) => Some((filter.clone(), Some(name.to_string()))),
                Binding::Null => Some((filter.clone(), Some(String::from(super::super::texture::NULL)))),
                Binding::Unknown => Some((filter.clone(), None)),
                Binding::Game | Binding::Saved(..) | Binding::Kept(..) | Binding::Merged { .. } => None,
            }
        })
        .collect();
    out.sort_by(|a, b| a.0.section.cmp(&b.0.section));
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::fixture::draws_of;

    const INI: &str = "[Constants]\nglobal persist $skin = 0\n[KeySkin]\nkey = VK_F1\ntype = cycle\n$skin = 0,1\n\
        [TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nps-t0 = ResourceOwn\n\
        if $skin == 1\n    ps-t[FilterLight] = ref ResourceLight\nendif\ndrawindexed = 3, 100, 0\nrun = RestoreInitialTextures\ndrawindexed = 3, 103, 0\n\
        [FilterLight]\nmatch_dhash = 8cb4796369a42c84\n[ResourceOwn]\nfilename = own.dds\n[ResourceLight]\nfilename = light.dds\n";

    #[test]
    fn a_draw_wears_what_each_picture_filter_last_bound_on_the_ways_that_bound_it_and_none_after_a_restore() {
        let calls = &draws_of(&[INI])[0].calls;
        let pictured = |call: usize, skin: i32| -> Vec<(String, Option<u64>, Option<String>)> {
            let at = BTreeMap::from([(String::from("skin"), skin)]);
            let ways = calls[call].bound.iter().flatten().filter(|b| b.condition.holds(&at));
            ways.flat_map(|b| &b.pictures).map(|(filter, held)| (filter.section.clone(), filter.dhash, held.clone())).collect()
        };
        assert_eq!((pictured(0, 0), pictured(0, 1)), (vec![], vec![(String::from("filterlight"), Some(0x8cb4_7963_69a4_2c84), Some(String::from("resourcelight")))]));
        assert_eq!(pictured(1, 1), vec![]);
    }

    #[test]
    fn an_ini_keeps_the_file_of_each_resource_it_can_bind_and_a_picture_is_one_of_an_image() {
        let ini = INI.replace("drawindexed = 3, 100, 0\n", "ps-t[FilterMask] = ref ResourceMask\ndrawindexed = 3, 100, 0\n") + "[FilterMask]\nmatch_dhash = 0000000000000001\n[ResourceMask]\nfilename = mask.buf\n";
        let resources = &draws_of(&[&ini])[0].resources;
        let picture = |name: &str| crate::Draws::picture(resources, name).cloned();
        assert_eq!((resources.get("resourcemask").cloned(), picture("resourcemask"), picture("resourcelight")), (Some(String::from("mask.buf")), None, Some(String::from("light.dds"))));
    }
}

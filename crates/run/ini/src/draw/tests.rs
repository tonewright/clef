// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use {super::*, crate::fixture::draws};
use std::collections::BTreeMap;

mod blends;
mod branches;
mod buffers;
mod cuts;
mod declared;
mod effects;
mod flags;
mod handed;
mod library;
mod parts;

fn wrapped(component: u32, body: &str) -> String {
    let indented: String = body.lines().map(|l| format!("        {l}\n")).collect();
    format!(
        "[Constants]\n\
         global $managed_slot_id = 1\n\
         global $object_detected = 0\n\
         global $mod_enabled = 1\n\
         [TextureOverrideComponent{component}]\n\
         hash = 8d8097bc\n\
         if $managed_slot_id == $\\modmanageragl\\group_1\\active_slot\n\
         \x20   $object_detected = 1\n\
         \x20   if $mod_enabled\n\
         \x20       handling = skip\n\
         {indented}\
         \x20   endif\n\
         endif\n"
    )
}

pub(super) fn state(pairs: &[(&str, i32)]) -> BTreeMap<String, i32> {
    pairs.iter().map(|(k, v)| ((*k).into(), *v)).collect()
}

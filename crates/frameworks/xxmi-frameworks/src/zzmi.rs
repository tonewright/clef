// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::OnceLock;

use xxmi_framework_table::Framework;
use xxmi_syntax::link::{Registry, BUILT_IN, MAIN};

use crate::build::{registry, Ini};
use crate::{rabbitfx, slotfix};

mod names;

/// ZZMI, the framework Zenless Zone Zero's mods are written for: no flags an exporter writes into a mod, no compute pass
/// a mod binds tables to, and SlotFix and RabbitFX as its libraries. RabbitFX's registers are Wuthering Waves': what
/// the game reads at them is not known here, so a ZZMI mod's `run` of its lists binds roles and no register.
pub static ZZMI: Framework = Framework {
    names,
    filters: None,
    namespaces: &["zzmiv1", r"shaderfixes\help.ini"],
    flags: &[],
    enabled: None,
    constants: &[],
    drives: &[],
    importers: &[],
    merger: None,
    remapper: None,
    libraries: &[slotfix::LIBRARY, rabbitfx::WITHOUT_REGISTERS],
    composites: &[],
    dresses: true,
    pixel_registers: None,
    after_scene: &[],
};

const INIS: [Ini; 5] = [
    Ini { path: MAIN, text: "", main: true },
    Ini { path: "", text: BUILT_IN, main: true },
    Ini { path: r"Core\ZZMI\main.ini", text: names::MAIN, main: false },
    Ini { path: r"Core\ZZMI\help.ini", text: crate::help::HELP, main: false },
    Ini { path: r"Core\ZZMI\Libraries\SlotFix\Resources\Resources.ini", text: names::SLOTFIX, main: false },
];

fn names() -> &'static Registry {
    static NAMES: OnceLock<Registry> = OnceLock::new();
    NAMES.get_or_init(|| registry(&[&INIS, &rabbitfx::INIS]))
}

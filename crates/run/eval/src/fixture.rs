// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What tests here and in the crates that run what this one reads run under.

pub use xxmi_framework_table::fixture::LOADER;

/// An ult ring's ini: a flag its own override sets while it draws and `[Present]` clears.
pub const RING: &str = r"
namespace = ring
[Constants]
global $object_detected = 0
global persist $ultactive = 0
global $glow = 0

[Present]
post $object_detected = 0
if $object_detected == 0
    $ultactive = 0
else
    $ultactive = 1
endif
if $ultactive == 1
    $glow = 1
else
    $glow = 0
endif

[TextureOverrideRing]
hash = 703ef664
match_first_index = 0
match_index_count = 3
$object_detected = 1
drawindexed = 3, 0, 0
";

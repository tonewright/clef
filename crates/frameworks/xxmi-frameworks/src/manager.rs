// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_framework_table::{Library, Slot};

// Its names are registered by nothing: a loader refuses a line reading its slots where the manager is not installed,
// and a real library draws the same unregistered.
pub(crate) const LIBRARY: Library = Library {
    namespace: "modmanageragl",
    slot: Some(Slot { declared: "managed_slot_id", active: "active_slot" }),
    spellings: &[],
    lists: &[],
};

// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_facts::Facts;
use super::Program;

impl Program {
    /// Whether `other` is this ini read beside the same names, whatever the game binds in its parts.
    pub fn says_as(&self, other: &Program) -> bool {
        let Program { sections, zero, written_past_constants, persist, globals, keys, namespace, declared, nodes, index, elsewhere, tags, unreached, seen: _, layouts, pictures, fed, checks } = self;
        let named = namespace == &other.namespace && declared == &other.declared && index == &other.index && elsewhere == &other.elsewhere;
        let held = zero == &other.zero && written_past_constants == &other.written_past_constants && persist == &other.persist && globals == &other.globals;
        let run = keys == &other.keys && nodes == &other.nodes && sections == &other.sections && unreached == &other.unreached && checks == &other.checks;
        named && held && run && tags == &other.tags && layouts == &other.layouts && pictures == &other.pictures && fed == &other.fed
    }

    /// What the game binds in the parts it is read in ([`Program::seeing`]).
    pub fn seen(&self) -> &Facts {
        &self.seen
    }
}

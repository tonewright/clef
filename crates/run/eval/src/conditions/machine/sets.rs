// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;

use xxmi_program::Program;
use xxmi_logic::symbolic::num;
use xxmi_host::Host;
use xxmi_bound::NULL;
use super::Machine;

pub(super) type Sets = FxMap<usize, Vec<(usize, Fill)>>;

#[derive(Debug, Clone, Copy)]
pub(super) enum Fill {
    From(usize),
    Null,
}

impl Fill {
    fn resource(self) -> Option<usize> {
        match self {
            Fill::From(at) => Some(at),
            Fill::Null => None,
        }
    }
}

pub(super) type HeldAt = FxMap<usize, Vec<usize>>;
pub(super) type Held = Vec<(String, usize)>;

pub(super) fn sets(program: &Program, host: &dyn Host, (names, applied): (&[&str], &[xxmi_program::Applied<'_>]), slots: usize) -> (Sets, Held) {
    let (mut sets, mut held): (Sets, Held) = Default::default();
    for (&id, target) in &program.elsewhere {
        let Some((namespace, roles)) = host.framework().sets(target) else { continue };
        let (at, ends) = (host.framework().sets_at(target), host.framework().ends(target));
        let mut copies: Vec<(usize, Fill)> = Vec::new();
        for applied in applied.iter().filter(|a| a.namespace == namespace) {
            let Some(n) = host.framework().role_of(applied.namespace, applied.spelled).and_then(|role| roles.iter().position(|r| *r == role)) else { continue };
            let slot = slots + applied.slot;
            copies.push((slot, if ends { Fill::Null } else { Fill::From(slots + applied.resource) }));
            let Some(register) = at.get(n).map(|register| format!("ps-t{register}")).filter(|_| !ends) else { continue };
            held.push((register, slot));
        }
        if ends {
            let registers = at.iter().map(|register| format!("ps-t{register}")).filter_map(|wanted| names.iter().position(|name| *name == wanted));
            copies.extend(registers.map(|bound| (slots + bound, Fill::Null)));
        }
        if !copies.is_empty() {
            sets.insert(id, copies);
        }
    }
    (sets, held)
}

pub(super) fn held_at(held: Held, bindings: &[&str], slots: usize) -> HeldAt {
    let mut out = HeldAt::default();
    for (register, role) in held {
        let Some(bound) = bindings.iter().position(|name| *name == register) else { continue };
        let at = out.entry(slots + bound).or_default();
        if !at.contains(&role) {
            at.push(role);
        }
    }
    out
}

impl Machine<'_> {
    pub(super) fn copy_sets(&mut self, id: usize) {
        let Some(copies) = self.sets_here().get(&id).cloned() else { return };
        // The library's own list clears what it set once bound, so nothing an earlier section or frame set
        // reaches this entry, the journal being this entry's writes, and a list run again binds null for what nobody set
        // since: a mask set for the runs between two `Run`s cuts none after the second.
        let set: Vec<(usize, Fill)> = copies.into_iter().filter(|(_, fill)| fill.resource().is_none_or(|r| self.journal.iter().any(|(w, _)| *w as usize == r))).collect();
        for (slot, fill) in set {
            let value = fill.resource().map_or(num(NULL), |resource| self.resolved(resource as u32, &self.values[resource]));
            self.assign(slot, Some(value));
            if let Some(resource) = fill.resource() {
                self.assign(resource, Some(num(NULL)));
            }
        }
    }
}

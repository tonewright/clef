// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The registers bound since the pass run before, on the way the model walks: what a run of a pass is told it binds.

#[derive(Default)]
/// The slots bound since the last pass, kept apart by the arms of a branch.
pub struct Window {
    slots: Vec<usize>,
    marked: Vec<bool>,
    arms: Vec<Arm>,
    spill: Vec<usize>,
    spare: Vec<Vec<usize>>,
}

struct Arm {
    len: usize,
    saved: Option<Vec<usize>>,
    spilled: usize,
    kept: bool,
}

impl Window {
    /// Says `slot` was bound.
    pub fn bind(&mut self, slot: usize) {
        if slot >= self.marked.len() {
            self.marked.resize(slot + 1, false);
        }
        if !self.marked[slot] {
            self.marked[slot] = true;
            self.slots.push(slot);
        }
    }

    /// The slots bound since the last pass.
    pub fn bound(&self) -> &[usize] {
        &self.slots
    }

    /// Whether `slot` was bound since the last pass.
    pub fn holds(&self, slot: usize) -> bool {
        self.marked.get(slot).copied().unwrap_or(false)
    }

    /// A pass ran: what is bound after it is the next one's.
    pub fn end(&mut self) {
        for arm in self.arms.iter_mut().filter(|arm| arm.saved.is_none()) {
            let mut saved = self.spare.pop().unwrap_or_default();
            saved.extend_from_slice(&self.slots[..arm.len]);
            arm.saved = Some(saved);
        }
        self.slots.iter().for_each(|&slot| self.marked[slot] = false);
        self.slots.clear();
    }

    /// Enters the first arm of a branch.
    pub fn split(&mut self) {
        self.arms.push(Arm { len: self.slots.len(), saved: None, spilled: self.spill.len(), kept: false });
    }

    /// Leaves an arm for the next, which starts from what the first did.
    pub fn next_arm(&mut self) {
        let Some(arm) = self.arms.last_mut() else { return };
        let from = match &arm.saved {
            None => arm.len,
            Some(_) => 0,
        };
        self.spill.extend_from_slice(&self.slots[from..]);
        self.slots[from..].iter().for_each(|&slot| self.marked[slot] = false);
        self.slots.truncate(from);
        arm.kept = arm.saved.is_none();
        if let Some(mut window) = arm.saved.take() {
            window.iter().for_each(|&slot| self.marked[slot] = true);
            self.slots.extend_from_slice(&window);
            window.clear();
            self.spare.push(window);
        }
    }

    /// Leaves the last arm: what any arm bound was bound.
    pub fn join(&mut self) {
        let Some(arm) = self.arms.pop() else { return };
        if let Some(mut window) = arm.saved {
            if arm.kept {
                window.iter().for_each(|&slot| self.bind(slot));
            }
            window.clear();
            self.spare.push(window);
        }
        for at in arm.spilled..self.spill.len() {
            let slot = self.spill[at];
            self.bind(slot);
        }
        self.spill.truncate(arm.spilled);
    }
}

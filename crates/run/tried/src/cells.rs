// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each variable and binding of a run holds, and, while traced, what each one touched held before it was: all a
//! section's run rests on, and all it changes.

use std::cell::{Cell, RefCell};
use std::ops::{Deref, DerefMut, Index, IndexMut};

/// What a run keeps of each variable and binding, by the cell each goes by.
pub struct Cells<T> {
    held: Vec<Option<T>>,
    traced: Option<Traced<T>>,
}

struct Traced<T> {
    seen: Vec<Cell<bool>>,
    first: RefCell<Vec<(usize, Option<T>)>>,
}

impl<T: Clone> Traced<T> {
    #[cold]
    fn touch(&self, at: usize, held: &Option<T>) {
        if !self.seen[at].replace(true) {
            self.first.borrow_mut().push((at, held.clone()));
        }
    }
}

impl<T: Clone> Cells<T> {
    /// Goes on noting the cells touched.
    pub fn trace(&mut self) {
        self.traced = Some(Traced { seen: vec![Cell::new(false); self.held.len()], first: RefCell::default() });
    }

    /// Notes them no longer.
    pub fn untrace(&mut self) {
        self.traced = None;
    }

    /// What each cell touched since the last told of holds now.
    pub fn so_far(&self) -> Vec<(usize, Option<T>)> {
        self.traced.iter().flat_map(|traced| traced.first.borrow().iter().map(|&(at, _)| (at, self.held[at].clone())).collect::<Vec<_>>()).collect()
    }

    /// Each cell touched since the last told of, and what it held then.
    pub fn touched(&mut self) -> Vec<(usize, Option<T>)> {
        let Some(traced) = &self.traced else { return Vec::new() };
        let first = traced.first.take();
        first.iter().for_each(|&(at, _)| traced.seen[at].set(false));
        first
    }
}

impl<T> From<Vec<Option<T>>> for Cells<T> {
    fn from(held: Vec<Option<T>>) -> Self {
        Self { held, traced: None }
    }
}

impl<T: Clone> Index<usize> for Cells<T> {
    type Output = Option<T>;

    #[inline]
    fn index(&self, at: usize) -> &Option<T> {
        let held = &self.held[at];
        if let Some(traced) = &self.traced {
            traced.touch(at, held);
        }
        held
    }
}

impl<T: Clone> IndexMut<usize> for Cells<T> {
    #[inline]
    fn index_mut(&mut self, at: usize) -> &mut Option<T> {
        if let Some(traced) = &self.traced {
            traced.touch(at, &self.held[at]);
        }
        &mut self.held[at]
    }
}

// Past the trace: what a whole look at the cells is for, a frame kept or compared, is no line's reading.
impl<T> Deref for Cells<T> {
    type Target = Vec<Option<T>>;

    fn deref(&self) -> &Self::Target {
        &self.held
    }
}

impl<T> DerefMut for Cells<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.held
    }
}

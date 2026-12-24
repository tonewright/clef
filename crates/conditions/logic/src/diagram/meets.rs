// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::build::zip;
use super::ops::{first, parted, Seen};
use super::{Diagram, Src, View};

impl Diagram<bool> {
    /// Whether this and `other` hold together at some state, found without making the diagram of both.
    pub fn meets(&self, other: &Self) -> bool {
        struct Run<'a> {
            a: Src<'a, bool>,
            b: Src<'a, bool>,
            apart: Seen,
        }
        impl Run<'_> {
            fn go(&mut self, i: u32, j: u32) -> bool {
                match (self.a.node(i), self.b.node(j)) {
                    (View::Leaf(false), _) | (_, View::Leaf(false)) => return false,
                    (View::Leaf(true), _) | (_, View::Leaf(true)) => return true,
                    _ => {}
                }
                if self.apart.holds(i, j) {
                    return false;
                }
                let Some(on) = first(self.a.var(i), self.b.var(j)) else { unreachable!() };
                let own = ([i], [j]);
                let (ca, ka) = parted(self.a, i, on).unwrap_or((&[], &own.0));
                let (cb, kb) = parted(self.b, j, on).unwrap_or((&[], &own.1));
                let met = zip(ca, cb).1.into_iter().any(|(x, y)| self.go(ka[x], kb[y]));
                if !met {
                    self.apart.add(i, j);
                }
                met
            }
        }
        Run { a: self.src(), b: other.src(), apart: Seen::taken() }.go(self.root(), other.root())
    }
}

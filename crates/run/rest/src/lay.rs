// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use std::ops::Range;

/// The bytes of a position: three floats.
pub const POSITION: usize = 12;

const TEXEL: usize = 16;

/// Which vertices a pass lays from a table, and where the table holds each one's position.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Places {
    /// `rows` rows of `step` float4 texels from texel `first`, a row's position in its first texel. The texel's `w` is
    /// its vertex; where `ids` is given it is how many vertices the position is of, their numbers four a texel from the
    /// row's texel `ids` on.
    Rows { first: u32, rows: u32, step: u32, ids: Option<u32> },
    /// Ranges of vertices, `[first, count]` each, at the positions a table of one a vertex holds for them.
    Spans(Vec<[u32; 2]>),
}

/// Positions by vertex, zeros at a vertex nothing gave one, and which vertices have one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Positions {
    pub bytes: Vec<u8>,
    pub given: Vec<bool>,
}

impl Positions {
    /// A file's positions, one a vertex.
    pub fn whole(bytes: Vec<u8>) -> Positions {
        let given = vec![true; bytes.len() / POSITION];
        Positions { bytes, given }
    }

    fn put(&mut self, vertex: u32, vertices: u32, position: &[u8]) {
        if vertex >= vertices {
            return;
        }
        let at = within(vertex as usize, POSITION);
        if self.given.len() <= vertex as usize {
            self.bytes.resize(at.end, 0);
            self.given.resize(vertex as usize + 1, false);
        }
        self.bytes[at].copy_from_slice(position);
        self.given[vertex as usize] = true;
    }
}

/// `places` laid from `table` into `out`, grown to the last vertex laid; a vertex at or past `vertices`, and a row or a
/// position past the table's end, is left out, as the GPU leaves it, and so is a vertex listed past its row's end.
pub fn lay(places: &Places, table: &[u8], vertices: u32, out: &mut Positions) {
    match places {
        Places::Rows { first, rows, step, ids } => {
            for row in 0..*rows as usize {
                let at = *first as usize + row * *step as usize;
                let Some((position, last)) = texel(table, at).and_then(|texel| texel.split_at_checked(POSITION)) else { break };
                let last = number(last);
                match ids {
                    None => out.put(last, vertices, position),
                    Some(ids) => {
                        for n in 0..(last as usize).min(listed(*step, *ids) as usize) {
                            let Some(id) = texel(table, at + *ids as usize + n / 4).and_then(|ids| ids.get(within(n % 4, 4))) else { break };
                            out.put(number(id), vertices, position);
                        }
                    }
                }
            }
        }
        Places::Spans(spans) => {
            for vertex in spans.iter().flat_map(|&[first, count]| first..first.saturating_add(count)) {
                let Some(position) = table.get(within(vertex as usize, POSITION)) else { break };
                out.put(vertex, vertices, position);
            }
        }
    }
}

/// How many vertices a row of `step` texels has room to list from its texel `ids` on.
pub fn listed(step: u32, ids: u32) -> u32 {
    4 * step.saturating_sub(ids)
}

fn within(at: usize, width: usize) -> Range<usize> {
    at * width..(at + 1) * width
}

fn texel(table: &[u8], at: usize) -> Option<&[u8]> {
    table.get(within(at, TEXEL))
}

fn number(float: &[u8]) -> u32 {
    float.try_into().map_or(0, |bytes| f32::from_le_bytes(bytes) as u32)
}

#[cfg(test)]
#[path = "lay_tests.rs"]
mod tests;

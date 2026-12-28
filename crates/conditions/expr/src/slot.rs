// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pipeline slot's name as the loader reads it (LOADER §6.5): what the slot holds, of which shader stage, at which
//! number, within the loader's ranges.

use serde::{Deserialize, Serialize};

use crate::scan::is_space;

/// A shader stage, by the letter its slots' names open with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stage {
    Vertex,
    Hull,
    Domain,
    Geometry,
    Pixel,
    Compute,
}

impl Stage {
    /// Every stage, in the order a draw runs them, and the compute stage.
    pub const EVERY: [Stage; 6] = [Stage::Vertex, Stage::Hull, Stage::Domain, Stage::Geometry, Stage::Pixel, Stage::Compute];

    /// The key a custom shader names this stage's file by: `vs`, `gs`.
    pub fn key(self) -> &'static str {
        ["vs", "hs", "ds", "gs", "ps", "cs"][self as usize]
    }

    /// The stage's name in a sentence: `geometry`.
    pub fn word(self) -> &'static str {
        ["vertex", "hull", "domain", "geometry", "pixel", "compute"][self as usize]
    }

    /// The stage a custom shader's key names a file for, in any case: `GS` is the geometry stage.
    pub fn keyed(key: &str) -> Option<Stage> {
        Self::EVERY.into_iter().find(|stage| key.trim().eq_ignore_ascii_case(stage.key()))
    }
}

/// The number of the slot `name` names where a pass doing `work` writes it: `cs-u3` is a dispatch's 3; `None` for any
/// other slot.
pub fn written(name: &str, work: Work) -> Option<u32> {
    match slot(name)? {
        (register, Some(at)) if register.written_by(work) => Some(at),
        _ => None,
    }
}

/// What a pass does: draws or dispatches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Work {
    Draw,
    Dispatch,
}

/// What a pipeline slot holds: `ib`, `od`, `vbN`, a stage's `t`, `u` and `cb` slots, `oN` and `soN`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Register {
    Index,
    Depth,
    Vertex,
    Texture(Stage),
    Unordered(Stage),
    Constants(Stage),
    Output,
    StreamOut,
}

impl Register {
    /// Whether a draw or a dispatch writes what this slot is bound to: an output, an unordered view, depth or stream-out.
    pub fn writes(self) -> bool {
        matches!(self, Self::Output | Self::Unordered(_) | Self::Depth | Self::StreamOut)
    }

    /// Whether a pass doing `work` writes what this slot is bound to: a dispatch its compute stage's unordered views; a
    /// draw its outputs, depth, stream-out and every other stage's unordered views.
    pub fn written_by(self, work: Work) -> bool {
        match self {
            Self::Unordered(stage) => (stage == Stage::Compute) == (work == Work::Dispatch),
            _ => work == Work::Draw && self.writes(),
        }
    }

    /// The shader stage whose views or constants this slot binds: `cs-u3` the compute stage's; `None` for `vb`, `o`.
    pub fn stage(self) -> Option<Stage> {
        match self {
            Self::Texture(stage) | Self::Unordered(stage) | Self::Constants(stage) => Some(stage),
            _ => None,
        }
    }

    /// The slot's name before its number, lowercased: `ps-t`, `vb`; the whole name of `ib` and `od`.
    pub fn prefix(self) -> &'static str {
        const TEXTURE: [&str; 6] = ["vs-t", "hs-t", "ds-t", "gs-t", "ps-t", "cs-t"];
        const UNORDERED: [&str; 6] = ["vs-u", "hs-u", "ds-u", "gs-u", "ps-u", "cs-u"];
        const CONSTANTS: [&str; 6] = ["vs-cb", "hs-cb", "ds-cb", "gs-cb", "ps-cb", "cs-cb"];
        match self {
            Self::Index => "ib",
            Self::Depth => "od",
            Self::Vertex => "vb",
            Self::Texture(stage) => TEXTURE[stage as usize],
            Self::Unordered(stage) => UNORDERED[stage as usize],
            Self::Constants(stage) => CONSTANTS[stage as usize],
            Self::Output => "o",
            Self::StreamOut => "so",
        }
    }

    /// The slot's name at `number`, lowercased as one spelling of it: `ps-t3`, `vb0`, `ib`.
    pub fn name(self, number: u32) -> String {
        match self {
            Self::Index | Self::Depth => self.prefix().to_string(),
            _ => format!("{}{number}", self.prefix()),
        }
    }

    /// Whether `text` is already [`Self::name`] at `number`, asked without building the name.
    pub fn spells(self, number: u32, text: &str) -> bool {
        let Some(rest) = text.strip_prefix(self.prefix()) else { return false };
        match self {
            Self::Index | Self::Depth => rest.is_empty(),
            _ => {
                rest.len() == number.checked_ilog10().map_or(1, |log| log as usize + 1)
                    && rest.bytes().all(|b| b.is_ascii_digit())
                    && rest.parse() == Ok(number)
            }
        }
    }
}

/// The slot `text` names as the loader reads it (`ps-t3`, `PS-T 3`, `ps-t[3]`, `ib`, `od`, never `this`): what it
/// holds and its number within the loader's range, `None` where brackets hold anything else.
pub fn slot(text: &str) -> Option<(Register, Option<u32>)> {
    let (held, number, staged) = read(text.trim().as_bytes())?;
    staged.then_some((held, number))
}

/// The texture register the loader binds its parameters at in every stage.
pub const PARAMS_SLOT: u32 = 120;

/// Whether `name` is where the loader binds its parameters itself: [`PARAMS_SLOT`] of any stage's textures.
pub fn params_slot(name: &str) -> bool {
    matches!(slot(name), Some((Register::Texture(_), Some(PARAMS_SLOT))))
}

/// The pixel-stage texture register `name` names (`ps-t3`), where it names one by its number.
pub fn pixel_texture(name: &str) -> Option<u32> {
    match slot(name)? {
        (Register::Texture(Stage::Pixel), at) => at,
        _ => None,
    }
}

pub(crate) fn read(bytes: &[u8]) -> Option<(Register, Option<u32>, bool)> {
    if !matches!(bytes.first().map(u8::to_ascii_lowercase), Some(b'i' | b'o' | b'v' | b'h' | b'd' | b'g' | b'p' | b'c' | b's')) {
        return None;
    }
    if bytes.eq_ignore_ascii_case(b"ib") {
        return Some((Register::Index, Some(0), true));
    }
    if bytes.eq_ignore_ascii_case(b"od") {
        return Some((Register::Depth, Some(0), true));
    }
    let (slots, number) = match bracketed(bytes) {
        Some((slots, inner)) => {
            if inner.contains(&b':') && !slots.ranges {
                return None;
            }
            let whole = std::str::from_utf8(inner).ok().and_then(|inner| inner.trim().parse::<u32>().ok());
            let count = slots.count;
            (slots, whole.filter(|at| *at < count))
        }
        None => numbered(bytes).map(|(slots, at)| (slots, Some(at)))?,
    };
    Some((slots.held, number, slots.staged))
}

pub(crate) fn bracketed(bytes: &[u8]) -> Option<(Slots, &[u8])> {
    let open = bytes.iter().position(|&b| b == b'[').filter(|_| bytes.ends_with(b"]"))?;
    let mut buffer = [0u8; WORD];
    let slots = lowered(&bytes[..open], &mut buffer).and_then(slots_named)?;
    Some((slots, &bytes[open + 1..bytes.len() - 1]))
}

pub(crate) fn stage(letter: u8) -> Option<Stage> {
    match letter.to_ascii_lowercase() {
        b'v' => Some(Stage::Vertex),
        b'h' => Some(Stage::Hull),
        b'd' => Some(Stage::Domain),
        b'g' => Some(Stage::Geometry),
        b'p' => Some(Stage::Pixel),
        b'c' => Some(Stage::Compute),
        _ => None,
    }
}

pub(crate) fn scan_unsigned(bytes: &[u8]) -> Option<(usize, u32)> {
    let mut at = bytes.iter().take_while(|b| is_space(**b)).count();
    let negative = bytes.get(at) == Some(&b'-');
    at += matches!(bytes.get(at), Some(b'+' | b'-')) as usize;
    let count = bytes[at.min(bytes.len())..].iter().take_while(|b| b.is_ascii_digit()).count();
    if count == 0 {
        return None;
    }
    let value = bytes[at..at + count].iter().fold(0u32, |acc, b| acc.wrapping_mul(10).wrapping_add(u32::from(b - b'0')));
    Some((at + count, if negative { value.wrapping_neg() } else { value }))
}

/// A slot's number: the rest of its name after its letters, read whole as `%u` reads it.
pub fn slot_number(rest: &[u8]) -> Option<u32> {
    scan_unsigned(rest).filter(|(len, _)| *len == rest.len()).map(|(_, number)| number)
}

// Room for the longest word a name is held against, `thread_group_count_x` of twenty: a longer name is none of them.
pub(crate) const WORD: usize = 24;

pub(crate) fn lowered<'b>(bytes: &[u8], buffer: &'b mut [u8; WORD]) -> Option<&'b [u8]> {
    let lower = buffer.get_mut(..bytes.len())?;
    lower.copy_from_slice(bytes);
    lower.make_ascii_lowercase();
    Some(lower)
}

pub(crate) struct Slots {
    pub held: Register,
    pub count: u32,
    pub ranges: bool,
    pub staged: bool,
}

// How many slots of each kind D3D11 has, which the loader holds a number to.
pub(crate) fn slots_named(name: &[u8]) -> Option<Slots> {
    let plain = |held, count| Some(Slots { held, count, ranges: false, staged: true });
    match name {
        b"vb" => plain(Register::Vertex, 32),
        b"o" => plain(Register::Output, 8),
        b"so" => plain(Register::StreamOut, 4),
        [letter, b's', b'-', rest @ ..] => {
            let stage = stage(*letter)?;
            let (held, count, staged) = match rest {
                b"t" => (Register::Texture(stage), 128, true),
                b"u" => (Register::Unordered(stage), 64, matches!(stage, Stage::Pixel | Stage::Compute)),
                b"cb" => (Register::Constants(stage), 14, true),
                _ => return None,
            };
            Some(Slots { held, count, ranges: true, staged })
        }
        _ => None,
    }
}

pub(crate) fn numbered(bytes: &[u8]) -> Option<(Slots, u32)> {
    let mut head = [0u8; 5];
    let known = bytes.len().min(5);
    head[..known].copy_from_slice(&bytes[..known]);
    head.make_ascii_lowercase();
    [5, 4, 2, 1].into_iter().filter(|len| *len <= known).find_map(|len| {
        let slots = slots_named(&head[..len])?;
        let at = slot_number(&bytes[len..]).filter(|at| *at < slots.count)?;
        Some((slots, at))
    })
}

#[cfg(test)]
mod tests {
    use super::{slot, Register, Stage};

    #[test]
    fn a_slot_is_read_within_the_loaders_ranges() {
        assert_eq!(slot("ps-t127"), Some((Register::Texture(Stage::Pixel), Some(127))));
        assert_eq!(slot("ps-t128"), None);
        assert_eq!(slot("vb31"), Some((Register::Vertex, Some(31))));
        assert_eq!(slot("vb32"), None);
        assert_eq!(slot("cs-u63"), Some((Register::Unordered(Stage::Compute), Some(63))));
        assert_eq!(slot("cs-u64"), None);
        assert_eq!(slot("ps-cb13"), Some((Register::Constants(Stage::Pixel), Some(13))));
        assert_eq!(slot("ps-cb14"), None);
        assert_eq!(slot("so3"), Some((Register::StreamOut, Some(3))));
        assert_eq!(slot("o8"), None);
    }

    #[test]
    fn only_an_output_an_unordered_view_depth_and_stream_out_are_written() {
        let writes = |name: &str| slot(name).is_some_and(|(register, _)| register.writes());
        assert_eq!(["o0", "ps-u1", "od", "so0", "ps-t0", "vb0", "ib", "ps-cb0"].map(writes), [true, true, true, true, false, false, false, false]);
    }

    #[test]
    fn a_stage_s_views_and_constants_are_that_stage_s_and_the_rest_no_stage_s() {
        let stage = |name: &str| slot(name).and_then(|(register, _)| register.stage());
        assert_eq!(["cs-t1", "cs-u0", "cs-cb2", "ps-t0", "o0", "vb0", "od"].map(stage), [Some(Stage::Compute), Some(Stage::Compute), Some(Stage::Compute), Some(Stage::Pixel), None, None, None]);
    }

    #[test]
    fn a_slot_is_read_as_scanf_reads_its_number() {
        assert_eq!(slot(" PS-T 3 "), Some((Register::Texture(Stage::Pixel), Some(3))));
        assert_eq!(slot("o+1"), Some((Register::Output, Some(1))));
        assert_eq!(slot("ps-t3x"), None);
        assert_eq!(slot("ps-tx"), None);
    }

    #[test]
    fn an_unordered_access_view_belongs_to_pixel_and_compute_shaders_only() {
        assert_eq!(slot("vs-u0"), None);
        assert_eq!(slot("vs-u[0]"), None);
    }

    #[test]
    fn brackets_give_a_whole_number_or_leave_it_to_an_expression() {
        assert_eq!(slot("PS-T[ 3 ]"), Some((Register::Texture(Stage::Pixel), Some(3))));
        assert_eq!(slot("ps-t[128]"), Some((Register::Texture(Stage::Pixel), None)));
        assert_eq!(slot("ps-t[$x]"), Some((Register::Texture(Stage::Pixel), None)));
        assert_eq!(slot("ps-t[$a:$b]"), Some((Register::Texture(Stage::Pixel), None)));
        assert_eq!(slot("vb[0:2]"), None);
        assert_eq!(slot("PoolFoo[1]"), None);
    }

    #[test]
    fn a_slot_is_named_lowercased_and_a_name_asked_whether_it_is_that_spelling() {
        assert_eq!(Register::Texture(Stage::Pixel).name(3), "ps-t3");
        assert_eq!(Register::Constants(Stage::Compute).name(1), "cs-cb1");
        assert_eq!(Register::Index.name(0), "ib");
        assert_eq!(slot("OD"), Some((Register::Depth, Some(0))));
        assert_eq!(slot("this"), None);
        assert!(Register::Vertex.spells(10, "vb10"));
        assert!(!Register::Vertex.spells(1, "vb01"));
        assert!(!Register::Vertex.spells(1, "vb+1"));
        assert!(Register::Depth.spells(0, "od"));
    }

    #[test]
    fn a_dispatch_writes_its_compute_views_and_a_draw_its_targets_depth_and_other_stages_views() {
        let written = |name: &str| (super::written(name, super::Work::Dispatch), super::written(name, super::Work::Draw));
        assert_eq!(written("cs-u3"), (Some(3), None));
        assert_eq!(written("ps-u1"), (None, Some(1)));
        assert_eq!(written("o2"), (None, Some(2)));
        assert_eq!(written("od"), (None, Some(0)));
        assert_eq!(written("cs-t3"), (None, None));
    }
}

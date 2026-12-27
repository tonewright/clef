// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One value of an entry read as the loader reads it, for a reader that walks lines rather than command lists: a
//! `;` past a line's first character is the value's own text (LOADER §1), never a comment.

pub use crate::statement::Hands;
use crate::Span;

/// The number a `hash` setting holds, read as `%16llx` that must consume the whole value (LOADER §9): `None` is
/// the loader's "Hash parse error", and the section has no hash.
pub fn hash(value: &str) -> Option<u64> {
    let bytes = value.trim_start_matches(|c: char| c.is_ascii_whitespace()).as_bytes();
    let field = &bytes[..bytes.len().min(16)];
    let (negative, signed) = match field.first() {
        Some(b'-') => (true, &field[1..]),
        Some(b'+') => (false, &field[1..]),
        _ => (false, field),
    };
    let digits = match signed {
        [b'0', b'x' | b'X', rest @ ..] if rest.first().is_some_and(u8::is_ascii_hexdigit) => rest,
        _ => signed,
    };
    let read = digits.iter().take_while(|b| b.is_ascii_hexdigit()).count();
    if read == 0 || read != digits.len() || field.len() != bytes.len() {
        return None;
    }
    let number = digits.iter().fold(0u64, |n, b| (n << 4) | u64::from((*b as char).to_digit(16).unwrap_or(0)));
    Some(if negative { number.wrapping_neg() } else { number })
}

/// The three arguments of a `drawindexed` the loader draws (LOADER §6.3): split at every comma, exactly three, each
/// an expression; `None` for `auto` and for a value it refuses.
pub fn draw_indexed(value: &str) -> Option<[&str; 3]> {
    crate::statement::draws_indexed(value.as_bytes()).then_some(())?;
    let mut arguments = value.split(',').map(str::trim);
    Some([arguments.next()?, arguments.next()?, arguments.next()?])
}

/// The thread groups of a `dispatch` the loader runs, split as [`draw_indexed`]'s arguments are, where each is a whole
/// number; `None` for a value it refuses and for one that computes a count.
pub fn dispatch(value: &str) -> Option<[u32; 3]> {
    let mut groups = value.split(',').map(|one| one.trim().parse::<u32>().ok());
    let all = [groups.next()??, groups.next()??, groups.next()??];
    groups.next().is_none().then_some(all)
}

/// The number a draw-call match (`match_first_index`, `match_index_count` and the rest) holds a draw's to, read as `%u`:
/// what follows the digits leaves the number standing, one past 32 bits keeps the low ones, and a value with none is 0
/// (LOADER §9). `None` for one that
/// compares by another operator or names a field, which no one number says.
pub fn draw_match(value: &str) -> Option<u32> {
    let value = value.strip_prefix('=').unwrap_or(value);
    let field = |name: &str| value.trim_start_matches(' ').strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '));
    if value.starts_with(['!', '<', '>']) || ["width", "height", "depth", "array", "res_width", "res_height"].into_iter().any(field) {
        return None;
    }
    let value = value.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (minus, digits) = value.strip_prefix('-').map_or((false, value.strip_prefix('+').unwrap_or(value)), |digits| (true, digits));
    let held = digits.bytes().take_while(u8::is_ascii_digit).fold(0u64, |all, digit| all.wrapping_mul(10).wrapping_add(u64::from(digit - b'0'))) as u32;
    Some(if minus { held.wrapping_neg() } else { held })
}

/// The number a `match_priority` holds, held to 32 bits as the loader holds it; 0 for one that is no whole number.
pub fn priority(value: &str) -> i32 {
    value.trim().parse::<i64>().map_or(0, |held| held.clamp(i32::MIN.into(), i32::MAX.into()) as i32)
}

/// The hash a `[TextureOverride*]` section matches by: [`hash`]'s low 32 bits, as the loader keeps it (LOADER §9),
/// so `c62d648` is `0c62d648`.
pub fn texture_hash(value: &str) -> Option<u32> {
    hash(value).map(|hash| hash as u32)
}

/// [`texture_hash`] spelled as the host's files keep a texture's hash: eight lowercase hex digits.
pub fn texture_hash_text(value: &str) -> Option<String> {
    texture_hash(value).map(|hash| format!("{hash:08x}"))
}

/// What a copy's value names (LOADER §6.5): the first token that is a target, every section taken to exist, and
/// what the option words, skipped in any case and place, say it hands over; any other word is passed over, and a
/// comma after one leaves no copy.
pub fn copied(value: &str) -> Option<Copied<'_>> {
    let (Span { from, to }, hands) = crate::statement::copy_source(value.as_bytes())?;
    Some(Copied { source: value.get(from as usize..to as usize)?, hands })
}

/// The source of [`copied`].
pub fn copy_source(value: &str) -> Option<&str> {
    copied(value).map(|copied| copied.source)
}

/// A copy's source, and what it hands the destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Copied<'a> {
    pub source: &'a str,
    pub hands: Hands,
}

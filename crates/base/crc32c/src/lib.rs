// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! CRC-32C, by which the XXMI loader names what the game makes: taken forwards, run back, and joined from pieces.

#![allow(unsafe_code)]

// Castagnoli's polynomial with its lowest power in the highest bit, as the CRC itself is held.
const POLY: u32 = 0x82f6_3b78;

/// CRC-32C (Castagnoli) of `bytes`, continuing from `seed`, the CRC of what came before them (0 for none).
pub fn crc32c(seed: u32, bytes: &[u8]) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("sse4.2") {
        // SAFETY: the processor has just said that it has SSE4.2, all that `hardware` asks for.
        return unsafe { hardware(seed, bytes) };
    }
    software(seed, bytes)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse4.2")]
unsafe fn hardware(seed: u32, bytes: &[u8]) -> u32 {
    use std::arch::x86_64::{_mm_crc32_u64, _mm_crc32_u8};
    let mut crc = u64::from(!seed);
    let (words, rest) = bytes.as_chunks::<8>();
    for word in words {
        crc = _mm_crc32_u64(crc, u64::from_le_bytes(*word));
    }
    let mut crc = crc as u32;
    for &b in rest {
        crc = _mm_crc32_u8(crc, b);
    }
    !crc
}

fn software(seed: u32, bytes: &[u8]) -> u32 {
    let mut crc = !seed;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = times_x(crc);
        }
    }
    !crc
}

fn times_x(crc: u32) -> u32 {
    (crc >> 1) ^ (POLY & (crc & 1).wrapping_neg())
}

/// The `seed` from which [`crc32c`] of `bytes` gives `crc`: the CRC run back over them, as each step is undone exactly.
pub fn crc32c_before(crc: u32, bytes: &[u8]) -> u32 {
    let mut crc = !crc;
    for &b in bytes.iter().rev() {
        for _ in 0..8 {
            crc = before_x(crc);
        }
        crc ^= u32::from(b);
    }
    !crc
}

fn before_x(crc: u32) -> u32 {
    let low = crc >> 31;
    ((crc ^ (POLY & low.wrapping_neg())) << 1) | low
}

/// [`crc32c`] of rows of `tight` bytes from the CRCs of their pieces, row after row: each row cut into pieces of
/// `piece` bytes, its last piece the rest, each piece's CRC taken alone. None where `crcs` is not whole rows.
pub fn crc32c_of_pieces(crcs: &[u32], tight: u64, piece: u64) -> Option<u32> {
    if tight == 0 || piece == 0 {
        return None;
    }
    let per_row = tight.div_ceil(piece) as usize;
    if crcs.is_empty() || !crcs.len().is_multiple_of(per_row) {
        return None;
    }
    let (whole, last) = (shift(piece), shift(tight - (per_row as u64 - 1) * piece));
    Some(crcs.chunks(per_row).flatten().enumerate().fold(0, |run, (at, &crc)| {
        let by = if at % per_row == per_row - 1 { &last } else { &whole };
        by.apply(run) ^ crc
    }))
}

struct Shift([[u32; 256]; 4]);

impl Shift {
    fn apply(&self, crc: u32) -> u32 {
        let [a, b, c, d] = crc.to_le_bytes();
        self.0[0][a as usize] ^ self.0[1][b as usize] ^ self.0[2][c as usize] ^ self.0[3][d as usize]
    }
}

// The polynomials 1 and x, held as POLY is.
const ONE: u32 = 1 << 31;
const X: u32 = 1 << 30;

fn shift(mut n: u64) -> Shift {
    let (mut square, mut by) = (X, ONE);
    for _ in 0..3 {
        square = multiply(square, square);
    }
    while n != 0 {
        if n & 1 != 0 {
            by = multiply(square, by);
        }
        square = multiply(square, square);
        n >>= 1;
    }
    let mut table = [[0u32; 256]; 4];
    for bit in (0..32).rev() {
        table[bit / 8][1 << (bit % 8)] = by;
        by = times_x(by);
    }
    for row in &mut table {
        for v in 1..256usize {
            row[v] = row[v & (v - 1)] ^ row[v & v.wrapping_neg()];
        }
    }
    Shift(table)
}

fn multiply(a: u32, mut b: u32) -> u32 {
    let mut product = 0;
    for bit in (0..32).rev() {
        if a & (1 << bit) != 0 {
            product ^= b;
        }
        b = times_x(b);
    }
    product
}

#[cfg(test)]
mod tests;

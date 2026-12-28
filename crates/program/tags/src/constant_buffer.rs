// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crc32c::crc32c_before;

// `D3D11_BUFFER_DESC`'s six numbers as the game fills them in for a constant buffer: its length, `D3D11_USAGE_DYNAMIC`,
// `D3D11_BIND_CONSTANT_BUFFER`, `D3D11_CPU_ACCESS_WRITE` and two zeros.
const DESCRIPTION: [u32; 6] = [0, 2, 4, 0x1_0000, 0, 0];

// A constant buffer is whole registers of four floats, and D3D11 lets a shader see 4096 of them.
const REGISTER: u32 = 16;
const MOST: u32 = 4096 * REGISTER;

pub(crate) fn bytes(hash: u32) -> Option<u32> {
    let mut description = [0u8; size_of_val(&DESCRIPTION)];
    description.as_chunks_mut::<4>().0.iter_mut().zip(DESCRIPTION).for_each(|(to, field)| *to = field.to_le_bytes());
    let bytes = crc32c_before(hash, &description);
    (bytes.is_multiple_of(REGISTER) && (REGISTER..=MOST).contains(&bytes)).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::bytes;

    #[test]
    fn a_hash_gives_back_the_length_of_a_buffer_made_with_no_data_and_no_other() {
        assert_eq!([0xf02b_af77, 0x4785_ce09, 0xa394_978d, 0x358d_62cb].map(bytes), [Some(16_384), Some(2048), Some(4096), Some(1024)]);
        assert_eq!([0xd14b_ed8b, 0].map(bytes), [None; 2]);
    }
}

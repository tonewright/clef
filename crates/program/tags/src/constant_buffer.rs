// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crc32c::crc32c_before;

const DYNAMIC: u32 = 2;
const CONSTANT_BUFFER: u32 = 4;
const CPU_WRITE: u32 = 0x1_0000;
const MOST: u32 = 65_536;

pub(crate) fn bytes(hash: u32) -> Option<u32> {
    let mut description = [0u8; 24];
    description.as_chunks_mut::<4>().0.iter_mut().zip([0, DYNAMIC, CONSTANT_BUFFER, CPU_WRITE, 0, 0]).for_each(|(to, field)| *to = field.to_le_bytes());
    let bytes = crc32c_before(hash, &description);
    (bytes.is_multiple_of(16) && (16..=MOST).contains(&bytes)).then_some(bytes)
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

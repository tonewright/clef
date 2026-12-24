// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{wrote, writer, SAVED};

#[test]
fn a_run_the_mark_has_room_for_is_read_back_and_one_past_it_leaves_what_was_held() {
    let last = SAVED as usize - 2;
    assert_eq!(writer(wrote(5.0, last)), Some(last));
    assert_eq!(wrote(5.0, last + 1), 5.0);
}

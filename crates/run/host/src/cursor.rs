// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// Each name of the cursor's place: its axis, and whether it counts the window's pixels rather than its share. The
// screen's are read as the window's: a window at the screen's corner, as a game played full screen is.
const AXES: [(&str, usize, bool); 6] =
    [("cursor_x", 0, false), ("cursor_y", 1, false), ("cursor_window_x", 0, true), ("cursor_window_y", 1, true), ("cursor_screen_x", 0, true), ("cursor_screen_y", 1, true)];

/// The axis a name of the cursor reads, across 0 or down 1, and what it reads a share of the window as: its pixels
/// in a window `window` pixels across. `None` for a name that is not the cursor's, or counts pixels of an unknown window.
pub fn cursor_axis(name: &str, window: [Option<f64>; 2]) -> Option<(usize, f64)> {
    let (_, axis, pixels) = AXES.into_iter().find(|(named, ..)| *named == name)?;
    Some((axis, if pixels { window[axis]? } else { 1.0 }))
}

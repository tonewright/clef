// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a value a mod moves from frame to frame follows.

use serde::{Deserialize, Serialize};

/// What a value the mod moves from frame to frame keeps to, whatever is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Moving {
    /// The seconds of the loader's `time` times `scale`, and `plus`: a value the mod moves at one rate.
    Clock { scale: f64, plus: f64 },
    /// The frames since the mod loaded, times this.
    Frames(f64),
    /// The seconds since the frame before, times `scale`, and never past `most` where the mod holds it there.
    Step { scale: f64, most: Option<f64> },
}

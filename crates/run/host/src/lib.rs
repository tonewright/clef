// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the world outside an ini states to a run of it, and the scene a mod is run in under a framework.

mod asked;
mod cursor;
pub mod filters;
mod order;
pub mod pools;
mod scene;

pub use asked::Asked;
pub use cursor::cursor_axis;
pub use order::order;
pub use scene::{Scene, Weighs};

use xxmi_framework_table::{Framework, Writes};

/// What the world outside the ini states, asked from every thread a load set is worked on. What the framework the mod is
/// loaded by states is [`Self::framework`]'s to say.
pub trait Host: Sync {
    /// The framework the mod is loaded by: what its passes bind and read, and the tags its inis lay under the mod's.
    fn framework(&self) -> &Framework;

    /// A variable no statement of the program assigns, such as `$\WWMIv1\mod_id`.
    fn variable(&self, name: &str) -> Option<f64>;

    /// A name that is not a variable: `time`, `res_width`, `vs-cb4`, `ResourceX`, `null`.
    fn atom(&self, name: &str) -> Option<f64>;

    /// Whether the game draws what an override matches. `shows` is whether the
    /// section draws or binds a texture, rather than only setting variables.
    fn drawn(&self, section: &str, shows: bool) -> Option<bool>;

    /// Whether an override that only sets variables runs before those that read them: the scene is of the meshes the
    /// game draws, and what a mesh's draw raises is raised by the time another's override asks.
    fn raises_first(&self) -> bool {
        false
    }

    /// What a mod writing one of the framework's variables, or an ini param weighing a pass's key, drives, by its
    /// lowercase name.
    fn writes(&self, name: &str) -> Option<Writes> {
        self.framework().drives(name)
    }

    /// The key of the mod's own pass the ini param `name` weighs where `section`, lowercased, writes it, and no other.
    fn weighs(&self, _section: &str, _name: &str) -> Option<u32> {
        None
    }
}

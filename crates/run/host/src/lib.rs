// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the world outside an ini states to a run of it, and the scene a mod is run in under a framework.

mod asked;
pub mod filters;
mod order;
pub mod pools;
mod scene;

pub use asked::Asked;
pub use order::order;
pub use scene::{Scene, Weighs};

use xxmi_framework_table::{Framework, Importer, Merger, Writes};
use xxmi_program::Role;

/// What the world outside the ini states, asked from every thread a load set is worked on.
pub trait Host: Sync {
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

    /// Whether a name belongs to the loader's own registry rather than to any mod: never an input, and unknown
    /// where nothing in the load set assigns it.
    ///
    /// **The one thing here that cannot be worked out from the mods.** A variable a key, a menu or a slider
    /// reaches is a switch and a variable detection writes is not, both by what the program does; a namespace
    /// belonging to the framework the mods are loaded by is a fact about that framework, which is why it is asked
    /// of the host and not decided here. A mod's own master ini is a namespace too, and reads as a switch of
    /// somebody's -- which it is, whether or not that file is in the load set.
    fn registry(&self, _name: &str) -> bool {
        false
    }

    /// Whether a name, in any namespace, is the flag the framework's registration sets while a mod is on.
    fn enabled(&self, _name: &str) -> bool {
        false
    }

    /// What a compute pass reads at one of its registers, where the framework whose pass it is states it.
    ///
    /// A mod binds its tables to the registers an importer's shader declares and runs that shader; which register
    /// is which is that shader's own interface, and no line of the ini says it. `None` for a pass the host has
    /// nothing to say about, whose buffers are then carried as bound and read by nothing here.
    fn importer(&self, _pass: &str, _register: u32) -> Option<Importer> {
        None
    }

    /// What a library's list reads at a texture register of a draw that runs it, where the framework whose library it is
    /// states it.
    ///
    /// The same kind of fact as [`Self::importer`] and for the same reason: a mod binds a sheet at the register a
    /// shader it did not write declares, and nothing in the ini says which sheet that is. `None` everywhere is a
    /// register read as the register it is, which is what a description states when nobody can say more.
    fn sheet(&self, _pass: &str, _register: u32) -> Option<Role> {
        None
    }

    /// The roles a library's list sets for the draws after it, from the namespace a mod binds them in as
    /// `Resource\<namespace>\<Role>`, where the framework whose library it is states it.
    ///
    /// The same kind of fact as [`Self::sheet`]: the list's own body is the framework's, and no line of a mod says
    /// that running it binds what the mod named. `None` for a list that sets nothing, whose run then binds nothing.
    fn sets(&self, _pass: &str) -> Option<(&'static str, &'static [Role])> {
        None
    }

    /// The texture register the game's draws read each role of [`Self::sets`] at once the list ran, in that order, where
    /// the framework states it: a line binding one of them afterwards binds the role to what it binds. Empty where not.
    fn sets_at(&self, _pass: &str) -> &'static [u32] {
        &[]
    }

    /// The role a library's namespace gives a spelling a mod wrote, where the framework whose library it is states it.
    fn role(&self, _namespace: &str, _spelled: &str) -> Option<Role> {
        None
    }

    /// Whether a section naming an object by its hash and binding textures to it dresses what the game draws there,
    /// where the framework states it.
    fn dresses(&self) -> bool {
        false
    }

    /// The variable holding the opacity a list a mod ships draws what it is handed at, see-through, where the
    /// framework states it. Nothing composites where nothing says so.
    fn composites(&self, _pass: &str) -> Option<&'static str> {
        None
    }

    /// What a mod writing one of the framework's variables drives, by its lowercase name.
    fn writes(&self, _name: &str) -> Option<Writes> {
        None
    }

    /// The key of the mod's own pass the ini param `name` weighs where `section`, lowercased, writes it, and no other.
    fn weighs(&self, _section: &str, _name: &str) -> Option<u32> {
        None
    }

    /// The pass that merges a part's bones into a skeleton of the mod's, where the framework has one.
    fn merger(&self) -> Option<&Merger> {
        None
    }

    /// The framework the mod is loaded by, where the host is one's: what its passes bind and read, and the tags its
    /// inis lay under the mod's. A host wrapping another forwards it, or the mod is read as under no framework.
    fn framework(&self) -> Option<&Framework> {
        None
    }
}

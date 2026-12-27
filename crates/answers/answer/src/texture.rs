// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files a mod puts in place of the game's textures.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use xxmi_logic::Condition;

use crate::role::Role;

/// A filter's confidence where its `match_confidence` states none.
pub const DEFAULT_CONFIDENCE: f64 = 0.75;

/// One file the mod supplies, and what it stands in for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextureBinding {
    /// As written, relative to the ini's own folder.
    pub file: String,
    /// The `[Resource*]` section that names the file, lowercased.
    ///
    /// What joins a file to what its author said about it: a role and a
    /// `ps-tN` name a resource, not a filename, and the same file is declared
    /// under several sections often enough that matching on the path would put
    /// one author's statement on another's sheet.
    pub resource: String,
    /// The game texture this replaces, lowercased.
    ///
    /// `None` when the mod binds the file through a shared library instead —
    /// see [`Self::role`]. Measured over a real library: of 27,542 bindings,
    /// 25,747 are by hash alone, 1,517 carry both, and **278 have no hash at
    /// all**. Requiring one loses that last group entirely, and they are
    /// exactly the textures a converted mod depends on.
    pub hash: Option<String>,
    /// `match_priority`, 0 where the section declares none.
    ///
    /// Two sections claiming one game texture is ordinary rather than odd:
    /// 2,399 hashes in a real library are claimed twice inside a single ini,
    /// and 1,958 sections declare a non-zero priority to settle it. Higher
    /// wins; a tie is settled by declaration order, as 3DMigoto does.
    pub priority: i32,
    /// The `[TextureOverride*]` section that swaps it in, as its ini spells it; empty for a file no section swaps in.
    /// The loader runs two sections of one priority on one texture in the order of their names.
    pub section: String,
    /// The role its author declared, where one did.
    ///
    /// Authoritative where present, and the only thing in a mod folder that is:
    /// everything else about a texture's purpose is inferred from its pixels.
    /// 1,779 textures in a real library carry one.
    pub role: Option<Role>,
    /// Which components use it, from the `Components-0-2-7 t=…` or `c=0-2-7` the
    /// exporter writes or, failing that, from the
    /// `[TextureOverrideComponentN]` sections its author bound it in.
    ///
    /// Empty when neither says anything. The filename is a hint; the section is
    /// the author stating it, and it is the only statement a mod converted to a
    /// shared shader library has left once the conversion renames its files.
    pub components: Vec<u32>,
    /// What has to hold for this file to be the one in that slot.
    pub condition: Condition,
    /// The slot, on the 138 mods in a real library that assign one outright
    /// with `ps-tN = ResourceX`. Nothing else can supply it.
    pub slot: Option<u32>,
}

impl TextureBinding {
    /// What identifies the slot this fills.
    ///
    /// The game texture's hash where there is one, because that is the slot's
    /// identity and two files sharing it are two variants of one thing.
    /// Otherwise the declared role and the components it serves, which says the
    /// same thing by a different route — a converted mod names its diffuse
    /// directly instead of naming what its diffuse replaces.
    ///
    /// Prefixed so the two can never collide: a hash is eight hex digits and
    /// could otherwise be spelled by a role that happened to look like one.
    pub fn key(&self) -> String {
        match (&self.hash, self.role) {
            (Some(hash), _) => format!("h:{hash}"),
            (None, Some(role)) => {
                let parts: Vec<String> = self.components.iter().map(u32::to_string).collect();
                format!("r:{role:?}@{}", parts.join("-"))
            }
            // Neither, which `Override::resolve` refuses to produce. Keyed on
            // the file so it is still its own slot rather than merging with
            // every other unidentified one.
            (None, None) => format!("f:{}", self.file.to_ascii_lowercase()),
        }
    }
}

/// Every file that fills one shader slot: the slot, and its variants.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextureSlot {
    /// What identifies it. See [`TextureBinding::key`].
    pub key: String,
    /// The game texture its variants replace, where they name one.
    pub hash: Option<String>,
    /// The role its author declared, where any variant did.
    pub role: Option<Role>,
    /// Components any of its variants name, merged and sorted.
    pub components: Vec<u32>,
    /// In the order the ini declares them. More than one means the mod draws
    /// this part several ways; the conditions say which is which.
    pub variants: Vec<TextureBinding>,
}

impl TextureSlot {
    /// The variant live with the variables at these values, if any.
    ///
    /// The first whose condition holds, because 3DMigoto takes the first
    /// override that matches and a mod's branches are written to be exclusive.
    /// `None` when none of them do — a slot a toggle has switched off entirely,
    /// which is a real state rather than a failure.
    pub fn live(&self, state: &BTreeMap<String, i32>) -> Option<&TextureBinding> {
        self.variants.iter().find(|v| v.condition.holds(state))
    }

    /// The variants a statement naming `resource` can place, with where each is in [`Self::variants`]: every one on a
    /// slot a hash keys, whose variants are one game texture's, and on any other only that resource's own, since such a
    /// slot merely gathers what the ini binds to one role of one component.
    pub fn variants_of<'a>(&'a self, resource: &'a str) -> impl Iterator<Item = (usize, &'a TextureBinding)> + 'a {
        self.variants.iter().enumerate().filter(move |(_, v)| self.hash.is_some() || v.resource == resource)
    }
}

/// What a mod says one of its slots *is*, and where it goes.
///
/// Deliberately not a field on [`TextureBinding`], which is a *file* and the
/// branch that selects it. These are two statements about one slot and a mod
/// conditions them independently: one may state `ps-t5`
/// for a hair mask under `if $Hair == 0`, while which file fills that slot is
/// chosen by a chain of its own over `$Hair` **and** `$HairColor`. Folding the
/// two into one condition answers a question neither of them asked.
///
/// The other half of the reason is reach. A statement belongs to the slot, not
/// to the file that happened to carry it, so a mod that names its diffuse once
/// and then switches the file by hash has still named every variant's role —
/// which is how most of a real library switches skins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Statement {
    /// The `[Resource*]` it names, lowercased. Joined to a slot through the
    /// bindings that share it.
    pub resource: String,
    /// `Resource\RabbitFX\Diffuse = ref ResourceX`.
    pub role: Option<Role>,
    /// `ps-tN = ResourceX`, where the author wrote the register down.
    pub register: Option<u32>,
    /// The `[TextureOverrideComponentN]` sections it was written in.
    pub components: Vec<u32>,
    /// The branch it was written under, and [`Condition::always`] where there
    /// is none.
    ///
    /// The OR of every branch, because one resource is routinely named in
    /// several: a line written once unconditionally and once inside an `if`
    /// applies unconditionally, which is what the OR says.
    pub condition: Condition,
    /// Whether the draw reads the resource itself -- a `ps-tN`, or a role a library's list sets from it before a
    /// draw -- rather than naming what the game texture it is a variant of is for.
    pub binds: bool,
}

/// One sheet the mod puts somewhere, with the variables at given values.
///
/// The join of a live [`Statement`] with a live [`TextureBinding`]: what the
/// mod says the slot is, filled with the file it currently selects. Neither
/// half alone is an answer — a statement with no live file is a slot the mod
/// switched off, and a live file no statement reaches is one nothing can place.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Placement {
    /// As written, relative to the ini's own folder.
    pub file: String,
    /// The game texture the live variant replaces, where it names one.
    pub hash: Option<String>,
    pub priority: i32,
    pub role: Option<Role>,
    pub register: Option<u32>,
    pub components: Vec<u32>,
}

/// One placement the mod can make, and when.
///
/// `slot` and `at` are what say two of these are alternatives rather than
/// separate answers: [`TextureSlot::live`] takes the **first** variant whose
/// condition holds, so a reader laying these down in an order where the last
/// wins must lay one slot's out backwards.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Guarded {
    pub when: Condition,
    /// The slot these are variants of. See [`TextureSlot::key`].
    pub slot: String,
    /// Which variant of it, in the order the ini declares them.
    pub at: usize,
    pub placement: Placement,
}

/// A `[Filter*]` section: the picture a bind looks for among a draw's textures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PictureFilter {
    /// Lowercased.
    pub section: String,
    /// `match_dhash`, the loader's dHash of the picture.
    pub dhash: Option<u64>,
    /// `match_format`, the view format a texture's slot must hold, as a DXGI number.
    pub format: Option<u32>,
    /// `match_confidence`, where stated.
    pub confidence: Option<f64>,
}

impl PictureFilter {
    /// The confidence a match needs: the one stated, else the loader's default.
    pub fn required(&self) -> f64 {
        self.confidence.unwrap_or(DEFAULT_CONFIDENCE)
    }

    /// Whether it states anything a texture is matched by.
    pub fn declares(&self) -> bool {
        self.dhash.is_some() || self.format.is_some() || self.confidence.is_some()
    }
}

/// A pixel-stage constant buffer test that reads 0 in a part: the bytes its colour pass is bound at the register,
/// beside the sizes the tags that reach the part ask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unmatched {
    pub first: Option<u32>,
    pub count: Option<u32>,
    pub register: u32,
    pub bytes: u32,
    pub asked: Vec<u32>,
}

/// Whether a filename is something a texture slot could hold.
///
/// `[TextureOverride*]` covers more than pictures — the same directive redirects
/// buffers — so a binding is kept only when what it points at is one.
pub fn is_image(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    [".dds", ".png", ".jpg", ".jpeg", ".tga", ".bmp"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

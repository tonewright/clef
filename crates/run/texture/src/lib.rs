// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which textures a mod supplies, what each stands in for, and when.
//!
//! # The binding is by identity, not by position
//!
//! A mod does not say "put this in slot three". It says "the game has a texture
//! whose hash is `c6a3d0b6`; wherever it binds that, bind mine instead":
//!
//! ```ini
//! [ResourceTexture14]
//! filename = Textures/Components-1 t=8b228d89.dds
//!
//! [TextureOverrideTexture14]
//! hash = c6a3d0b6
//! if $faxing == 0
//!     this = ResourceTexture14
//! endif
//! ```
//!
//! Which slot that is remains the game's decision, taken at draw time against
//! an asset a mod folder does not contain. Nothing here can recover it, and
//! nothing here pretends to.
//!
//! # What the hash *is* good for
//!
//! It is the slot's identity. Two files that override the same game texture
//! fill the same slot, so grouping by hash sorts a mod's textures into slots
//! without knowing which slot is which — and the condition on each says which
//! member of the group is live.
//!
//! That is how a mod draws one body part several ways. Bare legs, stockings and
//! fishnets each need their own diffuse, and 212 of 512 mods in a real library
//! say so exactly like this: 2,709 texture-override sections branching on
//! `$hair`, `$skin`, `$stockings`, `$makeup`. The conditions are over the same
//! variables as the draw calls, so geometry and texture stay in step by
//! construction rather than by being kept in step.
//!
//! The other way a mod does it is with geometry alone — one atlas, different
//! draw ranges into it, chosen by the same toggle. Both already work.

use std::collections::BTreeMap;

use xxmi_logic::Condition;

pub mod named;
pub mod roles;
pub mod spaces;
pub use xxmi_program::Role;
use xxmi_framework_table::Framework;

/// Sort bindings into slots, keeping declaration order within each.
///
/// Ordered by key rather than by appearance so two reads of one mod agree, and
/// so a caller pairing slots against a table walks them predictably.
pub fn slots(bindings: &[TextureBinding]) -> Vec<TextureSlot> {
    let mut by_key: BTreeMap<String, Vec<TextureBinding>> = BTreeMap::new();
    for binding in bindings {
        by_key
            .entry(binding.key())
            .or_default()
            .push(binding.clone());
    }

    by_key
        .into_iter()
        .map(|(key, variants)| {
            let mut components: Vec<u32> = variants
                .iter()
                .flat_map(|v| v.components.iter().copied())
                .collect();
            components.sort_unstable();
            components.dedup();

            TextureSlot {
                key,
                // First wins for both. Variants of one slot are the same thing
                // drawn differently, so they agree on what it replaces and what
                // it is for; where one variant states a role and another does
                // not, the statement is the more informative of the two.
                hash: variants.iter().find_map(|v| v.hash.clone()),
                role: variants.iter().find_map(|v| v.role),
                components,
                variants,
            }
        })
        .collect()
}

/// Everything the mod puts somewhere, with the variables at these values.
///
/// Two conditions have to hold and they are not the same one. A statement says
/// *what this slot is* and carries the branch it was written under; a variant
/// says *which file fills it* and carries the branch its `this =` was written
/// under. A mod may condition both, over different variables, and reading
/// either as the other draws a variant no toggle selects.
///
/// A slot no live statement reaches yields nothing, and so does one no live
/// variant fills. Both are real states rather than failures: the first is a
/// component the mod leaves to the game, the second a slot a toggle switched
/// off — and keeping the game's own texture is the only answer that is never
/// actively wrong.
/// Handed the grouped slots rather than the bindings, because a caller that
/// wants both -- the placements and what is left over -- would otherwise pay
/// for the grouping twice, once here and once of its own.
pub fn placements(
    grouped: &[TextureSlot],
    statements: &[Statement],
    state: &BTreeMap<String, i32>,
) -> Vec<Placement> {
    // Which slots each resource is a variant of, best first. Several is
    // ordinary rather than odd: WWMI's exporter writes one section per mip of
    // the game texture it replaces -- a mod may declare 2048, 1024, 512 and 256
    // versions of one asset, four hashes naming one file through identical
    // chains -- so a statement about that file reaches all four and they agree.
    //
    // The hashed slot wins where there is one, because that is the slot the mod
    // switches: a resource is also a variant of the bare slot its own role or
    // `ps-tN` made for it, and that slot has one file and no switch at all.
    let where_it_is = reach(grouped);
    let slot_of = |resource: &str| where_it_is.get(resource).and_then(|at| at.first()).map(|s| s.key.clone());

    let mut out: Vec<Placement> = Vec::new();
    for statement in statements {
        let Some(slot) = where_it_is
            .get(statement.resource.as_str())
            .and_then(|at| at.first())
        else {
            continue;
        };
        if !statement.condition.holds(state) && !unstated(slot, statement, statements, &slot_of).is_some_and(|u| u.holds(state)) {
            continue;
        }
        // The file the slot currently selects, which is not necessarily the one
        // the statement named. That is the whole point: a mod names its diffuse
        // once and then switches the file underneath it with
        // `[TextureOverrideTexture*] hash = H / if $Tattoo == 1 / this = …`.
        // A statement that binds its resource at a register or under a branch of its own is the one exception: the
        // loader draws what a register is bound to, as a swap matches only the game's textures. A role bound always is
        // the mod naming its diffuse once, and the swap still switches it, unless the swap never selects that file: a
        // variable its draws set reads as their last write, so each draw's own bind is what it wears.
        let live = match own(slot, statement).filter(|_| statement.condition.holds(state)) {
            Some(at) => Some(&slot.variants[at]),
            None => slot.variants_of(&statement.resource).find(|(_, v)| v.condition.holds(state)).map(|(_, v)| v),
        };
        let Some(live) = live else {
            continue;
        };
        // One placement per statement rather than one per resource, so a
        // register stays on the component whose section stated it. Merging the
        // two took five body slots -- stated inside
        // component 3 -- and stated them for 0, 2 and 6 as well.
        let one = Placement {
            file: live.file.clone(),
            hash: live.hash.clone(),
            priority: live.priority,
            role: statement.role,
            register: statement.register,
            components: components_of(statement, slot),
        };
        // A mod that states the role on every variant of one switch states the
        // same placement several times over -- `tools/wire.py` writes exactly
        // that -- and under any one set of values they resolve to one file.
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}

fn components_of(statement: &Statement, slot: &TextureSlot) -> Vec<u32> {
    let mut components = if statement.components.is_empty() {
        // The exporter's `Components-0-2-7` prefix: a record of what it
        // once saw rather than a statement about now, so it is the
        // fallback and never the answer where a section said otherwise.
        slot.components.clone()
    } else {
        statement.components.clone()
    };
    components.sort_unstable();
    components.dedup();
    components
}

fn own(slot: &TextureSlot, statement: &Statement) -> Option<usize> {
    let at = slot.variants.iter().position(|v| v.resource == statement.resource)?;
    let chosen = statement.binds && (statement.register.is_some() || !statement.condition.is_always() || slot.variants[at].condition.is_never());
    chosen.then_some(at)
}

/// Which slots each resource is a variant of, the hashed slot first.
fn reach(grouped: &[TextureSlot]) -> BTreeMap<&str, Vec<&TextureSlot>> {
    let mut where_it_is: BTreeMap<&str, Vec<&TextureSlot>> = BTreeMap::new();
    for slot in grouped {
        for variant in &slot.variants {
            if variant.resource.is_empty() {
                continue;
            }
            let at = where_it_is.entry(variant.resource.as_str()).or_default();
            if !at.iter().any(|s| s.key == slot.key) {
                at.push(slot);
            }
        }
    }
    for at in where_it_is.values_mut() {
        at.sort_by_key(|s| s.hash.is_none());
    }
    where_it_is
}

/// The game textures the mod swaps by hash alone: slots keyed by a hash none of whose variants any statement names.
///
/// What [`every_placement`] cannot place, because nothing in the ini says what the game texture is for -- the ini
/// names it by a hash the runtime never computes. The slot, its files and the condition on each are all read; only
/// the role is missing, and it is the same for every variant, so whoever gives one variant a role has given the slot
/// one. Measured over a real library: 3,478 of 3,584 switched game-texture slots are these.
pub fn unreached<'a>(grouped: &'a [TextureSlot], statements: &[Statement], framework: &Framework) -> Vec<&'a TextureSlot> {
    hashed(grouped, statements, framework, false)
}

/// The game textures the mod swaps by hash whose files a statement also names: the statement places them on its
/// components, and the loader still swaps them wherever the game binds the hash.
pub fn reached<'a>(grouped: &'a [TextureSlot], statements: &[Statement], framework: &Framework) -> Vec<&'a TextureSlot> {
    hashed(grouped, statements, framework, true)
}

/// Whether any swap `grouped` makes by hash holds at a value its variables take; `None` where it makes none by hash.
pub fn swaps_in(grouped: &[TextureSlot]) -> Option<bool> {
    let mut swaps = grouped.iter().filter(|slot| slot.hash.is_some()).flat_map(|slot| &slot.variants).peekable();
    swaps.peek().is_some().then(|| swaps.any(|v| !v.condition.is_never()))
}

fn hashed<'a>(grouped: &'a [TextureSlot], statements: &[Statement], framework: &Framework, stated: bool) -> Vec<&'a TextureSlot> {
    let named: std::collections::BTreeSet<&str> = statements
        .iter()
        .filter(|s| !s.condition.is_never() && !s.role.is_some_and(|role| framework.effect(role)))
        .map(|s| s.resource.as_str())
        .collect();
    grouped
        .iter()
        .filter(|slot| slot.hash.is_some())
        .filter(|slot| slot.variants.iter().any(|v| named.contains(v.resource.as_str())) == stated)
        .collect()
}

/// Where a role statement about a game texture's slot still holds with the statement itself off: wherever no
/// statement of that role is live on its components. `None` for a statement that can't reach that far.
///
/// **A statement says two things, and only one is conditioned.** `Resource\RabbitFX\Diffuse = ref X` under
/// `if $color1 == 0` binds `X` itself only there, but the slot `X` is a variant of is a game texture, and what it is
/// for doesn't change with `$color1`. Where no statement binds anything for that role, the game binds its own
/// texture at that register, and the ini's `[TextureOverride*] hash = …` swaps in whichever variant is live:
/// a mod may paint its `-black` sheet exactly so, and ANDing the two conditions drops it for ever.
///
/// Only a role, only a slot keyed by the game texture's hash, and never past a statement for the same role on the
/// same components -- that one binds its own file, and the game's texture is not what the register reads.
fn unstated(slot: &TextureSlot, statement: &Statement, statements: &[Statement], slot_of: &dyn Fn(&str) -> Option<String>) -> Option<Condition> {
    if statement.role.is_none() || statement.register.is_some() || slot.hash.is_none() || statement.condition.is_always() {
        return None;
    }
    let mine = |s: &Statement| if s.components.is_empty() { slot.components.clone() } else { s.components.clone() };
    let here = mine(statement);
    let rivals: Vec<&Statement> = statements
        .iter()
        .filter(|s| s.role == statement.role && s.register.is_none())
        .filter(|s| {
            let theirs = if s.components.is_empty() { &here } else { &s.components };
            here.is_empty() || theirs.is_empty() || theirs.iter().any(|c| here.contains(c))
        })
        .collect();
    // Two game textures stated for one role here: which the register reads with both off is not in the ini.
    if rivals.iter().any(|s| slot_of(&s.resource).as_deref() != Some(slot.key.as_str())) {
        return None;
    }
    let stated = rivals.iter().fold(Condition::never(), |all, s| all.or(&s.condition));
    Some(stated.not()).filter(|u| !u.is_never())
}

/// Every placement the mod can make, each with the guard it is made under.
///
/// [`placements`] answers *what is live at these values*; this answers *what
/// could be live, and when*. The difference is the whole cost of describing a
/// mod: asking the first at every combination of its switches is exponential and
/// a mod with forty-nine of them has no such answer, while this is one pass over
/// what the ini declares.
///
/// **The guard is both halves conjoined.** A statement says what a slot is under
/// one branch and the variant filling it says which file under another, so a
/// placement holds where both do -- `Condition::and`, which absorbs as it goes
/// and so survives the `elif` chains that make a naive product 2^48 clauses.
///
/// Variants come back in declaration order, which is the order
/// [`TextureSlot::live`] resolves them by: the first whose condition holds wins,
/// so a caller laying these down in order must let the *earlier* one win where
/// two hold at once.
pub fn every_placement(grouped: &[TextureSlot], statements: &[Statement]) -> Vec<Guarded> {
    let where_it_is = reach(grouped);
    let slot_of = |resource: &str| where_it_is.get(resource).and_then(|at| at.first()).map(|s| s.key.clone());

    let mut out: Vec<Guarded> = Vec::new();
    for statement in statements {
        if statement.condition.is_never() {
            continue;
        }
        let Some(slot) = where_it_is
            .get(statement.resource.as_str())
            .and_then(|at| at.first())
        else {
            continue;
        };
        let unstated = unstated(slot, statement, statements, &slot_of);
        let own = own(slot, statement);
        for (variant_at, variant) in slot.variants_of(&statement.resource) {
            let stated = match own {
                Some(at) if at != variant_at => Condition::never(),
                Some(_) => statement.condition.clone(),
                None => statement.condition.and(&variant.condition),
            };
            let when = match &unstated {
                Some(unstated) => stated.or(&variant.condition.and(unstated)),
                None => stated,
            };
            if when.is_never() {
                continue;
            }
            let one = Placement {
                file: variant.file.clone(),
                hash: variant.hash.clone(),
                priority: variant.priority,
                role: statement.role,
                register: statement.register,
                components: components_of(statement, slot),
            };
            let mine = Guarded {
                when,
                slot: slot.key.clone(),
                at: variant_at,
                placement: one,
            };
            // The same pair reached twice says the same thing twice -- a mod
            // that states the role on every variant of one switch writes
            // exactly that -- and the guard is what tells two apart.
            if !out.contains(&mine) {
                out.push(mine);
            }
        }
    }
    out
}

pub use texture_name::parts_in as components_in;
pub use xxmi_answer::texture::{TextureBinding, TextureSlot, Statement, Placement, Guarded};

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

/// What a `this = null` swaps in: no texture, which a shader reads as zero in every channel, spelled as that colour.
pub const UNBOUND: &str = "#00000000";

/// A texture a pass of the mod's own composes, spelled where a sheet names a file: this and its name.
pub const COMPOSED: char = '@';

/// Whether `name` reads as a texture a pass composes where a description names a sheet: nothing a file's holds, no word
/// for the game's own, no colour and no absence.
pub fn bare(name: &str) -> bool {
    !name.is_empty() && name.trim() == name && !name.contains(['/', '\\', '.']) && !name.starts_with(['!', '#', COMPOSED]) && !GAME_WORDS.contains(&name)
}

/// The words a description gives the game's own texture in a role.
pub const GAME_WORDS: [&str; 2] = ["game", "neutral"];

/// `name` as [`bare`] reads it, `-` standing for what it may not hold.
pub fn bared(name: &str) -> String {
    let name = name.trim().replace(['/', '\\', '.'], "-");
    if bare(&name) { name } else { format!("-{name}") }
}

/// The composed texture `name` as a sheet's file spells it.
pub fn spelled(name: &str) -> String {
    format!("{COMPOSED}{name}")
}

/// The name of the composed texture `file` spells, where it spells one.
pub fn composed(file: &str) -> Option<&str> {
    file.strip_prefix(COMPOSED).filter(|name| bare(name))
}

/// The resource a `ps-tN = null` in effect at a draw is bound as, its file [`UNBOUND`].
pub const NULL: &str = "null";

/// The file a draw binds for `resource`, whose section names `file`: the zero colour for [`NULL`], else `file` where it
/// is a picture.
pub fn filed<'a>(resource: &str, file: Option<&'a str>) -> Option<&'a str> {
    match resource == NULL {
        true => Some(UNBOUND),
        false => file.filter(|file| is_image(file) || composed(file).is_some()),
    }
}

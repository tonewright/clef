// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the framework a mod is loaded by says of itself.
//!
//! A [`Framework`] is data: the names its own inis declare, its compute passes' registers, the libraries beside it.
//! The loader's rules are the crates' that run an ini, and a framework only fills them in; a second framework is a
//! second table and no change there.

use xxmi_answer::role::Role;
use xxmi_tags::Filters;
use xxmi_syntax::link::Registry;
use xxmi_syntax::namespace::within;

#[cfg(any(test, feature = "fixture"))]
pub mod fixture;

/// A loader's facts no mod's ini can state.
#[derive(Debug)]
pub struct Framework {
    /// The names the framework's own inis declare: what a mod's line may name besides its own.
    pub names: fn() -> &'static Registry,
    /// The tags its own inis' sections give shaders and textures, laid under every mod's own;
    /// `None` where they tag nothing.
    pub filters: Option<fn() -> &'static Filters>,
    /// The namespaces its inis declare, lowercase, as a variable names them: `\<namespace>\<name>`.
    pub namespaces: &'static [&'static str],
    /// The flags its exporter writes into every mod, by the name after the last backslash: whether the mod is on,
    /// whether the game draws what it replaces, which slot a manager put it in.
    pub flags: &'static [&'static str],
    /// The flag of `flags` every draw of a mod tests and its registration sets: a part's section setting another mod's
    /// to 0 switches that mod off until a section of its own sets it again.
    pub enabled: Option<&'static str>,
    /// Variables no statement of a mod assigns, and what they read as.
    pub constants: &'static [(&'static str, f64)],
    /// What a mod writing one of its variables drives, by the variable's lowercase name.
    pub drives: &'static [(&'static str, Writes)],
    /// What its compute passes read at their registers.
    pub importers: &'static [Pass],
    /// The pass that merges a part's bones into a skeleton of the mod's, where it has one.
    pub merger: Option<Merger>,
    /// The variables its remappers read, where it has them.
    pub remapper: Option<Remapper>,
    /// The libraries mods run beside it.
    pub libraries: &'static [Library],
    /// The lists mods ship that draw what they are handed see-through.
    pub composites: &'static [Composite],
    /// Whether a mod dresses an object it does not draw: a section naming the game's index buffer by hash, binding
    /// textures to it and nothing else, retextures what the game draws there.
    pub dresses: bool,
    /// How many pixel texture registers from `t0` the game's draws bind, where measured: a register past them is read
    /// only by a shader a mod patches.
    pub pixel_registers: Option<u32>,
    /// The shaders the game draws with once the frame's scene is lit, whose `[ShaderOverride*]` a mod draws over the scene
    /// from.
    pub after_scene: &'static [AfterScene],
}

/// A shader the game draws with after a frame's scene is lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AfterScene {
    /// Its hash, as a `[ShaderOverride*]` names it.
    pub hash: u64,
    /// The render target the game draws it onto, which holds the scene's colour then.
    pub colour: &'static str,
    /// The pixel texture register the game binds the camera's depth at for it, where it does.
    pub depth: Option<&'static str>,
}

/// What writing a framework's variable does with the value written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writes {
    /// Names the shape key the next value moves.
    ShapeKeyId,
    /// Moves the shape key last named.
    ShapeKeyValue,
    /// Scales the whole mesh.
    MeshScale,
    /// Weighs key `n` of a pass of the mod's own whose keys a proven kind reads.
    Lane(u32),
}

/// Which of `names`, a framework's pass names, a `run` reaches, and the namespace it names it in, lowercase: the name
/// after its last backslash, the whole run where it has none, or a custom shader of the mod's own ini whose name ends in
/// one, a number after it or none, a copy of the pass (`CustomShaderWWMIExtendedBlendRemapper`,
/// `CustomShaderBlendRemapper1024`), in no namespace.
pub fn pass_named<'n>(run: &str, names: impl Iterator<Item = &'n str>) -> Option<(&'n str, Option<String>)> {
    let run = run.trim().to_ascii_lowercase();
    let (kind, rest) = xxmi_syntax::SectionKind::split(&run);
    if let Some((before, bare)) = rest.rsplit_once('\\') {
        let namespace = before.strip_prefix('\\').unwrap_or(before).to_string();
        return names.into_iter().find(|name| *name == bare).map(|name| (name, Some(namespace)));
    }
    let unnumbered = xxmi_syntax::repeats::copied(rest).trim_end_matches(|c: char| c.is_ascii_digit());
    let copy = |name: &&str| run == *name || (kind == xxmi_syntax::SectionKind::CustomShader && unnumbered.ends_with(name));
    names.into_iter().find(copy).map(|name| (name, None))
}

/// A compute pass of the framework's, or a mod's own doing its work, as [`Framework::known`] knows a `run` of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Known {
    /// The pass merging a part's bones into a skeleton of the mod's ([`Merger`]).
    Merger,
    /// A remapper, by the table it reads: [`Importer::BlendReverse`] or [`Importer::BlendForward`].
    Remapper(Importer),
}

/// The registers a palette's pass reads its forward map and the merged skeleton at and writes the palette at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forward {
    pub table: String,
    pub skeleton: &'static str,
    pub palette: &'static str,
}

/// One register of a compute pass, and the table it reads there.
#[derive(Debug)]
pub struct Pass {
    /// The pass's names as [`pass_named`] reads a run of it, lowercase: a framework releases a pass under more than one.
    pub names: &'static [&'static str],
    pub register: u32,
    pub reads: Importer,
}

impl Pass {
    /// The texture register it reads at, as a binding names it: `cs-t37`.
    pub fn at(&self) -> String {
        format!("cs-t{}", self.register)
    }
}

/// The compute pass that copies the bones the game binds for a part into a skeleton the mod builds, at the slots the
/// part's section names last, and where a draw reads that skeleton.
#[derive(Debug)]
pub struct Merger {
    /// The pass's names as [`pass_named`] reads a run of it, lowercase.
    pub names: &'static [&'static str],
    /// The constant buffer it reads the part's bones at, which its caller binds to the game's: `cs-cb8`.
    pub reads: &'static str,
    /// The unordered register it writes the skeleton at: `cs-u6`.
    pub writes: &'static str,
    /// The variable naming the first slot it writes, `\<namespace>\<name>`, lowercase.
    pub offset: &'static str,
    /// The variable naming how many bones it writes.
    pub count: &'static str,
    /// The constant buffer a draw reads the skeleton at: `vs-cb4`.
    pub read_at: &'static str,
    /// The rows of four floats it writes a bone in.
    pub bone_rows: u32,
    /// The hash of the game's bone buffer, which the framework's mods mark with a `[TextureOverride*]`: a test of one
    /// of [`Self::marked_at`] against that override's `filter_index` holds while the game's buffer is bound there, and
    /// is unknown once a line of the mod binds another.
    pub bone_buffer: Option<u64>,
    /// Every register the game binds its bone buffers at for a draw, the current and the frame before's.
    pub marked_at: &'static [&'static str],
    /// The name its exporter gives the skeleton it writes, `[Resource<name>]`, lowercase.
    pub skeleton: &'static str,
    /// The name its exporter gives the table of a part's bones, the part's number after it: `ResourceDrawBoneMapComponent`.
    pub bone_map: &'static str,
}

impl Merger {
    /// Whether `section`, lowercased, is the skeleton's.
    pub fn is_skeleton(&self, section: &str) -> bool {
        section.strip_prefix("resource") == Some(self.skeleton)
    }

    /// Whether a line of a mod names another namespace's skeleton, `\\<namespace>\\<name>`.
    pub fn named_away(&self, source: &str) -> bool {
        let word = |c: &u8| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'\\';
        let named = |line: &str, at: usize| line.as_bytes().get(at + 1..at + 1 + self.skeleton.len()).is_some_and(|name| name.eq_ignore_ascii_case(self.skeleton.as_bytes()));
        let ends = |line: &str, at: usize| !line.as_bytes().get(at + 1 + self.skeleton.len()).is_some_and(word);
        source.lines().filter(|line| !line.trim_start().starts_with(';')).any(|line| line.match_indices('\\').any(|(at, _)| named(line, at) && ends(line, at)))
    }

    /// The register a draw reads the current palette at, and each other register the game binds its bones at.
    pub fn palettes(&self) -> (&'static str, impl Iterator<Item = &'static str> + '_) {
        (self.read_at, self.marked_at.iter().copied().filter(|at| !at.eq_ignore_ascii_case(self.read_at)))
    }

    /// The register the game binds the frame before's bones at: the first it marks after the current.
    pub fn previous(&self) -> Option<&'static str> {
        self.palettes().1.next()
    }
}

/// The variables a run of the framework's remappers reads, each `\<namespace>\<name>`, lowercase. Its passes are the
/// importers reading [`Importer::BlendReverse`] and [`Importer::BlendForward`].
#[derive(Debug)]
pub struct Remapper {
    /// The map a run builds.
    pub map: &'static str,
    /// How many bones the map's palette holds.
    pub count: &'static str,
    /// Entries a map takes in the tables, and what it holds wherever the mod set none since the last run: the
    /// framework's ini sets it back after every run.
    pub length: (&'static str, f64),
    /// Influences a vertex has.
    pub weights: &'static str,
    /// The register the palette's pass reads the merged skeleton at, beside its map at [`Importer::BlendForward`]'s.
    pub skeleton: &'static str,
    /// The unordered register it writes the palette at.
    pub palette: &'static str,
    /// The vertex buffer a draw reads its bone ids at, which the blend ids' pass rewrites: `vb4`.
    pub ids: &'static str,
    /// The names its exporter gives what the runs leave.
    pub exports: Remapped,
}

/// The resources a framework's exporter names for its remappers, each a part's by the number after the name.
#[derive(Debug, Clone, Copy)]
pub struct Remapped {
    /// The copy taken of a part's palette.
    pub palette: &'static str,
    /// The copy taken of a part's rewritten blend buffer.
    pub blend: &'static str,
    /// The palette a part's draws read in place of the merged skeleton, unnumbered.
    pub palette_worn: &'static str,
    /// The blend buffer they read in place of the mod's own, unnumbered.
    pub blend_worn: &'static str,
}

impl Remapper {
    /// Its variables, map, count, length and weights, each with what it holds where the mod set none, where known.
    pub fn reads(&self) -> [(&'static str, Option<f64>); 4] {
        [(self.map, None), (self.count, None), (self.length.0, Some(self.length.1)), (self.weights, None)]
    }
}

/// A command list a mod ships beside its own inis that draws the range it is handed into targets of its own and
/// composites them over the frame: nothing in the mod's lines says that what it draws is see-through.
#[derive(Debug)]
pub struct Composite {
    /// `commandlist\<namespace>\<list>`, lowercase.
    pub list: &'static str,
    /// The variable it reads the opacity from, `\<namespace>\<name>`, lowercase.
    pub opacity: &'static str,
}

/// A library of command lists a mod runs, which binds sheets for it.
#[derive(Debug)]
pub struct Library {
    /// The namespace its inis declare, lowercase: its lists are `commandlist\<namespace>\<list>`, and a mod names a
    /// role in it as `Resource\<namespace>\<Role>`.
    pub namespace: &'static str,
    /// The slot a manager puts a mod in, where the library is a manager.
    pub slot: Option<Slot>,
    /// The roles a mod names in the library's namespace, by the spelling it writes, lowercase.
    pub spellings: &'static [(&'static str, Role)],
    pub lists: &'static [List],
}

/// How a manager library says which slot a mod holds.
#[derive(Debug)]
pub struct Slot {
    /// The variable the mod declares its slot in.
    pub declared: &'static str,
    /// What the library's variable holding the slot shown is called: `\<namespace>\<group>\<active>`.
    pub active: &'static str,
}

/// One command list of a library.
#[derive(Debug)]
pub struct List {
    /// After the namespace, lowercase.
    pub name: &'static str,
    /// The roles it binds, from the resources a mod named in the library's namespace, for the draws after it.
    pub sets: &'static [Role],
    /// The texture register it binds each of [`Self::sets`] at, in their order, where the game's is known: a line
    /// binding that register afterwards binds what the role holds.
    pub at: &'static [u32],
    /// The texture registers a draw that runs it reads a role at, from what the mod bound there before it: RabbitFX's
    /// `Run` before 8.0 read its glow at `ps-t17` and its cutout at `ps-t18`.
    pub reads: &'static [(u32, Role)],
    /// The variables whose numbers it hands its shaders with what it binds, each `\<namespace>\<name>`, lowercase, and the
    /// number it leaves there once it ran, where it writes one.
    pub numbers: &'static [(&'static str, Option<f64>)],
    /// What it does with [`Self::sets`] for the draws after it.
    pub does: Does,
}

/// What a library's list does with its roles for the draws after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    /// Binds each from the resource a mod named in the library's namespace.
    Binds,
    /// Binds each, and this one among them, where it binds one, cuts the draws until a list ends it.
    Cuts(Role),
    /// Binds null in place of each and at each register of [`List::at`], ending them.
    Ends,
}

impl Framework {
    /// A framework that states nothing: every name is a mod's own and no pass is known.
    pub const NONE: Framework = Framework {
        names: no_names,
        filters: None,
        namespaces: &[],
        flags: &[],
        enabled: None,
        constants: &[],
        drives: &[],
        importers: &[],
        merger: None,
        remapper: None,
        libraries: &[],
        composites: &[],
        dresses: false,
        pixel_registers: None,
        after_scene: &[],
    };

    /// Everything of it an answer may rest on, as text: two that spell alike read every mod the same.
    pub fn spelled(&self) -> String {
        let Framework { names, filters, namespaces, flags, enabled, constants, drives, importers, merger, remapper, libraries, composites, dresses, pixel_registers, after_scene } = self;
        let filters = filters.map(|filters| filters());
        format!("{:?}", ((names().listed(), filters, namespaces, flags, enabled, constants, drives), (importers, merger, remapper, libraries, composites, dresses, pixel_registers, after_scene)))
    }

    /// Whether `role` is a mod's own effect, a mask or a glow, which says nothing of what a game texture is for.
    pub fn effect(&self, role: Role) -> bool {
        self.libraries.iter().flat_map(|library| library.lists).any(|list| matches!(list.does, Does::Cuts(_)) && list.sets.contains(&role))
    }

    /// Whether `role` is the mask a library's list cuts the draws after it by.
    pub fn cuts_by(&self, role: Role) -> bool {
        self.libraries.iter().flat_map(|library| library.lists).any(|list| list.does == Does::Cuts(role))
    }

    /// Whether a library's list leaves `role` at texture register `register` for the draws after it.
    pub fn leaves_at(&self, role: Role, register: u32) -> bool {
        self.left_at(role).any(|at| at == register)
    }

    /// Each texture register a library's list leaves `role` at for the draws after it.
    pub fn left_at(&self, role: Role) -> impl Iterator<Item = u32> + '_ {
        let lists = self.libraries.iter().flat_map(|library| library.lists).filter(|list| list.does != Does::Ends);
        lists.flat_map(|list| list.sets.iter().zip(list.at)).filter(move |(set, _)| **set == role).map(|(_, at)| *at)
    }

    /// Whether `name` is one the framework's own inis or its libraries declare, in a namespace of theirs or by name, or a
    /// flag its exporter writes.
    pub fn owns(&self, name: &str) -> bool {
        let read = xxmi_syntax::namespace::of_variable(name);
        let declared = || (self.names)().declares(&format!("${}", name.trim_start_matches('$')));
        read.is_some_and(|(namespace, _)| self.owns_namespace(namespace) || declared()) || self.flags.contains(&read.map_or(xxmi_syntax::namespace::bare(name), |(_, flag)| flag))
    }

    /// The tags its own inis give shaders and textures, which every mod's own lie over; none where they tag nothing.
    pub fn tags(&self) -> &'static Filters {
        static NONE: Filters = Filters::NONE;
        self.filters.map_or(&NONE, |filters| filters())
    }

    /// Whether a name, in any namespace, is the flag its registration sets while a mod is on.
    pub fn enables(&self, name: &str) -> bool {
        self.enabled.is_some_and(|flag| xxmi_syntax::namespace::bare(name).trim_start_matches('$') == flag)
    }

    /// What a mod writing one of its variables drives, by the variable's lowercase name.
    pub fn drives(&self, name: &str) -> Option<Writes> {
        self.drives.iter().find(|(written, _)| *written == name).map(|(_, writes)| *writes)
    }

    /// What a compute pass of it reads at one of its registers. A mod binds its tables to the registers an importer's
    /// shader declares and runs that shader, and no line of the ini says which register is which.
    pub fn importer(&self, pass: &str, register: u32) -> Option<Importer> {
        let (pass, _) = self.importer_pass(pass)?;
        self.importers.iter().find(|p| p.register == register && p.names.contains(&pass)).map(|p| p.reads)
    }

    /// What a library's list reads at a texture register of a draw that runs it; `None` is the register as it is.
    pub fn sheet(&self, pass: &str, register: u32) -> Option<Role> {
        let (_, list) = self.list_of(pass)?;
        list.reads.iter().find(|(at, _)| *at == register).map(|(_, role)| *role)
    }

    /// The roles a library's list sets for the draws after it, from the namespace a mod binds them in as
    /// `Resource\\<namespace>\\<Role>`; `None` for a list that sets nothing.
    pub fn sets(&self, pass: &str) -> Option<(&'static str, &'static [Role])> {
        let (library, list) = self.list_of(pass)?;
        (!list.sets.is_empty()).then_some((library.namespace, list.sets))
    }

    /// The variables whose numbers a library's list hands its shaders, as [`List::numbers`] lists them.
    pub fn numbers(&self, pass: &str) -> &'static [(&'static str, Option<f64>)] {
        self.list_of(pass).map_or(&[], |(_, list)| list.numbers)
    }

    /// The role a list that hands its shaders numbers ([`Self::numbers`]) reads a texture register as, whichever runs.
    pub fn numbered_at(&self, register: u32) -> Option<Role> {
        let lists = self.libraries.iter().flat_map(|library| library.lists).filter(|list| !list.numbers.is_empty());
        lists.flat_map(|list| list.reads).find(|(at, _)| *at == register).map(|(_, role)| *role)
    }

    /// The texture register the game's draws read each role of [`Self::sets`] at once the list ran, in that order: a line
    /// binding one of them afterwards binds the role to what it binds. Empty where not known.
    pub fn sets_at(&self, pass: &str) -> &'static [u32] {
        self.list_of(pass).map_or(&[], |(_, list)| list.at)
    }

    /// The variable holding the opacity a list a mod ships draws what it is handed at, see-through.
    pub fn opacity_of(&self, pass: &str) -> Option<&'static str> {
        self.composites.iter().find(|c| c.list == pass).map(|c| c.opacity)
    }

    /// Whether `namespace`, lowercase, is one the framework or a library of it declares, or lies under one: the
    /// manager declares a namespace a group, `modmanageragl\group_<n>`.
    pub fn owns_namespace(&self, namespace: &str) -> bool {
        self.namespaces.iter().any(|own| within(namespace, own)) || self.libraries.iter().any(|library| within(namespace, library.namespace))
    }

    /// The name in [`Pass::names`] of the pass a `run` reaches, as [`pass_named`] reads it, and whether it is the
    /// framework's own: named in a namespace the framework owns.
    pub fn importer_pass(&self, run: &str) -> Option<(&'static str, bool)> {
        let (name, namespace) = pass_named(run, self.importers.iter().flat_map(|pass| pass.names.iter().copied()))?;
        Some((name, namespace.is_some_and(|namespace| self.owns_namespace(&namespace))))
    }

    /// Which remapper a `run` reaches, as [`Self::importer_pass`] reads it: the blend ids' ([`Importer::BlendReverse`])
    /// or the palette's ([`Importer::BlendForward`]), and whether it is the framework's own rather than a copy a mod ships.
    pub fn remapper_pass(&self, run: &str) -> Option<(Importer, bool)> {
        let (name, theirs) = self.importer_pass(run)?;
        let reads = |want: Importer| self.importers.iter().any(|p| p.reads == want && p.names.contains(&name)).then_some(want);
        Some((reads(Importer::BlendReverse).or_else(|| reads(Importer::BlendForward))?, theirs))
    }

    /// The after-scene shader a `[ShaderOverride*]` matching `hash`, as its ini spells it, is entered at.
    pub fn scene_at(&self, hash: &str) -> Option<&AfterScene> {
        let hash = xxmi_syntax::value::hash(hash).filter(|_| !self.after_scene.is_empty())?;
        self.after_scene.iter().find(|scene| scene.hash == hash)
    }

    /// Which pass a `run` reaches and whether the framework's own: by name where [`pass_named`] knows it, else, for a custom
    /// shader, by the registers `binds` says the run bound, the most specific signature first.
    pub fn known(&self, run: &str, binds: &dyn Fn(&str) -> bool) -> Option<(Known, bool)> {
        let theirs = |namespace: Option<String>| namespace.is_some_and(|namespace| self.owns_namespace(&namespace));
        if let Some((_, namespace)) = self.merger.as_ref().and_then(|merger| pass_named(run, merger.names.iter().copied())) {
            return Some((Known::Merger, theirs(namespace)));
        }
        if let Some((pass, theirs)) = self.remapper_pass(run) {
            return Some((Known::Remapper(pass), theirs));
        }
        if xxmi_syntax::SectionKind::of(run.trim().as_bytes()) != xxmi_syntax::SectionKind::CustomShader {
            return None;
        }
        if self.forward().is_some_and(|at| binds(&at.table) && binds(at.skeleton) && binds(at.palette)) {
            return Some((Known::Remapper(Importer::BlendForward), false));
        }
        let reads = |want: Importer| {
            let mut at = self.importers.iter().filter(|pass| pass.reads == want).peekable();
            at.peek().is_some() && at.all(|pass| binds(&pass.at()))
        };
        if reads(Importer::BlendReverse) && reads(Importer::BlendRemap) {
            return Some((Known::Remapper(Importer::BlendReverse), false));
        }
        self.merger.as_ref().filter(|merger| binds(merger.reads) && binds(merger.writes)).map(|_| (Known::Merger, false))
    }

    /// The registers of the pass building a palette through a forward map, where the framework has one.
    pub fn forward(&self) -> Option<Forward> {
        let remapper = self.remapper.as_ref()?;
        let table = self.importers.iter().find(|pass| pass.reads == Importer::BlendForward)?;
        Some(Forward { table: table.at(), skeleton: remapper.skeleton, palette: remapper.palette })
    }

    /// Whether a library of the framework reads `role` at a fixed register other than `register`.
    pub fn reads_elsewhere(&self, role: Role, register: u32) -> bool {
        self.libraries.iter().flat_map(|library| library.lists).flat_map(|list| list.reads).any(|&(at, read)| read == role && at != register)
    }

    /// Whether no shader of the game reads a texture at `register`: it lies past the pixel range its draws bind.
    pub fn never_read_at(&self, register: u32) -> bool {
        self.pixel_registers.is_some_and(|width| register >= width)
    }

    /// The role a mod names by `spelled` in a library's `namespace`, or in any library where that one has no such word.
    pub fn role_of(&self, namespace: &str, spelled: &str) -> Option<Role> {
        let spelling = |library: &Library| library.spellings.iter().find(|(word, _)| *word == spelled).map(|(_, role)| *role);
        let named = self.libraries.iter().filter(|l| l.namespace == namespace).find_map(spelling);
        named.or_else(|| self.libraries.iter().find_map(spelling))
    }

    /// Whether the list a `run` reaches is a library's that ends its roles for the draws after it.
    pub fn ends(&self, pass: &str) -> bool {
        self.list_of(pass).is_some_and(|(_, list)| list.does == Does::Ends)
    }

    /// The library and its list a `run` reaches, `commandlist\<namespace>\<list>`, lowercase.
    pub fn list_of(&self, pass: &str) -> Option<(&Library, &'static List)> {
        let rest = pass.strip_prefix("commandlist\\")?;
        let (namespace, name) = rest.split_once('\\')?;
        let library = self.libraries.iter().find(|l| l.namespace == namespace)?;
        library.lists.iter().find(|list| list.name == name).map(|list| (library, list))
    }
}

fn no_names() -> &'static Registry {
    static NAMES: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| Registry::of(&xxmi_syntax::link::LoadSet::new(Vec::new())))
}

/// A buffer an importer's compute pass reads, by what the pass does with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Importer {
    /// Every influence's bone id, sixteen bits apiece, for a skeleton past 255 bones.
    BlendRemap,
    /// Which merged bone each slot of a rebuilt palette is, one map a palette as long as the remapper's map length.
    BlendForward,
    /// The reverse of [`Self::BlendForward`]: which slot of a rebuilt palette a merged bone sits in.
    BlendReverse,
    /// Where each shape key's run of moved vertices starts.
    ShapeOffsets,
    /// Which vertex each shape-key entry moves.
    ShapeVertexIds,
    /// How far it moves it.
    ShapeVertexOffsets,
}

#[cfg(test)]
mod tests {
    use crate::fixture::LOADER;

    #[test]
    fn a_flag_is_the_frameworks_however_a_class_spells_it() {
        assert!(LOADER.owns(r"main/mod.ini\object_detected"));
        assert!(!LOADER.owns(r"main/mod.ini\hair"));
    }

    #[test]
    fn a_mergers_other_palettes_are_those_it_marks_but_the_one_a_draw_reads_however_spelt() {
        let merger = super::Merger { marked_at: &["vs-cb2", "VS-CB4", "vs-cb3"], ..LOADER.merger.unwrap() };
        let (now, others) = merger.palettes();
        assert_eq!((now, others.collect::<Vec<_>>(), merger.previous()), ("vs-cb4", vec!["vs-cb2", "vs-cb3"], Some("vs-cb2")));
        assert_eq!(super::Merger { marked_at: &["vs-cb4"], ..merger }.previous(), None);
    }
}

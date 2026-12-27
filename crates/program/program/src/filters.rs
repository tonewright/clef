// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What `ps-tN == <number>` and `ps == <number>` read: the `filter_index` an ini's own sections tag the draw's
//! textures and shader with.
//!
//! A `[TextureOverride*]` with a `filter_index` tags each texture its match keys describe: within a draw where it names
//! one (`match_first_index`, `match_index_count`), else wherever it is bound (WWMI's format filters), and `ps-tN` reads
//! the tag of the texture bound at that register, 0 where none matched. An ini uses it to learn which of a game's
//! shader layouts it is drawing under. Which format the game binds at a register is the game's fact, handed in as
//! [`Seen`]; without it the test is unknown, and the run takes both ways. A key the facts do not settle (a size, the
//! mips) leaves the tag open: the register reads one of several values, which the part's colour pass settles
//! (`xxmi-eval`'s conditions). A tag by hash is the texture's alone ([`crate::placed`]), or that of every
//! constant buffer of the length its hash gives.
//!
//! A `[ShaderOverride*]` or `[ShaderRegex*]` with a `filter_index` tags the draws its shader makes, and `ps` reads
//! that tag. The ini's hashes are of the loader's game, not the one drawn, so which value holds in a part's colour pass
//! is left to `xxmi-eval`'s conditions, which read it from what the part's draws bind under each. A variable such a
//! section sets for its draw alone is that test too ([`crate::carried`]).
//!
//! The framework's own inis tag too, and the loader matches every loaded ini's sections: its [`Filters`] lie under the
//! mod's tags, and a shader its sections tag reads its value where the mod's own tag none.

use xxmi_logic::expr::{Expr, Node, Value};
use xxmi_syntax::{Document, Fate, Origin, SectionKind};

use xxmi_facts::atoms::{held, register_of, unqualified, unranged, Held};
use xxmi_facts::Range;
use xxmi_facts::Facts;
use xxmi_facts::Texture;
use super::Lowered;
pub use xxmi_answer::texture::Unmatched;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tag {
    pub(crate) first: Option<u32>,
    pub(crate) count: Option<u32>,
    pub(crate) key: Option<u32>,
    pub(crate) open: bool,
    pub(crate) hash: Option<u64>,
    pub(crate) priority: i32,
    pub(crate) value: f64,
}

impl Tag {
    pub(crate) fn reaches(&self, first: Option<u32>, count: Option<u32>) -> bool {
        self.first.is_none_or(|f| first.is_none_or(|first| first == f)) && self.count.is_none_or(|c| count.is_none_or(|count| count == c))
    }

    pub(crate) fn read_by(&self, tested: &[f64]) -> bool {
        self.hash.is_none() || tested.contains(&self.value)
    }
}

// A tag reaches a draw whose range is not known, as its filter may; a check runs no scoped section there, as the loader
// matches the draw it intercepts, whose range an entry with none never names.
pub(crate) fn admits(section: Option<Range>, entry: Option<Range>) -> bool {
    let Some((first, count)) = section else { return true };
    let Some((at, of)) = entry else { return false };
    first.is_none_or(|first| Some(first) == at) && count.is_none_or(|count| Some(count) == of)
}

#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Tags {
    pub(crate) textures: Vec<Tag>,
    pub(crate) buffers: Vec<Tag>,
    pub(crate) shaders: Vec<f64>,
    pub(crate) tested: Tested,
    marks: Vec<(u64, f64)>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Tested {
    pub(crate) textures: Vec<f64>,
    pub(crate) buffers: Vec<f64>,
    pub(crate) vertex: Vec<f64>,
}

impl Tested {
    pub(crate) fn of(&self, held: Held) -> &[f64] {
        match held {
            Held::Texture => &self.textures,
            Held::Buffer => &self.buffers,
        }
    }
}

/// The tags a framework's own inis give shaders and textures, read as a mod's own are.
#[derive(Debug, Default)]
pub struct Filters(pub(crate) Tags);

impl Filters {
    /// The tags the sections of these inis declare.
    pub fn read(inis: &[&str]) -> Self {
        let mut all = Tags::default();
        for source in inis {
            let tags = Tags::of(source, &Document::parse(source.as_bytes(), Origin::Included));
            all.textures.extend(tags.textures);
            all.buffers.extend(tags.buffers);
            for value in tags.shaders {
                if !all.shaders.contains(&value) {
                    all.shaders.push(value);
                }
            }
        }
        Self(all)
    }

    /// The values its sections tag shaders with, a `ps ==` test of which reads the part's own pass.
    pub fn shaders(&self) -> &[f64] {
        &self.0.shaders
    }

    /// No inis' tags: what a mod is read under where its framework's inis tag nothing.
    pub const NONE: Self = Self(Tags { textures: Vec::new(), buffers: Vec::new(), shaders: Vec::new(), tested: Tested { textures: Vec::new(), buffers: Vec::new(), vertex: Vec::new() }, marks: Vec::new() });

    /// The values a `ps ==` test reads where no section of the mod's own tags a shader: these tags' shaders, else 0.
    pub fn shader_base(&self) -> &[f64] {
        self.0.shader_base()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Reading {
    Is(f64),
    Among(Vec<f64>),
    Unknown,
}

const SETTLED: [&str; 6] = ["match_format", "match_type", "match_bind_flags", "match_first_index", "match_index_count", "match_priority"];

pub(crate) fn is_shader(name: &str) -> bool {
    name.len() == 2 && name.ends_with('s') && name.as_bytes()[0].is_ascii_alphabetic()
}

pub(crate) fn range(source: &str, document: &Document, section: u32) -> Option<(Option<u32>, Option<u32>)> {
    let number = |key: &str| setting(source, document, section, key).and_then(xxmi_syntax::value::draw_match);
    let found = (number("match_first_index"), number("match_index_count"));
    (found != (None, None)).then_some(found)
}

pub(crate) fn filter(source: &str, document: &Document, section: u32) -> Option<f64> {
    setting(source, document, section, "filter_index").and_then(|value| value.parse::<f64>().ok())
}

fn setting<'s>(source: &'s str, document: &Document, section: u32, key: &str) -> Option<&'s str> {
    document.setting(section, key).and_then(|span| source.get(span.from as usize..span.to as usize))
}

fn keys<'s>(source: &'s str, document: &'s Document, section: u32) -> impl Iterator<Item = &'s str> + 's {
    document.body(section).filter_map(move |(_, line)| match line.kind {
        xxmi_syntax::Kind::Entry { key, .. } => source.get(key.from as usize..key.to as usize).map(str::trim),
        _ => None,
    })
}

fn is_match(key: &str) -> bool {
    key.as_bytes().get(..6).is_some_and(|head| head.eq_ignore_ascii_case(b"match_"))
}

fn read_as(values: Vec<f64>) -> Reading {
    let mut among: Vec<f64> = Vec::new();
    for value in values {
        if !among.contains(&value) {
            among.push(value);
        }
    }
    match among[..] {
        [one] => Reading::Is(one),
        _ => Reading::Among(among),
    }
}

impl Lowered {
    /// The one value every override matching the hash `marked` tags it with, where they all tag it alike.
    pub fn marked(&self, marked: u64) -> Option<Value> {
        let mut values = self.tags.marks.iter().filter(|(hash, _)| *hash == marked).map(|(_, value)| *value);
        let value = values.next()?;
        values.all(|other| other == value).then_some(Value::Num(value))
    }

    /// The index ranges its sections match, each once, in the order the sections come.
    pub fn ranges(&self) -> Vec<Range> {
        let mut out: Vec<Range> = Vec::new();
        for range in self.sections.iter().filter_map(|s| s.range) {
            if !out.contains(&range) {
                out.push(range);
            }
        }
        out
    }

    /// The values its own sections tag shaders with, where a condition of it reads `ps`.
    pub fn shader_filters(&self) -> &[f64] {
        if self.shader_atom().is_some() { &self.tags.shaders } else { &[] }
    }

    /// The values its own sections tag shaders with that a condition compares `vs` with.
    pub fn vertex_filters(&self) -> Vec<f64> {
        self.tags.shaders.iter().copied().filter(|value| self.tags.tested.vertex.contains(value)).collect()
    }

    fn shader_atom(&self) -> Option<usize> {
        self.index.atoms.iter().position(|name| name.eq_ignore_ascii_case("ps"))
    }

    /// Whether a condition of it tests a pixel-stage register.
    pub fn reads_registers(&self) -> bool {
        self.index.atoms.iter().any(|name| unranged(name).is_some() || xxmi_facts::atoms::tests_look(name))
    }

    /// The pixel-stage constant buffer registers its conditions read, whose tags the sizes [`Facts`] holds settle.
    pub fn buffers_read(&self) -> Vec<u32> {
        self.registers_read(Held::Buffer)
    }

    /// The pixel-stage texture registers its conditions read, by tag or by format.
    pub fn textures_read(&self) -> Vec<u32> {
        self.registers_read(Held::Texture)
    }

    pub(crate) fn registers(&self) -> impl Iterator<Item = (Held, u32, bool)> + '_ {
        self.index.atoms.iter().filter_map(|name| register_of(name.split('@').next()?))
    }

    fn registers_read(&self, kind: Held) -> Vec<u32> {
        let mut read: Vec<u32> = self.registers().filter(|(held, ..)| *held == kind).map(|(_, at, _)| at).collect();
        read.sort_unstable();
        read.dedup();
        read
    }
}

/// Which of the sets of atoms' values a section reads, of `sets` sets: none entered first, then each of the program's
/// [`Lowered::ranges`].
pub fn set_of(program: &Lowered, at: usize, sets: usize) -> usize {
    let Some(range) = program.sections[at].range.filter(|_| sets > 1) else { return 0 };
    program.ranges().iter().position(|r| *r == range).map_or(0, |at| at + 1)
}

/// The hashes this ini's sections tag a texture by.
pub fn hash_tags(source: &str) -> std::collections::BTreeSet<u64> {
    if !source.as_bytes().windows(12).any(|word| word.eq_ignore_ascii_case(b"filter_index")) {
        return Default::default();
    }
    Tags::of(source, &Document::parse(source.as_bytes(), Origin::Included)).marks.into_iter().map(|(hash, _)| hash).collect()
}

pub(crate) fn tested(nodes: &[Node], atoms: &[String]) -> Tested {
    let held = |expr: Expr| match nodes[expr.0 as usize] {
        Node::Atom(slot) => held(&atoms[slot as usize]),
        _ => None,
    };
    let vertex = |expr: Expr| matches!(nodes[expr.0 as usize], Node::Atom(slot) if atoms[slot as usize].eq_ignore_ascii_case("vs"));
    let mut found = Tested::default();
    for node in nodes {
        let Node::Binary(_, left, right) = *node else { continue };
        for (side, other) in [(left, right), (right, left)] {
            if let (true, Some(number)) = (vertex(side), other.number(nodes)) {
                if !found.vertex.contains(&number) {
                    found.vertex.push(number);
                }
            }
            if let (Some(held), Some(number)) = (held(side), other.number(nodes)) {
                let list = match held {
                    Held::Texture => &mut found.textures,
                    Held::Buffer => &mut found.buffers,
                };
                if !list.contains(&number) {
                    list.push(number);
                }
            }
        }
    }
    found
}

impl Tags {
    pub(crate) fn of(source: &str, document: &Document) -> Self {
        let mut tags = Self::default();
        for (at, section) in document.sections().iter().enumerate() {
            if !matches!(section.fate, Fate::Kept | Fate::Merged { .. }) {
                continue;
            }
            let get = |key: &str| setting(source, document, at as u32, key);
            let Some(value) = filter(source, document, at as u32) else {
                continue;
            };
            if section.kind == SectionKind::TextureOverride {
                tags.marks.extend(get("hash").and_then(xxmi_syntax::value::hash).map(|hash| (hash, value)));
            }
            match section.kind {
                SectionKind::ShaderOverride | SectionKind::ShaderRegex => tags.shaders.push(value),
                SectionKind::TextureOverride => {
                    let hash = get("hash").map(xxmi_syntax::value::hash);
                    let matched = keys(source, document, at as u32).any(|key| is_match(key) && !key.eq_ignore_ascii_case("match_priority"));
                    if hash == Some(None) || (hash.is_none() && !matched) {
                        continue;
                    }
                    let lowered = |key: &str| get(key).map(|v| v.trim().to_ascii_lowercase());
                    let (kind, flags) = (lowered("match_type"), lowered("match_bind_flags"));
                    let (first, count) = (get("match_first_index").map(xxmi_syntax::value::draw_match), get("match_index_count").map(xxmi_syntax::value::draw_match));
                    let tag = |key: Option<Option<u32>>, open: bool| Tag {
                        first: first.flatten(),
                        count: count.flatten(),
                        key: key.flatten(),
                        open: open || [key.map(|k| k.is_some()), first.map(|f: Option<u32>| f.is_some()), count.map(|c: Option<u32>| c.is_some())].contains(&Some(false)),
                        hash: hash.flatten(),
                        priority: get("match_priority").and_then(|v| v.parse().ok()).unwrap_or(0),
                        value,
                    };
                    let buffer = matches!((kind.as_deref(), flags.as_deref()), (None, Some("constant_buffer")) | (Some("buffer"), None | Some("constant_buffer")));
                    if buffer || (kind.is_none() && hash.is_some()) {
                        let width = get("match_byte_width").map(|v| v.trim().parse().ok());
                        let described = hash.flatten().filter(|_| width.is_none()).and_then(|hash| crate::constant_buffer::bytes(u32::try_from(hash).ok()?));
                        tags.buffers.push(match described {
                            Some(bytes) => Tag { hash: None, ..tag(Some(Some(bytes)), false) },
                            None => tag(width, false),
                        });
                    }
                    if !buffer && kind.as_deref().is_none_or(|kind| kind == "texture2d") {
                        let format = get("match_format").map(|named| xxmi_syntax::expr::dxgi_format(named.as_bytes()).map(dxgi_family::typeless));
                        let unsettled = |key: &str| is_match(key) && !SETTLED.iter().any(|settled| key.eq_ignore_ascii_case(settled));
                        let bound_otherwise = flags.as_deref().is_some_and(|flags| flags != "shader_resource");
                        tags.textures.push(tag(format, bound_otherwise || keys(source, document, at as u32).any(unsettled)));
                    }
                }
                _ => {}
            }
        }
        tags
    }

    pub(crate) fn read(&self, under: &Tags, seen: &Facts, name: &str) -> Option<Value> {
        if is_shader(name) {
            return match (self.shaders.is_empty(), under.shader_base()) {
                (true, [one]) => Some(Value::Num(*one)),
                _ => None,
            };
        }
        match self.reading(under, seen, name)? {
            Reading::Is(value) => Some(Value::Num(value)),
            Reading::Among(values) => {
                let tested = self.tested.of(unqualified(name)?.0);
                values.iter().all(|value| !tested.contains(value)).then(|| Value::Num(values[0]))
            }
            Reading::Unknown => None,
        }
    }

    fn tagged(&self, held: Held) -> &[Tag] {
        match held {
            Held::Texture => &self.textures,
            Held::Buffer => &self.buffers,
        }
    }

    pub(crate) fn shader_base(&self) -> &[f64] {
        if self.shaders.is_empty() { &[0.0] } else { &self.shaders }
    }

    pub(crate) fn reading(&self, under: &Tags, seen: &Facts, name: &str) -> Option<Reading> {
        let (held, register, first, count, format) = unqualified(name)?;
        let Some(measure) = seen.measure(held, (first, count), register) else { return Some(Reading::Unknown) };
        if held == Held::Texture && measure == Texture::NONE {
            return Some(Reading::Is(0.0));
        }
        if format {
            let apart = |bound: &[Option<xxmi_facts::Bound>]| bound.iter().skip(1).flatten().any(|look| look.reads_apart(measure));
            if seen.look_binds((first, count), register).is_some_and(apart) {
                return Some(Reading::Unknown);
            }
            return Some(Reading::Is(f64::from(measure)));
        }
        let key = match held {
            Held::Texture => dxgi_family::typeless(measure),
            Held::Buffer => measure,
        };
        let meets = |tag: &&Tag| tag.reaches(first, count) && tag.key.is_none_or(|k| k == key);
        let tested = self.tested.of(held);
        let own = self.tagged(held).iter().map(|tag| (tag, true));
        let placed = |tag: &Tag| seen.placed(tag.hash.filter(|_| held == Held::Texture), (first, count), register);
        let mine: Vec<(&Tag, bool)> = own.chain(under.tagged(held).iter().map(|tag| (tag, false))).filter(|(tag, _)| meets(tag)).filter(|(tag, _)| tag.read_by(tested)).filter(|(tag, _)| placed(tag) != Some(false)).collect();
        let hashed: Vec<&Tag> = mine.iter().map(|(tag, _)| *tag).filter(|tag| tag.hash.is_some()).collect();
        if let [one, rest @ ..] = &hashed[..] {
            let settled = hashed.iter().all(|tag| !tag.open && placed(tag) == Some(true)) && rest.iter().all(|tag| tag.value == one.value);
            return Some(if settled { Reading::Is(one.value) } else { Reading::Unknown });
        }
        let mut levels: Vec<(i32, bool)> = mine.iter().map(|(tag, own)| (tag.priority, *own)).collect();
        levels.sort_unstable_by(|a, b| b.cmp(a));
        levels.dedup();
        let mut among: Vec<f64> = Vec::new();
        for at in levels {
            let level: Vec<&Tag> = mine.iter().filter(|(tag, own)| (tag.priority, *own) == at).map(|(tag, _)| *tag).collect();
            if let Some(settled) = level.iter().find(|tag| !tag.open) {
                if level.iter().any(|tag| tag.value != settled.value) {
                    return Some(Reading::Unknown);
                }
                among.push(settled.value);
                return Some(read_as(among));
            }
            among.extend(level.iter().map(|tag| tag.value));
        }
        among.push(0.0);
        Some(read_as(among))
    }
}

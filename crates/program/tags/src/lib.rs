// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What `ps-tN == <number>` and `ps == <number>` read: the `filter_index` an ini's own sections tag the draw's
//! textures and shader with.
//!
//! A `[TextureOverride*]` with a `filter_index` tags each texture its match keys describe: within a draw where it names
//! one (`match_first_index`, `match_index_count`), else wherever it is bound (WWMI's format filters), and `ps-tN` reads
//! the tag of the texture bound at that register, 0 where none matched. An ini uses it to learn which of a game's
//! shader layouts it is drawing under. Which format the game binds at a register is the game's fact, handed in as
//! [`Facts`]; without it the test is unknown, and the run takes both ways. A key the facts do not settle (a size, the
//! mips) leaves the tag open: the register reads one of several values, which the part's colour pass settles
//! (`xxmi-eval`'s conditions). A tag by hash is the texture's alone (`xxmi-program`'s `placed`), or that of every
//! constant buffer of the length its hash gives.
//!
//! A `[ShaderOverride*]` or `[ShaderRegex*]` with a `filter_index` tags the draws its shader makes, and `ps` reads
//! that tag. The ini's hashes are of the loader's game, not the one drawn, so which value holds in a part's colour pass
//! is left to `xxmi-eval`'s conditions, which read it from what the part's draws bind under each. A variable such a
//! section sets for its draw alone is that test too (`xxmi-program`'s `carried`).
//!
//! The framework's own inis tag too, and the loader matches every loaded ini's sections: its [`Filters`] lie under the
//! mod's tags, and a shader its sections tag reads its value where the mod's own tag none.

mod constant_buffer;

use xxmi_logic::expr::{Expr, Node, Op, Value};
use xxmi_syntax::{Document, Fate, Origin, SectionKind};

use xxmi_facts::atoms::{held, register_of, unqualified, Held};
use xxmi_facts::{Facts, Texture};

/// One section's tag of the textures, or the constant buffers, its match keys describe.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    /// The first index of the draw it is scoped to, where it names one.
    pub first: Option<u32>,
    /// That draw's index count.
    pub count: Option<u32>,
    /// The format family it matches, or a constant buffer's length in bytes.
    pub key: Option<u32>,
    /// Whether it matches by something no fact settles.
    pub open: bool,
    /// The hash it matches by.
    pub hash: Option<u64>,
    /// Its `match_priority`.
    pub priority: i32,
    /// Its `filter_index`, which a test of the register reads.
    pub value: f64,
}

impl Tag {
    /// Whether it may tag what a draw of this range binds, a range not known being any.
    pub fn reaches(&self, first: Option<u32>, count: Option<u32>) -> bool {
        self.first.is_none_or(|f| first.is_none_or(|first| first == f)) && self.count.is_none_or(|c| count.is_none_or(|count| count == c))
    }

    /// Whether a condition comparing with the numbers `tested` can tell it: a tag by hash only by its own value.
    pub fn read_by(&self, tested: &[f64]) -> bool {
        self.hash.is_none() || tested.contains(&self.value)
    }
}

/// Every tag an ini's sections declare, and the numbers its conditions compare them with once [`Tags::tested_by`] says
/// which those are: until then no tag by hash is read.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Tags {
    /// The tags of textures, in file order.
    pub textures: Vec<Tag>,
    /// The tags of constant buffers, in file order.
    pub buffers: Vec<Tag>,
    /// The values its sections tag shaders with.
    pub shaders: Vec<f64>,
    tested: Tested,
    marks: Vec<(u64, f64)>,
}

/// The numbers an ini's conditions compare the tags they read with, each once.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Tested {
    /// Those compared with a texture register.
    pub textures: Vec<f64>,
    /// Those compared with a constant buffer register.
    pub buffers: Vec<f64>,
    /// Those compared with `vs`.
    pub vertex: Vec<f64>,
    at: Vec<(u32, f64)>,
    loose: Vec<u32>,
}

impl Tested {
    /// Those compared with a register of the kind `held`.
    pub fn of(&self, held: Held) -> &[f64] {
        match held {
            Held::Texture => &self.textures,
            Held::Buffer => &self.buffers,
        }
    }
}

/// The tags a framework's own inis give shaders and textures, read as a mod's own are.
#[derive(Debug, Default)]
pub struct Filters(Tags);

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

    /// The tags themselves.
    pub fn tags(&self) -> &Tags {
        &self.0
    }

    /// The values its sections tag shaders with, a `ps ==` test of which reads the part's own pass.
    pub fn shaders(&self) -> &[f64] {
        &self.0.shaders
    }

    /// No inis' tags: what a mod is read under where its framework's inis tag nothing.
    pub const NONE: Self = Self(Tags { textures: Vec::new(), buffers: Vec::new(), shaders: Vec::new(), tested: Tested { textures: Vec::new(), buffers: Vec::new(), vertex: Vec::new(), at: Vec::new(), loose: Vec::new() }, marks: Vec::new() });

    /// The values a `ps ==` test reads where no section of the mod's own tags a shader: these tags' shaders, else 0.
    pub fn shader_base(&self) -> &[f64] {
        self.0.shader_base()
    }
}

/// What a register reads.
#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    /// This number.
    Is(f64),
    /// One of these.
    Among(Vec<f64>),
    /// What no fact tells.
    Unknown,
}

const SETTLED: [&str; 6] = ["match_format", "match_type", "match_bind_flags", "match_first_index", "match_index_count", "match_priority"];

fn is_shader(name: &str) -> bool {
    name.len() == 2 && name.ends_with('s') && name.as_bytes()[0].is_ascii_alphabetic()
}

/// The section's `filter_index`.
pub fn filter(source: &str, document: &Document, section: u32) -> Option<f64> {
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

/// The hashes this ini's sections tag a texture by.
pub fn hash_tags(source: &str) -> std::collections::BTreeSet<u64> {
    if !source.as_bytes().windows(12).any(|word| word.eq_ignore_ascii_case(b"filter_index")) {
        return Default::default();
    }
    Tags::of(source, &Document::parse(source.as_bytes(), Origin::Included)).marks.into_iter().map(|(hash, _)| hash).collect()
}

fn tested(nodes: &[Node], atoms: &[String]) -> Tested {
    let held = |expr: Expr| match nodes[expr.0 as usize] {
        Node::Atom(slot) => held(&atoms[slot as usize]),
        _ => None,
    };
    let register = |expr: Expr| match nodes[expr.0 as usize] {
        Node::Atom(slot) => register_of(atoms[slot as usize].split('@').next()?).filter(|(held, ..)| *held == Held::Texture).map(|(_, at, _)| at),
        _ => None,
    };
    let vertex = |expr: Expr| matches!(nodes[expr.0 as usize], Node::Atom(slot) if atoms[slot as usize].eq_ignore_ascii_case("vs"));
    let mut found = Tested::default();
    let mut open: Vec<u32> = (0..nodes.len() as u32).filter_map(|at| register(Expr(at))).collect();
    for node in nodes {
        let Node::Binary(op, left, right) = *node else { continue };
        for (side, other) in [(left, right), (right, left)] {
            if let (true, Some(number)) = (vertex(side), other.number(nodes)) {
                if !found.vertex.contains(&number) {
                    found.vertex.push(number);
                }
            }
            if let (Some(at), Some(number)) = (register(side), other.number(nodes)) {
                found.at.push((at, number));
                if matches!(op, Op::Eq | Op::Ne | Op::Same | Op::NotSame) {
                    open.iter().position(|&had| had == at).map(|had| open.swap_remove(had));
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
    found.loose = open;
    found
}

impl Tags {
    /// These tags as the conditions of `nodes` read them, `atoms` naming what those test.
    pub fn tested_by(mut self, nodes: &[Node], atoms: &[String]) -> Self {
        self.tested = tested(nodes, atoms);
        self
    }

    /// The numbers the ini's conditions compare these with.
    pub fn tested(&self) -> &Tested {
        &self.tested
    }

    /// The tags the sections of `document` declare.
    pub fn of(source: &str, document: &Document) -> Self {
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
                        priority: get("match_priority").map_or(0, xxmi_syntax::value::priority),
                        value,
                    };
                    let buffer = matches!((kind.as_deref(), flags.as_deref()), (None, Some("constant_buffer")) | (Some("buffer"), None | Some("constant_buffer")));
                    if buffer || (kind.is_none() && hash.is_some()) {
                        let width = get("match_byte_width").map(|v| v.trim().parse().ok());
                        let described = hash.flatten().filter(|_| width.is_none()).and_then(|hash| constant_buffer::bytes(u32::try_from(hash).ok()?));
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

    /// The one number the test `name` reads where the game binds `seen`, a framework's tags `under` these.
    pub fn read(&self, under: &Tags, seen: &Facts, name: &str) -> Option<Value> {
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

    /// The one value every override matching the hash `marked` tags it with, where they all tag it alike.
    pub fn marked(&self, marked: u64) -> Option<Value> {
        let mut values = self.marks.iter().filter(|(hash, _)| *hash == marked).map(|(_, value)| *value);
        let value = values.next()?;
        values.all(|other| other == value).then_some(Value::Num(value))
    }

    fn tagged(&self, held: Held) -> &[Tag] {
        match held {
            Held::Texture => &self.textures,
            Held::Buffer => &self.buffers,
        }
    }

    /// The values a shader reads where another ini's tags none: these, else 0.
    pub fn shader_base(&self) -> &[f64] {
        if self.shaders.is_empty() { &[0.0] } else { &self.shaders }
    }

    /// What the register `name` names reads where the game binds `seen`; none for a name of no register.
    pub fn reading(&self, under: &Tags, seen: &Facts, name: &str) -> Option<Reading> {
        let (held, register, first, count, format) = unqualified(name)?;
        let measure = seen.measure(held, (first, count), register);
        if held == Held::Texture && measure == Some(Texture::NONE) {
            return Some(Reading::Is(0.0));
        }
        if format {
            let Some(measure) = measure else { return Some(Reading::Unknown) };
            let apart = |bound: &[Option<xxmi_facts::Bound>]| bound.iter().skip(1).flatten().any(|look| look.reads_apart(measure));
            if seen.look_binds((first, count), register).is_some_and(apart) {
                return Some(Reading::Unknown);
            }
            return Some(Reading::Is(f64::from(measure)));
        }
        let key = measure.map(|measure| match held {
            Held::Texture => dxgi_family::typeless(measure),
            Held::Buffer => measure,
        });
        let meets = |tag: &&Tag| tag.reaches(first, count) && key.is_none_or(|key| tag.key.is_none_or(|k| k == key));
        let tested = self.tested.of(held);
        let own = self.tagged(held).iter().map(|tag| (tag, true));
        let placed = |tag: &Tag| seen.placed(tag.hash.filter(|_| held == Held::Texture), (first, count), register);
        let read: Vec<(&Tag, bool)> = own.chain(under.tagged(held).iter().map(|tag| (tag, false))).filter(|(tag, _)| meets(tag)).filter(|(tag, _)| tag.read_by(tested)).collect();
        let mine: Vec<(&Tag, bool)> = read.iter().copied().filter(|(tag, _)| placed(tag) != Some(false)).collect();
        let hashed: Vec<&Tag> = mine.iter().map(|(tag, _)| *tag).filter(|tag| tag.hash.is_some()).collect();
        if let [one, rest @ ..] = &hashed[..] {
            let settled = hashed.iter().all(|tag| !tag.open && placed(tag) == Some(true)) && rest.iter().all(|tag| tag.value == one.value);
            return Some(if settled { Reading::Is(one.value) } else { Reading::Unknown });
        }
        if key.is_none() {
            let here = |value: f64| self.tested.at.contains(&(register, value));
            let told = !self.tested.loose.contains(&register) && (mine.is_empty() || !here(0.0) && mine.iter().all(|(tag, _)| !here(tag.value)));
            return Some(if told && read.iter().any(|(tag, _)| tag.hash.is_some()) { Reading::Is(0.0) } else { Reading::Unknown });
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

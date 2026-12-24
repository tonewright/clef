// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's picture filters: what each `[Filter*]` states, what `@` and `->` read of one, and
//! the bindings a run keeps a draw's picture binds and its snapshot of the pixel shader's textures in.

use fx_hash::{FxMap, FxSet};
use xxmi_logic::expr::Value;
use xxmi_syntax::{Document, Fate, Register, SectionKind, Stage};

use crate::{Program, Stmt};

/// A filter's confidence where its `match_confidence` states none.
pub const DEFAULT_CONFIDENCE: f64 = 0.75;

/// A `[Filter*]` section: the picture a bind looks for among a draw's textures.
#[derive(Debug, Clone, PartialEq)]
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

    fn declares(&self) -> bool {
        self.dhash.is_some() || self.format.is_some() || self.confidence.is_some()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Pictures {
    filters: Vec<PictureFilter>,
    proxied: FxSet<String>,
    bound: bool,
}

/// The binding a draw's picture bind through the filter bound as `filter` is kept at: `ps-t[filterfoo]`.
pub fn pictured(filter: &str) -> String {
    format!("ps-t[{filter}]")
}

/// The filter a binding [`pictured`] names keeps the picture binds of; none for any other binding.
pub fn picture_of(binding: &str) -> Option<&str> {
    binding.strip_prefix("ps-t[")?.strip_suffix(']').filter(|filter| SectionKind::of(filter.as_bytes()) == SectionKind::Filter)
}

/// The name a binding of an ini of `namespace` goes by across its load set: a resource or a filter, and a filter's
/// picture binds, one a namespace; a slot's name as it is.
pub fn across(namespace: Option<&str>, binding: &str) -> String {
    if let Some(filter) = picture_of(binding) {
        return pictured(&across(namespace, filter));
    }
    match (namespace, SectionKind::split(binding)) {
        (Some(space), (_, rest)) if holds_itself(binding) && !rest.starts_with('\\') => xxmi_syntax::link::registered(binding, space),
        _ => binding.to_string(),
    }
}

pub(crate) const SNAPSHOT: &str = "snapshot";

pub(crate) fn snapshot_of(slot: &str) -> String {
    format!("{SNAPSHOT} {slot}")
}

/// Whether a binding holds itself until a line binds it: a resource, a pool read as its instance's slot, or a filter,
/// which stands for itself until made to stand for another.
pub fn holds_itself(binding: &str) -> bool {
    match SectionKind::of(binding.as_bytes()) {
        SectionKind::Resource | SectionKind::Filter => true,
        SectionKind::Pool => !binding.contains('['),
        _ => false,
    }
}

/// Whether a binding is one the game binds afresh in every override it enters: a slot, or a picture filter's slots.
pub fn reset_on_entry(binding: &str) -> bool {
    !holds_itself(binding) && !binding.starts_with(SNAPSHOT)
}

/// Where a run keeps a draw's snapshot and picture binds, by the cells it holds the bindings in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PictureCells {
    /// The cell of the snapshot flag.
    pub flag: Option<usize>,
    /// Each `ps-t` register's cell and the cell its snapshot is kept in, by register cell.
    pub saved: Vec<(usize, usize)>,
    /// Each filter's cell and the cell its picture binds are kept at, by filter cell.
    pub pictures: Vec<(usize, usize)>,
}

impl PictureCells {
    /// Found among `cells`, each binding's cell and its name across the load set ([`across`]).
    pub fn of<'a>(cells: impl Iterator<Item = (usize, &'a str)>) -> Self {
        let by_name: FxMap<&str, usize> = cells.map(|(cell, name)| (name, cell)).collect();
        let saved_of = |name: &str| Some(*by_name.get(name.strip_prefix(SNAPSHOT)?.strip_prefix(' ')?)?);
        let mut saved: Vec<(usize, usize)> = by_name.iter().filter_map(|(name, &cell)| Some((saved_of(name)?, cell))).collect();
        let filter = |name: &str| SectionKind::of(name.as_bytes()) == SectionKind::Filter;
        let found = by_name.iter().filter(|(name, _)| filter(name));
        let mut pictures: Vec<(usize, usize)> = found.filter_map(|(name, &cell)| Some((cell, *by_name.get(pictured(name).as_str())?))).collect();
        saved.sort_unstable();
        pictures.sort_unstable();
        Self { flag: by_name.get(SNAPSHOT).copied(), saved, pictures }
    }

    /// The cell a picture bind through the filter in `filter` is kept at.
    pub fn picture(&self, filter: usize) -> Option<usize> {
        self.pictures.binary_search_by_key(&filter, |&(at, _)| at).ok().map(|at| self.pictures[at].1)
    }
}

pub(crate) fn add_snapshot(bindings: &mut Vec<String>) {
    if !bindings.iter().any(|binding| binding == SNAPSHOT) {
        return;
    }
    let pixel = |binding: &String| matches!(xxmi_syntax::slot(binding), Some((Register::Texture(Stage::Pixel), Some(_))));
    let saved: Vec<String> = bindings.iter().filter(|binding| pixel(binding)).map(|slot| snapshot_of(slot)).collect();
    for one in saved {
        if !bindings.contains(&one) {
            bindings.push(one);
        }
    }
}

pub(crate) fn read(source: &str, document: &Document, program: &Program) -> Pictures {
    let setting = |at: u32, key: &str| document.setting(at, key).and_then(|span| source.get(span.from as usize..span.to as usize)).map(str::trim);
    let filters = document.sections().iter().enumerate().filter(|(_, section)| section.kind == SectionKind::Filter && section.fate == Fate::Kept);
    let filters = filters.map(|(at, section)| {
        let at = at as u32;
        let dhash = setting(at, "match_dhash").and_then(|value| u64::from_str_radix(value.trim_start_matches("0x"), 16).ok());
        let format = setting(at, "match_format").and_then(|value| xxmi_syntax::expr::dxgi_format(value.as_bytes()));
        let confidence = setting(at, "match_confidence").and_then(|value| value.parse::<f64>().ok());
        PictureFilter { section: source[section.name.from as usize..section.name.to as usize].trim().to_ascii_lowercase(), dhash, format, confidence }
    });
    let mut proxied = FxSet::default();
    let bindings = &program.index.bindings;
    program.sections.iter().for_each(|section| bound(&section.body, &mut |to| {
        if SectionKind::of(bindings[to as usize].as_bytes()) == SectionKind::Filter {
            proxied.insert(bindings[to as usize].clone());
        }
    }));
    Pictures { filters: filters.collect(), proxied, bound: bindings.iter().any(|binding| binding == SNAPSHOT) }
}

fn bound(body: &[Stmt], seen: &mut dyn FnMut(u32)) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, inner)| bound(inner, seen)),
            Stmt::Bind { to, .. } => seen(*to),
            _ => {}
        }
    }
}

impl Program {
    /// Whether a line binds a picture or saves or restores a draw's textures, so a run keeps cells for them.
    pub fn binds_pictures(&self) -> bool {
        self.pictures.bound
    }

    /// Every `[Filter*]` the ini declares, in file order.
    pub fn picture_filters(&self) -> &[PictureFilter] {
        &self.pictures.filters
    }

    /// What `@FilterFoo`, `FilterFoo->Format` or `FilterFoo->Confidence`, as the atom `name`, reads: a filter's own
    /// fields, unknown where a line makes it stand for another; none for an atom of no filter the ini declares.
    pub fn picture_atom(&self, name: &str) -> Option<Value> {
        let (filter, read) = match name.strip_prefix('@') {
            Some(filter) => (filter, None),
            None => name.split_once("->").map(|(filter, read)| (filter, Some(read)))?,
        };
        let at = self.pictures.filters.iter().position(|one| one.section == filter)?;
        let one = &self.pictures.filters[at];
        if self.pictures.proxied.contains(filter) {
            return Some(Value::Unknown);
        }
        let number = match read {
            None if one.declares() => at as f64 + 1.0,
            None => 0.0,
            Some("format") => f64::from(one.format.unwrap_or(0)),
            Some("confidence") => one.required(),
            Some(_) => return Some(Value::Unknown),
        };
        Some(Value::Num(number))
    }
}

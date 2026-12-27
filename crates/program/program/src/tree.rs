// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A [`Program`] lowered from the loader's own reading of the file: the sections it keeps, the
//! statements it accepts and the blocks its `if`s make, from `xxmi-syntax`. What is lowered here is
//! meaning — slots, the lines that show, the calls — never where a line starts or what it says.

use fx_hash::FxMap;
use xxmi_syntax::{statement::{self, Draw, Part, Phase, Statement}, Document, Fate, Flow, Kind, Names, Node as Syntax, Nodes, Origin, Register, SectionKind, Span, Stage, Unary};

use xxmi_logic::expr::{self, Expr, Names as _, Node};
use super::names::{plain, Namer};
use super::program::{finish, Index, Key, Lowered, Program, Section, Source, Stmt};
use crate::{ToggleKind, NESTED};

mod pictured;

impl Program {
    /// Read one ini. Lines are numbered from zero, after a byte-order mark, the
    /// way `xxmi-ini`'s `draws` numbers them.
    pub fn read(source: &str) -> Self {
        read(source, &xxmi_syntax::Optimistic)
    }

    /// A mod's inis, each read the way the loader reads it beside the others and what `registries` hold, in
    /// order. `inis` are each one's path relative to the loader's folder, and its text.
    pub fn read_beside(registries: &[&xxmi_syntax::link::Registry], inis: &[(&str, &str)]) -> Vec<Self> {
        read_beside(registries, inis)
    }
}

/// Read one ini the way the loader reads it, with `names` answering what else is loaded beside it.
pub(super) fn read(source: &str, names: &dyn Names) -> Program {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    read_document(source, &Document::parse(source.as_bytes(), Origin::Included), names)
}

/// See [`Program::read_beside`].
pub(super) fn read_beside(registries: &[&xxmi_syntax::link::Registry], inis: &[(&str, &str)]) -> Vec<Program> {
    use xxmi_syntax::link::{Beside, File, LoadSet};
    let sources: Vec<&str> = inis.iter().map(|(_, text)| text.strip_prefix('\u{feff}').unwrap_or(text)).collect();
    let files = inis
        .iter()
        .zip(&sources)
        .map(|((path, _), source)| File { path: (*path).to_string(), document: Document::parse(source.as_bytes(), Origin::Included), origin: Origin::Included })
        .collect();
    let set = LoadSet::new(files);
    sources
        .iter()
        .enumerate()
        .map(|(at, source)| read_document(source, &set.files()[at].document, &Beside { own: set.resolver(at as u32), registries }))
        .collect()
}

/// [`Program::read`], over a document already parsed from `source`, which starts after any byte-order mark, with `names`
/// answering what else is loaded beside it.
pub fn read_document(source: &str, document: &Document, names: &dyn Names) -> Program {
    let text = |span: Span| &source[span.from as usize..span.to as usize];

    let namespace = xxmi_syntax::namespace::of_document(document);
    let mut keys: Vec<u32> = Vec::new();
    let mut merged: Vec<(u32, u32)> = Vec::new();
    let mut order: Vec<u32> = Vec::new();
    let mut constants = None;
    let mut spelled: FxMap<String, String> = FxMap::default();
    for (at, section) in document.sections().iter().enumerate() {
        let at = at as u32;
        let name = document.text(section.name);
        let written = text(section.name).trim();
        if written.bytes().any(|b| b.is_ascii_uppercase()) {
            spelled.insert(written.to_ascii_lowercase(), written.to_string());
        }
        match section.fate {
            Fate::Kept if section.kind == SectionKind::Key => keys.push(at),
            Fate::Kept if section.kind.reads_as_list(name) => {
                if section.kind == SectionKind::Constants {
                    constants = Some(at);
                }
                order.push(at);
            }
            Fate::Merged { into } if section.kind.reads_as_list(name) => merged.push((into, at)),
            _ => {}
        }
    }
    let parts = |at: u32| -> Vec<Part> {
        std::iter::once(at)
            .chain(merged.iter().filter(|(into, _)| *into == at).map(|(_, section)| *section))
            .map(|section| Part { document, section, names })
            .collect()
    };

    // `[Constants]` first, wherever it stands: a namespaced file's own names are the ones it declares there, and
    // a section above it already reads them in that namespace.
    let mut namer = Namer { namespace, presence_unset: !sets_presence(source, document), ..Namer::default() };
    let mut list = statement::List::default();
    let mut declarations = None;
    if let Some(at) = constants {
        let mut read = statement::List::default();
        statement::read_parts_into(&parts(at), &mut read);
        for line in &read.lines {
            if let Statement::Global { name, .. } = line.statement {
                namer.declared.insert(bare(text(name)));
            }
        }
        declarations = Some(read);
    }
    namer.declared.extend(names.namespace_globals());
    namer.pressed = keys.iter().flat_map(|&at| document.body(at)).filter_map(|(_, line)| match line.kind {
        Kind::Entry { key, .. } if text(key).trim().starts_with('$') => Some(bare(xxmi_syntax::namespace::bare(text(key).trim()))),
        _ => None,
    }).collect();

    let mut program = Lowered { declared: document.declared_namespace().map(|value| String::from_utf8_lossy(value).into_owned()), ..Lowered::default() };
    let mut index = Index { lines: vec![u32::MAX; document.lines().len()], spelled, ..Index::default() };
    let mut targets: Vec<Option<String>> = Vec::new();
    let mut persist: FxMap<usize, bool> = FxMap::default();
    let mut scratch = Nodes::default();
    for at in order {
        let name = text(document.sections()[at as usize].name).to_ascii_lowercase();
        let kind = document.sections()[at as usize].kind;
        match declarations.take().filter(|_| Some(at) == constants) {
            Some(read) => list = read,
            None => statement::read_parts_into(&parts(at), &mut list),
        }
        let mut locals: Vec<String> = Vec::new();
        for line in &list.lines {
            if let Some(layout) = super::layout::read(&line.statement, &|span| text(span).to_string()) {
                program.layouts.push((program.sections.len(), layout));
            }
            if let Statement::Local { name, .. } = line.statement {
                let bare = bare(text(name));
                if !locals.contains(&bare) {
                    locals.push(bare);
                }
            }
        }
        namer.section.clone_from(&name);
        namer.range = crate::filters::range(source, document, at);
        namer.has_locals = !locals.is_empty();
        if namer.has_locals {
            namer.locals.insert(name.clone(), locals.iter().cloned().collect());
        }
        let mut lower = Lower {
            source,
            document,
            list: &list,
            namer: &mut namer,
            index: &mut index,
            targets: &mut targets,
            persist: &mut persist,
            scratch: &mut scratch,
            declared: Vec::new(),
            level: 0,
        };
        let spelled = if kind == SectionKind::TextureOverride { SectionKind::split(text(document.sections()[at as usize].name)).1.to_string() } else { String::new() };
        let matched = match kind {
            SectionKind::ShaderRegex => crate::matched::pattern(document, &name).map(|pattern| format!("{};pattern={pattern}", crate::matched::matched(source, document, at, &list))),
            kind => kind.is_override().then(|| crate::matched::matched(source, document, at, &list)),
        };
        let mut at = 0;
        let lines = lower.block(&mut at, list.flow.len());
        let mut body = std::mem::take(&mut lower.declared);
        body.extend(lines);
        let component = xxmi_syntax::numbered_part(&name).is_some();
        let geometry = component || Stmt::any(&body, &|s| matches!(s, Stmt::Line { draws: true, .. }));
        let shaped = component || Stmt::any(&body, &|s| matches!(s, Stmt::Line { ranged: true, .. }));
        let shows = geometry || Stmt::any(&body, &|s| matches!(s, Stmt::Line { shows: true, .. }));
        let computes = kind == SectionKind::CustomShader && Stmt::any(&body, &|s| matches!(s, Stmt::Dispatch { .. }));
        let locals = locals.iter().map(|l| namer.local(l)).collect();
        let shading = match kind == SectionKind::CustomShader && !computes {
            true => crate::passes::shading(&list, &text),
            false => Vec::new(),
        };
        let (described, cleared) = match kind == SectionKind::CustomShader {
            true => crate::passes::shaped_and_cleared(&list, &text, &mut namer),
            false => (Vec::new(), Vec::new()),
        };
        index.sections.insert(name.clone(), program.sections.len());
        program.sections.push(Section { name, kind, body, shows, geometry, shaped, computes, shading, locals, range: namer.range, matched, spelled, described, cleared });
    }
    for at in keys {
        let name = text(document.sections()[at as usize].name).to_ascii_lowercase();
        namer.section.clone_from(&name);
        namer.range = None;
        namer.has_locals = false;
        let mut key = Key {
            name: text(document.sections()[at as usize].name).to_string(),
            section: name,
            keys: Vec::new(),
            back: Vec::new(),
            kind: ToggleKind::default(),
            wrap: true,
            smart: true,
            conditions: Vec::new(),
            lists: Vec::new(),
            unread: Vec::new(),
            glides: false,
            runs: Vec::new(),
            away: Vec::new(),
            targets: Vec::new(),
            timed: 0,
        };
        let entries: Vec<(Span, Span)> = document
            .body(at)
            .filter_map(|(_, line)| match line.kind {
                Kind::Entry { key: left, value } => Some((left, value)),
                _ => None,
            })
            .collect();
        let spelled: Vec<(&str, &str)> = entries.iter().map(|(left, value)| (text(*left), text(*value))).collect();
        super::program::key_settings(&mut key, &spelled);
        let mut stated = false;
        for &(left, value) in &entries {
            if !text(left).trim().eq_ignore_ascii_case("condition") {
                let written = text(left).trim().starts_with('$') || xxmi_syntax::ini_param(text(left).trim().as_bytes());
                let single = (written && key.kind != ToggleKind::Cycle).then(|| float_setting(document.source(), value, names, &mut namer, &mut scratch)).flatten();
                super::program::key_line(&mut key, text(left), text(value), single, &mut namer);
            } else if !stated {
                stated = true;
                let spans = match key.kind {
                    ToggleKind::Cycle => xxmi_cycle::entries(text(value)).into_iter().map(|one| within(value, text(value), one)).collect(),
                    _ => vec![Span { to: text(value).char_indices().nth(CONDITION).map_or(value.to, |(cut, _)| value.from + cut as u32), ..value }],
                };
                key.conditions = spans.into_iter().map(|span| (span.from < span.to).then(|| key_condition(document.source(), span, names, &mut namer, &mut scratch)).flatten()).collect();
            }
        }
        program.keys.push(key);
    }
    // Every pass after this one reads a held identity only in its rewritten form.
    crate::identities::held(&program, &mut namer);
    crate::pools::settle(&mut program, &mut namer, (&mut index, &mut targets), document);
    crate::carried::carried(&mut program, &mut namer, source, document);
    crate::tested::tested(&mut program, &mut namer);
    crate::gated::gated(&mut program, &namer);
    crate::latched::latched(&mut program, &mut namer);
    program.tags = crate::filters::Tags::of(source, document);
    let empty = |name: &str| xxmi_syntax::resource_named(document, name).is_some_and(|declared| declared == xxmi_syntax::Resource::default());
    let mut program = finish(program, index, namer, &targets, persist, &empty);
    crate::instance::pooled(&mut program, document);
    crate::passes::read(&mut program);
    crate::fed::read(&mut program);
    crate::rendered::unbound(&mut program);
    crate::composed::read(&mut program);
    program.pictures = crate::pictures::read(source, document, &program);
    program.tags.tested = crate::filters::tested(&program.nodes, &program.index.atoms);
    program.starts = crate::starts::started(program.section("constants").map_or(&[][..], |at| &program.sections[at].body[..]), &program.nodes);
    program.checks = crate::checked::checks(&program);
    program.into()
}

fn sets_presence(source: &str, document: &Document) -> bool {
    let text = |span: Span| &source[span.from as usize..span.to as usize];
    (0..document.sections().len() as u32).flat_map(|at| document.body(at)).any(|(_, line)| match line.kind {
        Kind::Entry { key, value } => text(key).split_whitespace().last().is_some_and(presence) && text(value).trim() != "0",
        _ => false,
    })
}

/// Whether `variable`, in any namespace, is the flag XXMI's exporter has a mod's draws set while the game draws what
/// they replace.
pub fn presence(variable: &str) -> bool {
    xxmi_syntax::namespace::bare(variable).trim_start_matches('$').eq_ignore_ascii_case("object_detected")
}

fn float_setting(source: &[u8], value: Span, names: &dyn Names, namer: &mut Namer, scratch: &mut Nodes) -> Option<f64> {
    let whole = std::str::from_utf8(&source[value.from as usize..value.to as usize]).ok()?.trim();
    if let Some(number) = whole.parse::<f64>().ok().filter(|n| n.is_finite()) {
        return Some(number);
    }
    let expr = key_condition(source, value, names, namer, scratch)?;
    let atoms = vec![xxmi_logic::expr::Value::Unknown; namer.atom_names.len()];
    match xxmi_logic::expr::eval(&namer.nodes, expr, &|_| xxmi_logic::expr::Value::Unknown, &atoms) {
        xxmi_logic::expr::Value::Num(n) if n.is_finite() => Some(n),
        _ => None,
    }
}

/// Where `part`, a slice of `whole`, the text of `span`, lies in the source.
fn within(span: Span, whole: &str, part: &str) -> Span {
    let from = span.from + (part.as_ptr() as usize - whole.as_ptr() as usize) as u32;
    Span { from, to: from + part.len() as u32 }
}

// The loader reads a condition that is not a cycle's into a buffer of MAX_PATH.
const CONDITION: usize = 259;

/// A `[Key*]` section's `condition`, parsed as the loader parses it; `None` where it refuses the expression.
pub(super) fn key_condition(source: &[u8], value: Span, names: &dyn Names, namer: &mut Namer, scratch: &mut Nodes) -> Option<Expr> {
    let context = xxmi_syntax::Context { source, names, locals: None };
    let root = xxmi_syntax::expr::parse(&context, value, scratch).ok()?;
    Some(lower(scratch, root, source, namer, 0))
}

/// Whether a copy destination holds what a draw reads or writes as content: the index buffer, a vertex buffer, a
/// texture or unordered-access register of any stage, a render target, or a custom resource. `Lower::bind` reads
/// `this`, a check's target, and a constant buffer a resource of the mod's is bound at.
fn carries_content(destination: &str, held: Option<(Register, Option<u32>)>) -> bool {
    match held {
        Some((held, Some(_))) => matches!(held, Register::Index | Register::Vertex | Register::Texture(_) | Register::Unordered(_) | Register::Output | Register::Depth),
        Some(_) => false,
        None => matches!(SectionKind::split(destination.trim()), (SectionKind::Resource, rest) if !rest.is_empty()),
    }
}

/// A declared name, lowercased, without its `$` and past nothing but letters, digits and `_`.
fn bare(name: &str) -> String {
    name.trim_start_matches('$').bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').map(|b| char::from(b.to_ascii_lowercase())).collect()
}

struct Lower<'a, 's> {
    source: &'s str,
    document: &'a Document<'s>,
    list: &'a statement::List,
    namer: &'a mut Namer,
    index: &'a mut Index,
    targets: &'a mut Vec<Option<String>>,
    persist: &'a mut FxMap<usize, bool>,
    /// Where a `[Constants]` initialiser is parsed, the loader having found it static.
    scratch: &'a mut Nodes,
    /// The globals, which the loader declares before it runs a line, a repeat dropped.
    declared: Vec<Stmt>,
    level: usize,
}

impl<'s> Lower<'_, 's> {
    fn text(&self, span: Span) -> &'s str {
        &self.source[span.from as usize..span.to as usize]
    }

    /// `count` entries of the flow from `at`, as the statements they hold.
    fn block(&mut self, at: &mut usize, count: usize) -> Vec<Stmt> {
        let end = *at + count;
        let mut body = Vec::new();
        while *at < end {
            let entry = self.list.flow[*at];
            *at += 1;
            match entry {
                Flow::Line(line) => {
                    body.extend(self.bind(line));
                    body.extend(self.pictured(line));
                    match self.list.lines[line as usize].statement {
                        Statement::Global { .. } => {
                            let declared = self.statement(line);
                            self.declared.extend(declared);
                        }
                        _ => body.extend(self.statement(line)),
                    }
                }
                Flow::If { end: None, .. } | Flow::Split(_) | Flow::Else(_) => {}
                Flow::If { head, then, otherwise, end: Some(end) } => body.push(self.branch(head, then, otherwise, end, at)),
            }
        }
        body
    }

    /// An `if` and its arms, an `elif` chain flattened into the arms of the `if` it continues.
    fn branch(&mut self, head: u32, then: u32, otherwise: u32, end: u32, at: &mut usize) -> Stmt {
        self.level += 1;
        if self.level > NESTED {
            xxmi_logic::give_up();
        }
        let condition = match self.list.lines[head as usize].statement {
            Statement::If(e) | Statement::ElseIf(e) => self.expression(e),
            _ => expr::unreadable(self.namer),
        };
        let mut arms = vec![(Some(condition), self.block(at, then as usize))];
        // A `Split` right after the `then` entries is this `if`'s only when it stands before its `endif`: an `if`
        // closing at the end of an outer branch is followed by the outer one's.
        if matches!(self.list.flow.get(*at), Some(Flow::Split(line)) if *line < end) {
            *at += 1;
            let chained = matches!(
                self.list.flow.get(*at),
                Some(Flow::If { head, .. }) if matches!(self.list.lines[*head as usize].statement, Statement::ElseIf(_))
            );
            let mut rest = self.block(at, otherwise as usize);
            match rest.pop() {
                Some(Stmt::If(more)) if chained && rest.is_empty() => arms.extend(more),
                Some(last) => {
                    rest.push(last);
                    arms.push((None, rest));
                }
                None => arms.push((None, rest)),
            }
        }
        if !self.pressed(&arms) {
            arms.iter_mut().for_each(|(_, body)| crate::permuted::unmoved(body, &self.namer.binding_names));
        }
        self.level -= 1;
        Stmt::If(arms)
    }

    // Whether a key alone picks the arm: what it moves is moved for the player, and not another shader's layout.
    fn pressed(&self, arms: &[(Option<Expr>, Vec<Stmt>)]) -> bool {
        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
        arms.iter().filter_map(|(when, _)| *when).for_each(|when| xxmi_logic::expr::reads(&self.namer.nodes, when, &mut slots, &mut atoms));
        atoms.is_empty() && slots.iter().any(|&slot| self.namer.pressed.contains(xxmi_syntax::namespace::bare(&self.namer.names[slot])))
    }

    fn statement(&mut self, at: u32) -> Option<Stmt> {
        let line = self.list.lines[at as usize];
        let post = line.phase == Phase::Post;
        let (stmt, target): (Stmt, Option<String>) = match line.statement {
            Statement::Assign { target, value, local } => {
                let slot = self.named(target, local);
                let value = Some(self.expression(value));
                (Stmt::Set { slot, value, post, id: 0 }, None)
            }
            Statement::Local { name, value } => {
                let slot = self.named(name, true);
                let value = Some(match value {
                    Some(v) => self.expression(v),
                    None => expr::number(self.namer, 0.0),
                });
                (Stmt::Set { slot, value, post, id: 0 }, None)
            }
            Statement::Global { name, value, persist, .. } => {
                let slot = self.named(name, false);
                if self.persist.contains_key(&slot) {
                    return None;
                }
                self.persist.insert(slot, persist);
                let value = Some(match value {
                    Some(span) => self.initialiser(span),
                    None => expr::number(self.namer, 0.0),
                });
                (Stmt::Set { slot, value, post, id: 0 }, None)
            }
            Statement::PoolAssign { destination, value } => {
                let Some(slot) = crate::pools::write(self.text(destination), self.index.statements, self.namer) else {
                    if let Syntax::Variable(_) | Syntax::Local(_) = self.list.nodes.get(value) {
                        crate::pools::unread(self.text(destination), self.expression(value).0, self.namer);
                    }
                    return None;
                };
                (Stmt::Set { slot, value: Some(self.expression(value)), post, id: 0 }, None)
            }
            Statement::IniParam { param, value } => {
                let slot = self.namer.parameter(self.text(param));
                (Stmt::Set { slot, value: Some(self.expression(value)), post, id: 0 }, None)
            }
            Statement::Run { target, referent } => {
                let split = line.phase == Phase::Default && referent == xxmi_syntax::Referent::CommandList;
                (Stmt::Run { to: None, post, split, id: 0 }, Some(self.text(target).to_ascii_lowercase()))
            }
            Statement::Setting { key, .. } if self.text(key).eq_ignore_ascii_case("match_first_index") => {
                (Stmt::Line { post, id: 0, shows: true, draws: true, ranged: true }, None)
            }
            Statement::Draw { call: Draw::Dispatch | Draw::DispatchIndirect, .. } => (Stmt::Dispatch { post, id: 0 }, None),
            Statement::Draw { call, arguments, .. } => {
                let [count, first, ..] = arguments.values;
                if call == Draw::DrawIndexed && arguments.count >= 2 && [count, first].iter().any(|&arg| !matches!(self.list.nodes.get(arg), Syntax::Number { .. })) {
                    let range = [self.expression(count), self.expression(first)];
                    self.index.ranged.insert(self.index.statements as u32, range);
                }
                if matches!(call, Draw::Draw | Draw::DrawInstanced) {
                    self.index.unbuffered.insert(self.index.statements as u32);
                }
                (Stmt::Line { post, id: 0, shows: true, draws: true, ranged: false }, None)
            }
            Statement::Copy { destination, .. } => {
                let key = self.text(destination);
                let shows = key.eq_ignore_ascii_case("this")
                    || matches!(xxmi_syntax::slot(key), Some((Register::Texture(Stage::Pixel), _)))
                    || (key.get(..9).is_some_and(|h| h.eq_ignore_ascii_case("resource\\"))
                        && crate::role::declared_role(self.unphased(at)).is_some());
                if !shows && !matches!(xxmi_syntax::slot(key), Some((Register::Index, _))) {
                    return None;
                }
                (Stmt::Line { post, id: 0, shows, draws: false, ranged: false }, None)
            }
            Statement::CheckTextureOverride { target } => {
                let target = self.text(target).trim();
                (Stmt::Check { target: self.namer.binding(&plain(target, xxmi_syntax::slot(target))), post, id: 0 }, None)
            }
            Statement::Picture { .. } => (Stmt::Line { post, id: 0, shows: true, draws: false, ranged: false }, None),
            Statement::Skip => (Stmt::Line { post, id: 0, shows: false, draws: false, ranged: false }, None),
            _ => return None,
        };
        let id = self.index.number(matches!(stmt, Stmt::Line { shows: true, .. }), matches!(stmt, Stmt::Line { draws: true, ranged: false, .. }));
        if let Some(slot) = self.index.lines.get_mut(line.line as usize) {
            *slot = id as u32;
        }
        self.targets.push(target);
        Some(match stmt {
            Stmt::Set { slot, value, post, .. } => Stmt::Set { slot, value, post, id },
            Stmt::Run { to, post, split, .. } => Stmt::Run { to, post, split, id },
            Stmt::Line { post, shows, draws, ranged, .. } => Stmt::Line { post, id, shows, draws, ranged },
            Stmt::Dispatch { post, .. } => Stmt::Dispatch { post, id },
            Stmt::Check { target, post, .. } => Stmt::Check { target, post, id },
            other => other,
        })
    }

    /// A copy into a slot or a resource, as what it binds. A `copy_desc` takes a description and no content, so it
    /// binds nothing.
    fn bind(&mut self, at: u32) -> Option<Stmt> {
        const UNLESS_NULL: u16 = 0b100;
        let line = self.list.lines[at as usize];
        let Statement::Copy { destination, source, options } = line.statement else { return None };
        if statement::hands(options) == statement::Hands::Description {
            return None;
        }
        let destination = self.text(destination);
        let held = xxmi_syntax::slot(destination);
        let source = self.text(source);
        let constants = |held: Option<(Register, Option<u32>)>| matches!(held, Some((Register::Constants(_), Some(_))));
        let pooled = xxmi_syntax::pool_slot(source).is_some();
        let bound = constants(held) && (xxmi_syntax::is_resource(source.trim()) || source.trim().eq_ignore_ascii_case("null") || constants(xxmi_syntax::slot(source.trim())) || pooled);
        let this = destination.trim().eq_ignore_ascii_case("this");
        if !this && !carries_content(destination, held) && !bound && !(xxmi_syntax::pool_slot(destination).is_some() && (pooled || xxmi_syntax::is_resource(source.trim()))) {
            return None;
        }
        let to = self.namer.binding(&plain(destination, held));
        if this {
            self.index.this = Some(to);
        }
        let source = plain(source, xxmi_syntax::slot(source));
        let from = if source.eq_ignore_ascii_case("null") { Source::Null } else if pooled && constants(held) { Source::Pool(self.namer.binding(&source)) } else { Source::Binding(self.namer.binding(&source)) };
        Some(Stmt::Bind { to, from, unless_null: options & UNLESS_NULL != 0, post: line.phase == Phase::Post })
    }

    /// A line's text past the `pre` or `post` it opens with.
    fn unphased(&self, at: u32) -> &'s str {
        let line = self.list.lines[at as usize];
        xxmi_syntax::statement::unphased(self.text(self.document.lines()[line.line as usize].text))
    }

    fn named(&mut self, name: Span, local: bool) -> usize {
        self.namer.named(self.text(name).trim_start_matches('$'), local)
    }

    /// A `[Constants]` initialiser, which the loader has already found static.
    fn initialiser(&mut self, span: Span) -> Expr {
        let context = xxmi_syntax::Context { source: self.document.source(), names: &xxmi_syntax::Optimistic, locals: None };
        match xxmi_syntax::expr::parse(&context, span, self.scratch) {
            Ok(root) => lower(self.scratch, root, self.document.source(), self.namer, 0),
            Err(_) => expr::unreadable(self.namer),
        }
    }

    fn expression(&mut self, root: xxmi_syntax::Expr) -> Expr {
        lower(&self.list.nodes, root, self.document.source(), self.namer, 0)
    }
}

/// A syntax expression as the evaluator's nodes, every operator the loader's own. A number keeps the text it was
/// written as, so a value written back reads as written; the operators compute in the loader's f32.
fn lower(nodes: &Nodes, root: xxmi_syntax::Expr, source: &[u8], namer: &mut Namer, level: usize) -> Expr {
    if level > NESTED {
        xxmi_logic::give_up();
    }
    let text = |span: Span| std::str::from_utf8(span.of(source)).unwrap_or("");
    let node = match nodes.get(root) {
        Syntax::Number { at, value } => Node::Num(text(at).parse::<f64>().unwrap_or(f64::from(value))),
        Syntax::Variable(span) if namer.presence_unset && presence(text(span)) => Node::Num(1.0),
        Syntax::Variable(span) => Node::Var(namer.named(text(span).trim_start_matches('$'), false) as u32),
        Syntax::Local(span) => Node::Var(namer.named(text(span).trim_start_matches('$'), true) as u32),
        Syntax::Target(span) => crate::pools::read(text(span), namer).unwrap_or_else(|| Node::Atom(namer.register(text(span)) as u32)),
        Syntax::Keyword(span) => match xxmi_syntax::expr::literal(span.of(source)) {
            Some(value) => Node::Num(f64::from(value)),
            None => Node::Atom(namer.atom(text(span)) as u32),
        },
        Syntax::IniParam(span) => Node::Atom(namer.atom(&xxmi_syntax::ini_param_name(span.of(source)).unwrap_or_default()) as u32),
        Syntax::Scissor(span) | Syntax::Shader(span) => Node::Atom(namer.atom(text(span)) as u32),
        Syntax::Unary(Unary::Plus, inner) => return lower(nodes, inner, source, namer, level + 1),
        Syntax::Unary(Unary::Not, inner) => Node::Not(lower(nodes, inner, source, namer, level + 1)),
        Syntax::Unary(Unary::Minus, inner) => {
            let inner = lower(nodes, inner, source, namer, level + 1);
            inner.number(namer.nodes()).map_or(Node::Unary(Unary::Minus, inner), |n| Node::Num(-n))
        }
        Syntax::Unary(op, inner) => Node::Unary(op, lower(nodes, inner, source, namer, level + 1)),
        Syntax::Binary(op @ (expr::Op::Same | expr::Op::NotSame | expr::Op::Eq | expr::Op::Ne), left, right) if let Some(sides) = super::same::resources(nodes, op, (left, right), source) => super::same::lowered(op, sides, namer),
        Syntax::Binary(op, left, right) => {
            let left = lower(nodes, left, source, namer, level + 1);
            let right = lower(nodes, right, source, namer, level + 1);
            Node::Binary(op, left, right)
        }
    };
    let arena = namer.nodes();
    arena.push(node);
    Expr(arena.len() as u32 - 1)
}

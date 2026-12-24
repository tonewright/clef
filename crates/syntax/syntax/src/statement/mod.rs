// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod constants;
mod copy;
mod general;
mod variables;

pub use constants::declarations;
pub use copy::hands;

use crate::document::{Document, Kind};
use xxmi_expr::{Context, Expr, Nodes};
use crate::flow::{Flow, FlowBuilder};
use xxmi_expr::names::{Names, Optimistic, Referent, Scopes};
use crate::section::SectionKind;
use crate::Span;

/// Which of a section's two command lists a line was written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Default,
    Pre,
    Post,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draw {
    Draw,
    FromCaller,
    AutoVertexCount,
    DrawAuto,
    DrawIndexed,
    AutoIndexCount,
    DrawIndexedInstanced,
    AutoIndexInstanceCount,
    DrawInstanced,
    Dispatch,
    DrawIndexedInstancedIndirect,
    DrawInstancedIndirect,
    DispatchIndirect,
}

/// Up to five draw arguments, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arguments {
    pub values: [Expr; 5],
    pub count: u8,
}

impl Arguments {
    pub fn as_slice(&self) -> &[Expr] {
        &self.values[..self.count as usize]
    }
}

/// Why a `[Constants]` line that declares a global is not registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Name,
    Initialiser,
}

/// What the loader makes of one line of a command list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Statement {
    Setting { key: Span, value: Span },
    Global { name: Span, value: Option<Span>, persist: bool, locked: bool },
    RefusedGlobal(Refusal),
    Local { name: Span, value: Option<Expr> },
    Assign { target: Span, value: Expr },
    If(Expr),
    ElseIf(Expr),
    Else,
    EndIf,
    Run { referent: Referent, target: Span },
    CheckTextureOverride { target: Span },
    Preset { name: Span, exclude: bool },
    Skip,
    Abort,
    ResetPerFrameLimits,
    /// `clear = target [values] [int] [depth] [stencil]`: the first `count` of `values` as written, a hexadecimal
    /// one as the bits it spells.
    Clear { target: Span, values: [f32; 4], count: u8 },
    AnalyseOptions,
    Dump { target: Span },
    Special,
    Store { variable: Span, target: Span, offset: Expr },
    CopyCommandList { destination: Span, source: Option<Span> },
    /// `FilterFoo = ref FilterBar`, which makes the one stand for the other, or `= null`, which makes it itself again.
    CopyFilter { destination: Span, source: Option<Span> },
    /// `ps-t[FilterFoo] = ref ResourceBar`: the resource bound at the pixel shader's slots holding the picture nearest
    /// the filter's, the filter's name and the resource's spans; `= null` unbinds them.
    Picture { filter: Span, source: Option<Span>, options: u16 },
    /// `run = SnapshotInitialTextures`: the pixel shader's textures saved, once a draw, for its picture binds to match.
    SnapshotTextures,
    /// `run = RestoreInitialTextures`: the textures the snapshot saved bound again, each slot's match forgotten.
    RestoreTextures,
    Draw { call: Draw, target: Option<Span>, arguments: Arguments },
    IniParam { param: Span, value: Expr },
    Copy { destination: Span, source: Span, options: u16 },
    PoolAssign { destination: Span, value: Expr },
    /// `vbN->ElementFormat(semantic, index) = format`, or `->ElementOffset(semantic, index) = bytes` where `offset`.
    Layout { destination: Span, slot: u32, semantic: Span, index: Span, offset: bool, value: Span },
    Unrecognised,
    /// A line the loader throws or dereferences null on, ending the whole load.
    Crash,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub line: u32,
    pub phase: Phase,
    pub statement: Statement,
    pub part: u32,
}

/// A section's lines read as a command list, with the blocks its flow control makes.
#[derive(Debug, Clone, Default)]
pub struct List {
    pub lines: Vec<Line>,
    pub nodes: Nodes,
    pub flow: Vec<Flow>,
    pub balanced: bool,
}

pub(crate) struct Reader<'a> {
    pub source: &'a [u8],
    pub names: &'a dyn Names,
    pub kind: SectionKind,
    pub scopes: Scopes,
    pub nodes: Nodes,
}

impl<'a> Reader<'a> {
    pub(crate) fn bytes(&self, span: Span) -> &'a [u8] {
        span.of(self.source)
    }

    pub(crate) fn expression(&mut self, span: Span) -> Option<Expr> {
        let context = Context { source: self.source, names: self.names, locals: Some(&self.scopes) };
        xxmi_expr::parse(&context, span, &mut self.nodes).ok()
    }

    pub(crate) fn is_target(&mut self, span: Span, is_source: bool) -> bool {
        let context = Context { source: self.source, names: self.names, locals: Some(&self.scopes) };
        xxmi_expr::target::Target::new().parse(&context, span, is_source, true, false, &mut self.nodes)
    }

    pub(crate) fn parse_ranged(&mut self, target: &mut xxmi_expr::target::Target, span: Span, is_source: bool) -> bool {
        let context = Context { source: self.source, names: self.names, locals: Some(&self.scopes) };
        target.parse(&context, span, is_source, true, true, &mut self.nodes)
    }
}

/// A key past the `pre ` or `post ` it opens with, any case, and which list that puts its line in.
pub fn phased(key: &[u8]) -> (Phase, &[u8]) {
    if starts(key, "post ") {
        (Phase::Post, &key[5..])
    } else if starts(key, "pre ") {
        (Phase::Pre, &key[4..])
    } else {
        (Phase::Default, key)
    }
}

/// The list a key puts its line in where it is a `run`, any case and under any phase; `None` where it runs nothing.
pub fn run_phase(key: &[u8]) -> Option<Phase> {
    let (phase, rest) = phased(key);
    general::runs(rest).then_some(phase)
}

/// Whether a key may be a `run` under any phase, by its first byte: a gate cheaper than [`run_phase`].
pub fn may_run(key: &[u8]) -> bool {
    matches!(key.first().map(u8::to_ascii_lowercase), Some(b'r' | b'p'))
}

/// Whether a `[Key*]` section's line runs a list on a press: its `run`, which takes no phase.
pub fn key_runs(key: &str) -> bool {
    general::runs(key.trim().as_bytes())
}

/// A key's text past the `pre ` or `post ` it opens with, as [`phased`] reads it.
pub fn unphased(key: &str) -> &str {
    let rest = phased(key.as_bytes()).1;
    &key[key.len() - rest.len()..]
}

pub(crate) fn starts(bytes: &[u8], word: &str) -> bool {
    bytes.len() >= word.len() && bytes[..word.len()].eq_ignore_ascii_case(word.as_bytes())
}

pub(crate) fn is(bytes: &[u8], word: &str) -> bool {
    bytes.eq_ignore_ascii_case(word.as_bytes())
}

pub(crate) fn draws_indexed(value: &[u8]) -> bool {
    let mut reader = Reader { source: value, names: &Optimistic, kind: SectionKind::CommandList, scopes: Scopes::new(), nodes: Nodes::default() };
    matches!(general::draw(&mut reader, b"drawindexed", Span::new(0, value.len())), Some(Statement::Draw { call: Draw::DrawIndexed, .. }))
}

/// What a copy hands its destination, by its option words: `copy` wins over `ref`, and either over `copy_desc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hands {
    /// The contents, copied (`copy`).
    Copy,
    /// The source itself (`ref`, `reference`).
    Reference,
    /// The contents, copied or referenced as the loader judges, where no word says.
    Unstated,
    /// Its description alone (`copy_desc`), and no contents.
    Description,
}

pub(crate) fn copy_source(value: &[u8]) -> Option<(Span, Hands)> {
    let mut reader = Reader { source: value, names: &Optimistic, kind: SectionKind::CommandList, scopes: Scopes::new(), nodes: Nodes::default() };
    copy::source(&mut reader, Span::new(0, value.len())).map(|(_, source, options)| (source, copy::hands(options)))
}

/// One file's share of a command list: a kept section of a document, read with that file's names.
#[derive(Clone, Copy)]
pub struct Part<'a> {
    pub document: &'a Document<'a>,
    pub section: u32,
    pub names: &'a dyn Names,
}

/// A `[Constants]` line's first pass on its own: a global declaration, or `None`.
pub(crate) fn declaration(document: &Document, line: u32, names: &dyn Names) -> Option<Statement> {
    let l = document.lines()[line as usize];
    let empty = |at: u32| Span::new(at as usize, at as usize);
    let (key, value) = match l.kind {
        Kind::Entry { key, value } => (key, value),
        Kind::Bare => (empty(l.text.from), empty(l.text.to)),
        _ => return None,
    };
    let mut reader =
        Reader { source: document.source(), names, kind: SectionKind::Constants, scopes: Scopes::new(), nodes: Nodes::default() };
    constants::declaration(&mut reader, key, value, l.text)
}

/// Read a kept section as the loader's `ParseCommandList` would.
pub fn read(document: &Document, section: u32, names: &dyn Names) -> List {
    read_parts(&[Part { document, section, names }])
}

/// Read one command list gathered from several files, in load order: a global section such as
/// `[Present]` is one list, and an `if` in one file can close in the next.
pub fn read_parts(parts: &[Part]) -> List {
    let mut list = List::default();
    read_parts_into(parts, &mut list);
    list
}

/// [`read_parts`] into `list`, reusing its buffers: reading many lists through one keeps the allocator out of the loop.
pub fn read_parts_into(parts: &[Part], list: &mut List) {
    list.lines.clear();
    list.nodes.clear();
    list.flow.clear();
    list.balanced = true;
    let Some(first) = parts.first() else { return };
    let kind = first.document.sections()[first.section as usize].kind;
    let spans = |line: crate::document::Line| {
        let empty = |at: u32| Span::new(at as usize, at as usize);
        match line.kind {
            Kind::Entry { key, value } => (key, value, line.text),
            _ => (empty(line.text.from), empty(line.text.to), line.text),
        }
    };
    let capacity = parts
        .iter()
        .map(|part| {
            let section = part.document.sections()[part.section as usize];
            (section.end - section.header) as usize
        })
        .sum();
    let mut reader = Reader {
        source: first.document.source(),
        names: first.names,
        kind,
        scopes: Scopes::new(),
        nodes: std::mem::take(&mut list.nodes),
    };
    reader.nodes.reserve(capacity * 3);
    let mut globals: Vec<Option<Statement>> = Vec::new();
    if kind == SectionKind::Constants {
        for part in parts {
            reader.source = part.document.source();
            reader.names = part.names;
            for (_, line) in part.document.body(part.section) {
                let (key, value, text) = spans(line);
                globals.push(constants::declaration(&mut reader, key, value, text));
            }
        }
    }
    let lines = &mut list.lines;
    lines.reserve(capacity);
    let mut builder = FlowBuilder::reusing(std::mem::take(&mut list.flow), capacity);
    let mut position = 0;
    for (index, part) in parts.iter().enumerate() {
        reader.source = part.document.source();
        reader.names = part.names;
        for (line, l) in part.document.body(part.section) {
            let (key, value, text) = spans(l);
            let (phase, statement) = match globals.get(position).copied().flatten() {
                Some(statement) => {
                    builder.statement(lines.len() as u32);
                    (Phase::Default, statement)
                }
                None => dispatch(&mut reader, &mut builder, lines.len() as u32, key, value, text),
            };
            position += 1;
            lines.push(Line { part: index as u32, line, phase, statement });
        }
    }
    list.balanced = reader.scopes.depth() == 1;
    list.nodes = reader.nodes;
    list.flow = builder.finish();
}

fn dispatch(reader: &mut Reader, builder: &mut FlowBuilder, index: u32, key: Span, value: Span, text: Span) -> (Phase, Statement) {
    let key_bytes = reader.bytes(key);
    if reader.kind.is_setting(key_bytes) {
        builder.statement(index);
        return (Phase::Default, Statement::Setting { key, value });
    }
    let (phase, rest) = phased(key_bytes);
    let key = Span::new(key.to as usize - rest.len(), key.to as usize);
    let first = |bytes: &[u8]| bytes.first().map_or(0, u8::to_ascii_lowercase);
    let raw = first(reader.bytes(text));
    let lead = first(reader.bytes(key));
    let variable_lead = if key.is_empty() { raw } else { lead };
    if matches!(variable_lead, b'$' | b'l') {
        if let Some(statement) = variables::variable(reader, key, value, text) {
            builder.statement(index);
            return (phase, statement);
        }
    }
    if phase == Phase::Default && matches!(raw, b'i' | b'e') {
        if let Some(statement) = variables::flow(reader, builder, index, text) {
            return (phase, statement);
        }
    }
    let general = if matches!(lead, b'a' | b'c' | b'd' | b'e' | b'f' | b'h' | b'p' | b'r' | b's') { general::general(reader, key, value) } else { None };
    let statement = general
        .or_else(|| if matches!(lead, b'x' | b'y' | b'z' | b'w') { copy::ini_param(reader, key, value) } else { None })
        .or_else(|| copy::resource_copy(reader, key, value))
        .unwrap_or(Statement::Unrecognised);
    builder.statement(index);
    (phase, statement)
}

// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::args::{Args, Mode};
use crate::{Context, Nodes};
use crate::names::Referent;
use crate::scan::starts;
use crate::slot::{bracketed, lowered, read, scan_unsigned, stage, Register, Stage, WORD};
use crate::Span;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Parsed {
    NotFound,
    Found,
    Refused,
}

/// A target's `ResourceCopyTargetEvaluationMode`, which one parse leaves behind for the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evaluation {
    Resource,
    Identity,
    Size,
    Member,
    PoolIdentity,
    PoolSize,
    PoolIndex,
    PoolLastFrame,
    PoolFullRangeVariable,
    PoolRange,
    SlotRange,
    Variable,
    LayoutFormat,
    LayoutOffset,
}

impl Evaluation {
    fn is_resource(self) -> bool {
        matches!(self, Self::Resource | Self::Identity | Self::Size | Self::Member)
    }

    /// Whether it reads an element of a buffer's layout, `->elementformat` or `->elementoffset`.
    pub fn is_layout(self) -> bool {
        matches!(self, Self::LayoutFormat | Self::LayoutOffset)
    }

    fn is_range(self) -> bool {
        matches!(self, Self::PoolRange | Self::SlotRange)
    }
}

/// What a target turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Invalid,
    Empty,
    VertexBuffer,
    Slot,
    CustomResource,
    Pool,
    Variable,
    /// A picture filter, read through `@` or a member.
    Filter,
    /// The pixel shader's texture slots a picture filter matches, `ps-t[FilterX]`; its name is the [`Target::argument`].
    Filtered,
}

/// The loader's `ResourceCopyTarget`: parsing it again keeps the mode and pool an earlier parse left.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    evaluation: Evaluation,
    kind: Type,
    pool: bool,
    semantic: Option<Span>,
    argument: Option<Span>,
}

struct Member {
    word: &'static str,
    names: usize,
    expressions: usize,
    evaluation: Evaluation,
}

const fn m(word: &'static str, names: usize, expressions: usize, evaluation: Evaluation) -> Member {
    Member { word, names, expressions, evaluation }
}

const RESOURCE_MEMBERS: &[Member] = &[
    m("->mips", 0, 0, Evaluation::Member),
    m("->size", 0, 0, Evaluation::Size),
    m("->array", 0, 0, Evaluation::Member),
    m("->index", 0, 0, Evaluation::PoolIndex),
    m("->width", 0, 0, Evaluation::Member),
    m("->offset", 0, 0, Evaluation::Member),
    m("->stride", 0, 0, Evaluation::Member),
    m("->format", 0, 0, Evaluation::Member),
    m("->height", 0, 0, Evaluation::Member),
    m("->region", 0, 2, Evaluation::Member),
    m("->bindflags", 0, 0, Evaluation::Member),
    m("->lastframe", 0, 0, Evaluation::PoolLastFrame),
    m("->hashregion", 0, 2, Evaluation::Member),
    m("->spatialhash", 0, 4, Evaluation::Member),
    m("->sourcestride", 0, 0, Evaluation::Member),
    m("->elementformat", 1, 1, Evaluation::LayoutFormat),
    m("->elementoffset", 1, 1, Evaluation::LayoutOffset),
    m("->hammingdistance", 1, 0, Evaluation::Member),
    m("->fingerprintdistance", 1, 0, Evaluation::Member),
];

const FILTER_MEMBERS: &[Member] = &[m("->format", 0, 0, Evaluation::Member), m("->confidence", 0, 0, Evaluation::Member)];

const SHADER_MEMBERS: &[Member] = &[
    m("->cb_mask", 0, 0, Evaluation::Member),
    m("->cb_type", 0, 1, Evaluation::Member),
    m("->cb_size", 0, 1, Evaluation::Member),
    m("->srv_mask", 0, 0, Evaluation::Member),
    m("->srv_type", 0, 1, Evaluation::Member),
    m("->srv_stride", 0, 1, Evaluation::Member),
    m("->srv_dimension", 0, 1, Evaluation::Member),
];

fn lower_eq(bytes: &[u8], word: &str) -> bool {
    bytes.eq_ignore_ascii_case(word.as_bytes())
}

fn pipeline_slot(bytes: &[u8], is_source: bool) -> (Parsed, Type) {
    let found = |kind| (Parsed::Found, kind);
    let mut buffer = [0u8; WORD];
    if let Some(lower) = lowered(bytes, &mut buffer) {
        match lower {
            b"this" => return found(Type::Slot),
            b"null" if is_source => return found(Type::Empty),
            b"bb" | b"r_bb" | b"f_bb" | b"iniparams" | b"cursor_mask" | b"cursor_color" if is_source => return found(Type::Slot),
            _ => {}
        }
    }
    match read(bytes) {
        Some((held, _, true)) => found(if held == Register::Vertex { Type::VertexBuffer } else { Type::Slot }),
        Some(_) => (Parsed::Refused, Type::Invalid),
        None => (Parsed::NotFound, Type::Invalid),
    }
}

// A bracket's expression may hold another target, and so another bracket: a token nested deeper than this is refused
// before its parse recurses far enough to exhaust the stack, where the loader itself would crash.
const NESTING: usize = 32;

fn nested_too_deep(bytes: &[u8]) -> bool {
    if !bytes.contains(&b'[') {
        return false;
    }
    let mut depth = 0usize;
    bytes.iter().any(|&b| {
        match b {
            b'[' => depth += 1,
            b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth > NESTING
    })
}

struct Found {
    evaluation: Evaluation,
    semantic: Option<Span>,
    argument: Option<Span>,
}

fn member(context: &Context, token: Span, length: &mut usize, members: &[Member], nodes: &mut Nodes) -> (Parsed, Option<Found>) {
    let bytes = token.of(context.source);
    let mut arguments = None;
    if *length > 0 && bytes[*length - 1] == b')' {
        match bytes[..*length].iter().rposition(|&b| b == b'(') {
            Some(open) if open > 0 => {
                arguments = Some(Span::new(token.from as usize + open + 1, token.from as usize + *length - 1));
                *length = open;
            }
            _ => return (Parsed::Refused, None),
        }
    }
    if !bytes[..*length].contains(&b'>') {
        return (Parsed::NotFound, None);
    }
    for candidate in members {
        if *length < candidate.word.len() + 2 {
            break;
        }
        let at = *length - candidate.word.len();
        if bytes[at + 1] != b'>' || !bytes[at..*length].eq_ignore_ascii_case(candidate.word.as_bytes()) {
            continue;
        }
        let Some((semantic, argument)) = member_arguments(context, arguments, candidate, nodes) else {
            return (Parsed::Refused, None);
        };
        *length = at;
        return (Parsed::Found, Some(Found { evaluation: candidate.evaluation, semantic, argument }));
    }
    (Parsed::NotFound, None)
}

fn member_arguments(context: &Context, arguments: Option<Span>, member: &Member, nodes: &mut Nodes) -> Option<(Option<Span>, Option<Span>)> {
    let count = member.names + member.expressions;
    let Some(arguments) = arguments else { return (count == 0).then_some((None, None)) };
    let mut args = Args::new(arguments.of(context.source), arguments.from as usize);
    let (mut semantic, mut argument) = (None, None);
    for index in 0..count {
        let (from, to) = args.next(Mode::Argument)?;
        if index < member.names {
            semantic.get_or_insert(Span::new(from, to));
        } else {
            crate::parse(context, Span::new(from, to), nodes).ok()?;
            argument.get_or_insert(Span::new(from, to));
        }
        if index + 1 < count && !args.comma() {
            return None;
        }
    }
    args.finished().then_some((semantic, argument))
}

impl Target {
    /// A target no parse has touched yet.
    pub fn new() -> Self {
        Self { evaluation: Evaluation::Resource, kind: Type::Invalid, pool: false, semantic: None, argument: None }
    }

    /// How the loader evaluates it.
    pub fn evaluation(&self) -> Evaluation {
        self.evaluation
    }

    /// What it turned out to be.
    pub fn kind(&self) -> Type {
        self.kind
    }

    /// Whether it names a pool the loaded files declare.
    pub fn is_pool(&self) -> bool {
        self.pool
    }

    /// The element a layout member names, as in `vb0->elementformat(TEXCOORD, 0)`.
    pub fn semantic(&self) -> Option<Span> {
        self.semantic
    }

    /// The first expression a member is given.
    pub fn argument(&self) -> Option<Span> {
        self.argument
    }

    /// Whether `token` is a target, read on from what an earlier parse left; a range only where `ranges` allows one.
    pub fn parse(&mut self, context: &Context, token: Span, is_source: bool, allow_custom: bool, ranges: bool, nodes: &mut Nodes) -> bool {
        if nested_too_deep(token.of(context.source)) {
            return false;
        }
        let mark = nodes.len();
        let found = self.parse_inner(context, token, is_source, allow_custom, nodes) && (ranges || !self.evaluation.is_range());
        if !found {
            nodes.truncate(mark);
        }
        found
    }

    fn parse_inner(&mut self, context: &Context, token: Span, is_source: bool, allow_custom: bool, nodes: &mut Nodes) -> bool {
        let whole = token.of(context.source);
        if whole.len() < 2 {
            return false;
        }
        if !allow_custom {
            return self.slot(context, token, is_source, nodes);
        }
        let mut from = token.from as usize;
        match whole[0] {
            b'$' if whole.ends_with(b"]") && starts(whole, "$pool") => {
                self.evaluation = Evaluation::Variable;
                return self.pool(context, Span::new(from + 1, token.to as usize), is_source, nodes) == Parsed::Found;
            }
            b'$' | b'@' => {
                self.evaluation = Evaluation::Identity;
                from += 1;
            }
            b'#' => {
                self.evaluation = Evaluation::PoolIndex;
                from += 1;
            }
            _ => {}
        }
        if starts(&context.source[from..token.to as usize], "filter") && self.evaluation.is_resource() {
            return self.filter(context, Span::new(from, token.to as usize), nodes);
        }
        let mut length = token.to as usize - from;
        let mut stripped = false;
        // The shortest there is: `o0->mips`.
        if length >= 8 && self.evaluation.is_resource() {
            match member(context, Span::new(from, token.to as usize), &mut length, RESOURCE_MEMBERS, nodes) {
                (Parsed::Refused, _) => return false,
                (Parsed::Found, Some(found)) => {
                    self.evaluation = found.evaluation;
                    self.semantic = found.semantic;
                    self.argument = found.argument;
                    stripped = true;
                }
                _ => {}
            }
        }
        let bytes = &context.source[from..from + length];
        let full = Span::new(from, if stripped { from + length } else { token.to as usize });
        if bytes.len() >= 9 && starts(bytes, "resource") {
            let found = self.evaluation.is_resource() && context.names.section(Referent::Resource, full.of(context.source));
            if found {
                self.kind = Type::CustomResource;
            }
            return found;
        }
        match self.pool(context, full, is_source, nodes) {
            Parsed::NotFound => self.slot(context, Span::new(from, from + length), is_source, nodes),
            parsed => parsed == Parsed::Found,
        }
    }

    fn filter(&mut self, context: &Context, token: Span, nodes: &mut Nodes) -> bool {
        let mut length = token.len();
        match member(context, token, &mut length, FILTER_MEMBERS, nodes) {
            (Parsed::Found, Some(found)) if self.evaluation != Evaluation::Identity => self.evaluation = found.evaluation,
            (Parsed::NotFound, _) if self.evaluation == Evaluation::Identity => {}
            _ => return false,
        }
        let found = context.names.section(Referent::Filter, &context.source[token.from as usize..token.from as usize + length]);
        if found {
            self.kind = Type::Filter;
        }
        found
    }

    fn slot(&mut self, context: &Context, token: Span, is_source: bool, nodes: &mut Nodes) -> bool {
        match self.bracketed(context, token, is_source, nodes) {
            Parsed::NotFound => {}
            parsed => return parsed == Parsed::Found,
        }
        let (parsed, kind) = pipeline_slot(token.of(context.source), is_source);
        if parsed == Parsed::Found {
            self.kind = kind;
        }
        parsed == Parsed::Found
    }

    fn bracketed(&mut self, context: &Context, token: Span, is_source: bool, nodes: &mut Nodes) -> Parsed {
        let bytes = token.of(context.source);
        let Some((slots, inner)) = bracketed(bytes) else { return Parsed::NotFound };
        if !slots.staged {
            return Parsed::Refused;
        }
        self.kind = Type::Slot;
        let inner = Span::new(token.to as usize - 1 - inner.len(), token.to as usize - 1);
        if let Some(filter) = self.filtered(context, slots.held, inner, is_source) {
            return filter;
        }
        let Some(colon) = inner.of(context.source).iter().position(|&b| b == b':') else {
            return if crate::parse(context, inner, nodes).is_ok() { Parsed::Found } else { Parsed::Refused };
        };
        if !slots.ranges || self.evaluation != Evaluation::Resource || !bounds(context, inner, colon, nodes) {
            return Parsed::Refused;
        }
        self.evaluation = Evaluation::SlotRange;
        Parsed::Found
    }

    fn filtered(&mut self, context: &Context, held: Register, inner: Span, is_source: bool) -> Option<Parsed> {
        let name = inner.of(context.source);
        if !starts(name, "filter") {
            return None;
        }
        let found = held == Register::Texture(Stage::Pixel) && !is_source && self.evaluation == Evaluation::Resource;
        if !(found && context.names.section(Referent::Filter, name)) {
            return Some(Parsed::Refused);
        }
        self.kind = Type::Filtered;
        self.argument = Some(inner);
        Some(Parsed::Found)
    }

    fn pool(&mut self, context: &Context, token: Span, is_source: bool, nodes: &mut Nodes) -> Parsed {
        let bytes = token.of(context.source);
        if bytes.len() < 5 || !starts(bytes, "pool") {
            return Parsed::NotFound;
        }
        let (name, index) = if bytes.ends_with(b"]") {
            match bytes.iter().position(|&b| b == b'[') {
                Some(open) if open > 0 => (
                    Some(Span::new(token.from as usize, token.from as usize + open)),
                    Some(Span::new(token.from as usize + open + 1, token.to as usize - 1)),
                ),
                _ => return Parsed::Refused,
            }
        } else {
            let name = match self.evaluation {
                Evaluation::Identity => {
                    self.evaluation = Evaluation::PoolIdentity;
                    Some(token)
                }
                Evaluation::PoolIndex | Evaluation::Size => {
                    self.evaluation = Evaluation::PoolSize;
                    Some(token)
                }
                Evaluation::Resource | Evaluation::Variable => Some(token),
                _ => None,
            };
            (name, None)
        };
        if name.is_some_and(|name| context.names.section(Referent::Pool, name.of(context.source))) {
            self.pool = true;
        }
        if !self.pool {
            return Parsed::Refused;
        }
        let index = index.filter(|index| !index.is_empty());
        let Some(index) = index else {
            self.kind = Type::Pool;
            return Parsed::Found;
        };
        if index.of(context.source) == b"*" {
            if is_source {
                return Parsed::Refused;
            }
            self.kind = Type::Pool;
            if self.evaluation == Evaluation::Variable {
                self.evaluation = Evaluation::PoolFullRangeVariable;
            }
            return Parsed::Found;
        }
        if let Some(colon) = index.of(context.source).iter().position(|&b| b == b':') {
            if self.evaluation != Evaluation::Resource || !bounds(context, index, colon, nodes) {
                return Parsed::Refused;
            }
            self.kind = Type::Pool;
            self.evaluation = Evaluation::PoolRange;
            return Parsed::Found;
        }
        if crate::parse(context, index, nodes).is_err() {
            return Parsed::Refused;
        }
        self.kind = if self.evaluation == Evaluation::Variable { Type::Variable } else { Type::CustomResource };
        Parsed::Found
    }
}

impl Default for Target {
    fn default() -> Self {
        Self::new()
    }
}

fn bounds(context: &Context, inner: Span, colon: usize, nodes: &mut Nodes) -> bool {
    let at = inner.from as usize + colon;
    crate::parse(context, Span::new(inner.from as usize, at), nodes).is_ok() && crate::parse(context, Span::new(at + 1, inner.to as usize), nodes).is_ok()
}

/// Whether `token` is a target to a fresh `ResourceCopyTarget`.
pub(crate) fn target(context: &Context, token: Span, is_source: bool, allow_custom: bool, nodes: &mut Nodes) -> bool {
    Target::new().parse(context, token, is_source, allow_custom, false, nodes)
}

/// Whether `token` is a shader operand (CL `ShaderTarget::ParseTarget`).
pub(crate) fn shader(context: &Context, token: Span, nodes: &mut Nodes) -> bool {
    let bytes = token.of(context.source);
    if bytes.len() < 2 {
        return false;
    }
    let mut length = bytes.len();
    // The shortest there is: `ps->cb_mask`.
    if length >= 11 {
        let mark = nodes.len();
        if let (Parsed::Refused, _) = member(context, token, &mut length, SHADER_MEMBERS, nodes) {
            nodes.truncate(mark);
            return false;
        }
    }
    length == 2 && stage(bytes[0]).is_some() && bytes[1].eq_ignore_ascii_case(&b's')
}

/// An ini param name: `x`, `y`, `z` or `w`, then an optional `%u` index, consuming the whole name.
pub fn ini_param(bytes: &[u8]) -> bool {
    ini_param_at(bytes).is_some()
}

/// The lane (`x` 0 to `w` 3) and index an ini param name names, as `%u` reads it; `None` for no ini param.
pub fn ini_param_at(bytes: &[u8]) -> Option<(usize, u32)> {
    let first = bytes.first()?.to_ascii_lowercase();
    let lane = b"xyzw".iter().position(|l| *l == first)?;
    if bytes.len() == 1 {
        return Some((lane, 0));
    }
    scan_unsigned(&bytes[1..]).filter(|(len, _)| 1 + len == bytes.len()).map(|(_, index)| (lane, index))
}

/// An ini param by one spelling, `x` and `X 0` both `x0`; `None` for no ini param.
pub fn ini_param_name(bytes: &[u8]) -> Option<String> {
    ini_param_at(bytes).map(|(lane, index)| format!("{}{index}", ["x", "y", "z", "w"][lane]))
}

/// The lane of `t120` an ini param name names, as `index * 4 + lane`; `None` for no ini param.
pub fn ini_param_lane(bytes: &[u8]) -> Option<u32> {
    ini_param_at(bytes).map(|(lane, index)| index.saturating_mul(4).saturating_add(lane as u32))
}

/// A keyword operand, and whether it is allowed outside a command list.
pub(crate) fn keyword(bytes: &[u8]) -> Option<bool> {
    // The shortest there are: `dxgi_format_p8` and `d3d11_bind_decoder`.
    if bytes.len() >= 14 && starts(bytes, "dxgi_format_") || bytes.len() >= 18 && starts(bytes, "d3d11_bind_") {
        return Some(true);
    }
    let mut buffer = [0u8; WORD];
    match lowered(bytes, &mut buffer)? {
        b"res_width" | b"res_height" | b"time" | b"frame_number" | b"hunting" | b"effective_dpi" | b"sli" | b"stereo_active"
        | b"stereo_available" => Some(true),
        b"rt_width" | b"rt_height" | b"window_width" | b"window_height" | b"vertex_count" | b"index_count"
        | b"instance_count" | b"first_vertex" | b"first_index" | b"first_instance" | b"thread_group_count_x"
        | b"thread_group_count_y" | b"thread_group_count_z" | b"indirect_offset" | b"draw_type" | b"cursor_showing"
        | b"cursor_screen_x" | b"cursor_screen_y" | b"cursor_window_x" | b"cursor_window_y" | b"cursor_x" | b"cursor_y"
        | b"cursor_hotspot_x" | b"cursor_hotspot_y" | b"scissor_left" | b"scissor_top" | b"scissor_right"
        | b"scissor_bottom" | b"frame_analysis" | b"draw_number" | b"dispatch_number" | b"frame_time" | b"fps" => Some(false),
        _ => None,
    }
}

// How many scissor rectangles D3D11 has.
const SCISSORS: u32 = 16;

pub(crate) fn scissor(bytes: &[u8]) -> bool {
    if !starts(bytes, "scissor") {
        return false;
    }
    let Some((len, index)) = scan_unsigned(&bytes[7..]) else { return false };
    let rest = &bytes[7 + len..];
    index < SCISSORS && rest.first() == Some(&b'_') && ["left", "top", "right", "bottom"].iter().any(|side| lower_eq(&rest[1..], side))
}

#[cfg(test)]
mod tests {
    use super::{ini_param, ini_param_at, ini_param_lane, pipeline_slot, scissor, Parsed, Type};

    #[test]
    fn a_slot_is_found_as_a_vertex_buffer_or_another_slot_and_refused_where_its_stage_has_none() {
        assert!(pipeline_slot(b"vb31", false) == (Parsed::Found, Type::VertexBuffer));
        assert!(pipeline_slot(b"OD", false) == (Parsed::Found, Type::Slot));
        assert!(pipeline_slot(b"vs-u0", false).0 == Parsed::Refused);
    }

    #[test]
    fn a_source_only_slot_is_not_a_destination() {
        assert!(pipeline_slot(b"null", true) == (Parsed::Found, Type::Empty));
        assert!(pipeline_slot(b"null", false).0 == Parsed::NotFound);
    }

    #[test]
    fn an_ini_param_is_one_letter_and_an_optional_index() {
        assert!(ini_param(b"x"));
        assert_eq!((ini_param_at(b"x"), ini_param_at(b"W12")), (Some((0, 0)), Some((3, 12))));
        assert_eq!((ini_param_lane(b"y222"), ini_param_lane(b"q1")), (Some(889), None));
        assert!(!ini_param(b"xa"));
        assert!(!ini_param(b"q1"));
    }

    #[test]
    fn a_scissor_names_its_rectangle_and_side() {
        assert!(scissor(b"scissor0_left"));
        assert!(!scissor(b"scissor16_left"));
        assert!(!scissor(b"scissor0_middle"));
    }
}

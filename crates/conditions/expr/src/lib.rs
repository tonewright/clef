// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The XXMI loader's expression language: an expression and the operands it reads (numbers, variables, targets,
//! slots and keywords), parsed and evaluated as `CommandListExpression` does.
//!
//! Every rule and the loader function it comes from is in `docs/EXPRESSIONS.md`.

/// The loader's `CommandArgumentReader`: a command's value split into its tokens and arguments.
pub mod args;
#[cfg(test)]
mod bench;
mod fold;
mod lex;
mod literal;
/// What the loaded files declare, which an expression's names are read against.
pub mod names;
/// Numbers as the loader's `wcstof` and `ParseFloatToken` read them.
pub mod number;
/// Where a token ends, as the loader's scanners find it.
pub mod scan;
mod screen;
pub mod slot;
/// The loader's `ResourceCopyTarget`, and the other operands an expression names by a word.
pub mod target;
/// An expression evaluated as the loader's operator bodies do.
pub mod value;

pub use literal::{dxgi_format, dxgi_name, literal};
pub use names::{Names, Optimistic, Referent, Scopes, Variable};
pub use slot::{params_slot, pixel_texture, slot, Register, Stage, Work, PARAMS_SLOT};
pub use screen::{screen_side, Side};
pub use target::{ini_param, ini_param_at, ini_param_lane, ini_param_name};

/// A byte range of the source.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    pub from: u32,
    pub to: u32,
}

impl Span {
    /// The bytes from `from` up to `to`.
    pub fn new(from: usize, to: usize) -> Self {
        Self { from: from as u32, to: to as u32 }
    }

    /// Whether it names no byte.
    pub fn is_empty(&self) -> bool {
        self.to <= self.from
    }

    /// How many bytes it names.
    pub fn len(&self) -> usize {
        self.to.saturating_sub(self.from) as usize
    }

    /// The bytes this names, empty where it lies outside `source`.
    pub fn of<'a>(&self, source: &'a [u8]) -> &'a [u8] {
        source.get(self.from as usize..self.to as usize).unwrap_or(&[])
    }
}

/// An expression: its root in the [`Nodes`] it was parsed into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Expr(pub u32);

/// One node of an expression. Operands keep the span they were read from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Node {
    Number { at: Span, value: f32 },
    Variable(Span),
    Local(Span),
    IniParam(Span),
    Keyword(Span),
    Scissor(Span),
    Target(Span),
    Shader(Span),
    Unary(Unary, Expr),
    Binary(Binary, Expr, Expr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unary {
    Not,
    BitNot,
    Plus,
    Minus,
    CountBits,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Abs,
    Sign,
    Ceil,
    Floor,
    Trunc,
    Round,
    Frac,
    Sqrt,
    Rsqrt,
    Exp,
    Exp2,
    Log,
    Log2,
    Saturate,
    Random,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Binary {
    Pow,
    Mul,
    Div,
    FloorDiv,
    Rem,
    Add,
    Sub,
    Shl,
    Shr,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    Same,
    NotSame,
    BitAnd,
    BitXor,
    BitOr,
    And,
    Or,
}

/// Why the loader refuses an expression, at the byte it reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExprError {
    pub at: u32,
    pub fault: Fault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Number,
    Variable,
    Identifier,
    Adjacent,
    UnmatchedClose,
    UnmatchedOpen,
    Bracket,
    Empty,
    Unexpected,
}

// Room for the tokens of nearly any line, so that reading one allocates nothing.
const TOKENS: usize = 32;

/// Expression nodes, shared by every expression of one read.
#[derive(Debug, Default, Clone)]
pub struct Nodes {
    nodes: Vec<Node>,
    tokens: Vec<lex::Token>,
}

impl Nodes {
    pub fn with_capacity(nodes: usize) -> Self {
        Self { nodes: Vec::with_capacity(nodes), tokens: Vec::with_capacity(TOKENS) }
    }

    pub fn get(&self, expr: Expr) -> Node {
        self.nodes[expr.0 as usize]
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub(crate) fn push(&mut self, node: Node) -> Expr {
        self.nodes.push(node);
        Expr(self.nodes.len() as u32 - 1)
    }

    /// Room for `nodes` more nodes.
    pub fn reserve(&mut self, nodes: usize) {
        self.nodes.reserve(nodes);
        self.tokens.reserve(TOKENS);
    }

    /// Forget every node.
    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    /// Forget the nodes from `len` on.
    pub fn truncate(&mut self, len: usize) {
        self.nodes.truncate(len);
    }
}

/// What an expression may name while it is read.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub source: &'a [u8],
    pub names: &'a dyn Names,
    pub locals: Option<&'a Scopes>,
}

/// Parse `span` of the context's source as the loader's `CommandListExpression::parse` would.
///
/// A refused expression leaves no nodes behind.
pub fn parse(context: &Context, span: Span, nodes: &mut Nodes) -> Result<Expr, ExprError> {
    let mark = nodes.len();
    let mut tokens = std::mem::take(&mut nodes.tokens);
    tokens.clear();
    let result = lex::tokens(context, span, nodes, &mut tokens).and_then(|()| fold::fold(&mut tokens, nodes, span.from));
    nodes.tokens = tokens;
    if result.is_err() {
        nodes.truncate(mark);
    }
    result
}

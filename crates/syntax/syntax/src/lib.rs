// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ini dialect the XXMI build of 3DMigoto reads, parsed the way the loader parses it.
//!
//! Every rule and the loader function it comes from is in `docs/LOADER.md`.

pub mod ascii;
pub mod bytes;
#[cfg(test)]
mod bench;
mod document;
mod draw_lines;
mod flow;
pub mod kept;
pub mod link;
pub mod namespace;
pub mod repeats;
mod resource;
#[cfg(test)]
mod resource_tests;
mod section;
pub mod statement;
mod text;
pub mod value;

pub use document::{Document, Dropped, Fate, Kind, Line, Origin, Section, Stop};
pub use draw_lines::{draw_line_numbers, draw_lines, drawn_on};
pub use flow::Flow;
pub use resource::{resource_at, resource_named, Resource, Rows, Texture};
pub use section::{is_resource, numbered_part, pool_slot, SectionKind};
pub use xxmi_expr::{ini_param, ini_param_at, ini_param_lane, ini_param_name, params_slot, pixel_texture, PARAMS_SLOT, slot, Binary, Context, Expr, ExprError, Fault, Names, Node, Nodes, Optimistic, Referent, Register, Scopes, Work};
pub use xxmi_expr::{Side, Span, Stage, Unary, Variable};

/// The loader's expressions, read and evaluated by `xxmi-expr`.
pub mod expr {
    pub use xxmi_expr::{dxgi_format, dxgi_name, literal, parse, value, Binary, Context, Expr, ExprError, Fault, Node, Nodes, Unary};
}

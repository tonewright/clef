// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_expr::target::{Evaluation, Target, Type};
use xxmi_expr::{Context, Names, Nodes, Referent, Scopes, Span, Variable};

struct Hair;

impl Names for Hair {
    fn variable(&self, _name: &[u8]) -> Variable {
        Variable::Missing
    }

    fn section(&self, referent: Referent, name: &[u8]) -> bool {
        matches!((referent, name), (Referent::Filter, b"filterhair"))
    }
}

fn target(text: &str, is_source: bool) -> Option<(Type, Evaluation, Option<String>)> {
    let source = format!("x {text}");
    let scopes = Scopes::default();
    let context = Context { source: source.as_bytes(), names: &Hair, locals: Some(&scopes) };
    let mut target = Target::new();
    let found = target.parse(&context, Span::new(2, source.len()), is_source, true, false, &mut Nodes::default());
    let argument = target.argument().map(|span| String::from_utf8_lossy(span.of(source.as_bytes())).into_owned());
    found.then_some((target.kind(), target.evaluation(), argument))
}

#[test]
fn a_declared_filter_is_an_operand_by_its_identity_or_one_of_its_members_alone() {
    assert_eq!(target("@filterhair", true), Some((Type::Filter, Evaluation::Identity, None)));
    assert_eq!(target("filterhair->format", true), Some((Type::Filter, Evaluation::Member, None)));
    let refused = ["filterhair", "@filterhair->format", "filterhair->mips", "@filternone", "filternone->format"].map(|text| target(text, true));
    assert_eq!(refused, [None, None, None, None, None]);
}

#[test]
fn a_pixel_texture_written_holds_a_declared_filter_in_its_brackets() {
    assert_eq!(target("ps-t[filterhair]", false), Some((Type::Filtered, Evaluation::Resource, Some("filterhair".into()))));
    let refused = [("ps-t[filterhair]", true), ("vs-t[filterhair]", false), ("ps-t[filternone]", false), ("@ps-t[filterhair]", false)].map(|(text, is_source)| target(text, is_source));
    assert_eq!(refused, [None, None, None, None]);
    assert_eq!(target("ps-t[3]", false).map(|(kind, ..)| kind), Some(Type::Slot));
}

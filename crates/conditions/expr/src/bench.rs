// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Instant;

use crate::names::{Optimistic, Scopes};
use crate::{Context, Nodes, Span};

fn per_call(name: &str, mut work: impl FnMut() -> bool) {
    let rounds = 2_000_000;
    let started = Instant::now();
    for _ in 0..rounds {
        std::hint::black_box(work());
    }
    println!("{name:<40} {:>6.1} ns", started.elapsed().as_nanos() as f64 / rounds as f64);
}

#[test]
#[ignore = "times building blocks; run under --profile profiling"]
fn building_blocks_are_timed_per_call() {
    println!("size: Node {}", std::mem::size_of::<crate::Node>());
    let one = std::hint::black_box(b"1".as_slice());
    let name = std::hint::black_box(br"$\WWMIv1\active".as_slice());
    per_call("float_token 1", || crate::number::float_token(one).is_ok());
    per_call("variable_end namespaced", || crate::scan::variable_end(name, 1) > 0);
    per_call("keyword time", || crate::target::keyword(std::hint::black_box(b"time")).is_some());
    per_call("Optimistic variable", || crate::Names::variable(&Optimistic, name) == crate::Variable::Free);
    let scopes = Scopes::default();
    let text = std::hint::black_box("1");
    let context = Context { source: text.as_bytes(), names: &Optimistic, locals: Some(&scopes) };
    let mut nodes = Nodes::default();
    per_call("parse 1", || {
        nodes.truncate(0);
        crate::parse(&context, Span::new(0, 1), &mut nodes).is_ok()
    });
    let mut tokens = Vec::with_capacity(16);
    per_call("tokens 1", || {
        nodes.truncate(0);
        tokens.clear();
        crate::lex::tokens(&context, Span::new(0, 1), &mut nodes, &mut tokens).is_ok()
    });
    let operand = crate::lex::Token::Operand(crate::Expr(0));
    per_call("fold 1", || {
        let mut one = [operand];
        crate::fold::fold(&mut one, &mut nodes, 0).is_ok()
    });
}

#[test]
#[ignore = "times single expressions; run under --profile profiling"]
fn one_expression_is_timed_by_shape() {
    let scopes = Scopes::default();
    for text in ["1", "$a", "$a == 1", r"$\WWMIv1\active == 1 && $b != 2", "vs-cb4", "resourcefoo", "ps-t0 === -0.0"] {
        let context = Context { source: text.as_bytes(), names: &Optimistic, locals: Some(&scopes) };
        let span = Span::new(0, text.len());
        let mut nodes = Nodes::default();
        let rounds = 1_000_000;
        let started = Instant::now();
        for _ in 0..rounds {
            nodes.truncate(0);
            std::hint::black_box(crate::parse(&context, span, &mut nodes).is_ok());
        }
        println!("{text:<40} {:>6.1} ns", started.elapsed().as_nanos() as f64 / rounds as f64);
    }
}

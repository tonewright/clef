// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One 3DMigoto expression: read once, evaluated every frame.
//!
//! Numbers are the loader's f32s, held widened, and every operator computes as the loader computes it
//! (`xxmi_expr::value`). A name the program cannot answer for is [`Value::Unknown`] rather than zero, and it
//! stays unknown through arithmetic and comparison, so a condition resting on it can say so.

/// What an expression came to.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum Value {
    Num(f64),
    /// Nothing the program holds and nothing the host states.
    Unknown,
}

impl PartialEq for Value {
    /// Bitwise, so a `0 / 0` settles instead of differing from itself for ever.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.to_bits() == b.to_bits(),
            (Self::Unknown, Self::Unknown) => true,
            _ => false,
        }
    }
}

impl Value {
    pub fn truth(self) -> Option<bool> {
        match self {
            Self::Num(n) => Some(n != 0.0),
            Self::Unknown => None,
        }
    }

    fn of(truth: bool) -> Self {
        Self::Num(if truth { 1.0 } else { 0.0 })
    }
}

/// An expression: its root in the program's arena of nodes.
///
/// An arena and not boxes, because a real library holds some 300,000 of these
/// and a box per node was an allocation per node to read and a pointer chase
/// per node to run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Expr(pub u32);

/// One node of a program's arena, its operands by the [`Expr`] they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Node {
    Num(f64),
    /// `$name`, as the slot its resolved name was given.
    Var(u32),
    /// Anything else with a name — `time`, `vs-cb4`, `ResourceX`, `null` — as the
    /// slot its lowercased name was given, so a run asks the host once per name.
    Atom(u32),
    Not(Expr),
    Neg(Expr),
    /// Any other operator over one operand: `~`, `countbits` and the functions.
    Unary(Unary, Expr),
    Binary(Op, Expr, Expr),
}

impl Expr {
    /// The number it is, where it is one.
    pub fn number(self, nodes: &[Node]) -> Option<f64> {
        match nodes[self.0 as usize] {
            Node::Num(n) => Some(n),
            Node::Neg(inner) => inner.number(nodes).map(|n| -n),
            _ => None,
        }
    }

    /// The variable's slot, where it is a variable read alone.
    pub fn variable(self, nodes: &[Node]) -> Option<usize> {
        match nodes[self.0 as usize] {
            Node::Var(slot) => Some(slot as usize),
            _ => None,
        }
    }
}

/// An operator over two operands, as the loader spells and ranks them.
pub type Op = xxmi_expr::Binary;

pub use xxmi_expr::Unary;

/// Where a reader turns a name into a slot.
pub trait Names {
    /// A variable, as written after the `$`.
    fn variable(&mut self, raw: &str) -> usize;
    /// Any other name, as written.
    fn atom(&mut self, raw: &str) -> usize;
    /// Where nodes go.
    fn nodes(&mut self) -> &mut Vec<Node>;
}

fn push(names: &mut dyn Names, node: Node) -> Expr {
    let nodes = names.nodes();
    nodes.push(node);
    Expr(nodes.len() as u32 - 1)
}

/// Evaluate, reading variables through `look` and names through `atoms`.
pub fn eval(nodes: &[Node], expr: Expr, look: &dyn Fn(usize) -> Value, atoms: &[Value]) -> Value {
    eval_named(nodes, expr, look, (atoms, &|_| None))
}

/// [`eval`], a name `named` gives a value read as that rather than through `atoms`: an ini param the mod wrote.
pub fn eval_named(nodes: &[Node], expr: Expr, look: &dyn Fn(usize) -> Value, (atoms, named): (&[Value], &dyn Fn(usize) -> Option<Value>)) -> Value {
    let eval = |e: Expr| eval_named(nodes, e, look, (atoms, named));
    match nodes[expr.0 as usize] {
        Node::Num(n) => Value::Num(n),
        Node::Var(slot) => look(slot as usize),
        Node::Atom(slot) => named(slot as usize).unwrap_or(atoms[slot as usize]),
        Node::Not(inner) => match eval(inner).truth() {
            Some(t) => Value::of(!t),
            None => Value::Unknown,
        },
        Node::Neg(inner) => match eval(inner) {
            Value::Num(n) => Value::Num(-n),
            Value::Unknown => Value::Unknown,
        },
        Node::Unary(op, inner) => match eval(inner) {
            Value::Num(n) => unary(op, n),
            Value::Unknown => Value::Unknown,
        },
        Node::Binary(Op::And, l, r) => {
            let left = eval(l).truth();
            if left == Some(false) {
                return Value::of(false);
            }
            match (left, eval(r).truth()) {
                (_, Some(false)) => Value::of(false),
                (Some(true), Some(true)) => Value::of(true),
                _ => Value::Unknown,
            }
        }
        Node::Binary(Op::Or, l, r) => {
            let left = eval(l).truth();
            if left == Some(true) {
                return Value::of(true);
            }
            match (left, eval(r).truth()) {
                (_, Some(true)) => Value::of(true),
                (Some(false), Some(false)) => Value::of(false),
                _ => Value::Unknown,
            }
        }
        Node::Binary(op, l, r) => {
            let (Value::Num(a), Value::Num(b)) = (eval(l), eval(r)) else {
                return Value::Unknown;
            };
            apply(op, a, b)
        }
    }
}

/// One operator over two numbers, in the loader's f32.
pub fn apply(op: Op, a: f64, b: f64) -> Value {
    Value::Num(f64::from(xxmi_expr::value::binary(op, a as f32, b as f32)))
}

/// One operator over one number, in the loader's f32; unknown for `random`.
pub(crate) fn unary(op: Unary, n: f64) -> Value {
    xxmi_expr::value::unary(op, n as f32).map_or(Value::Unknown, |v| Value::Num(f64::from(v)))
}

/// Whether `expr` reads the name `clock`, the loader's `time`, and only within what a `%` divides, so its value comes
/// round: the frame an animation is at.
pub fn comes_round(nodes: &[Node], expr: Expr, clock: usize) -> bool {
    fn read(nodes: &[Node], expr: Expr, clock: usize, (within, found): (bool, &mut bool)) -> bool {
        match nodes[expr.0 as usize] {
            Node::Atom(atom) if atom as usize == clock => {
                *found = true;
                within
            }
            Node::Num(_) | Node::Var(_) | Node::Atom(_) => true,
            Node::Not(inner) | Node::Neg(inner) | Node::Unary(_, inner) => read(nodes, inner, clock, (within, found)),
            Node::Binary(op, l, r) => read(nodes, l, clock, (within || op == Op::Rem, found)) && read(nodes, r, clock, (within, found)),
        }
    }
    let mut found = false;
    read(nodes, expr, clock, (false, &mut found)) && found
}

/// Every variable slot and host name an expression reads.
pub fn reads(nodes: &[Node], expr: Expr, slots: &mut Vec<usize>, atoms: &mut Vec<usize>) {
    match nodes[expr.0 as usize] {
        Node::Num(_) => {}
        Node::Var(slot) => slots.push(slot as usize),
        Node::Atom(slot) => atoms.push(slot as usize),
        Node::Not(inner) | Node::Neg(inner) | Node::Unary(_, inner) => reads(nodes, inner, slots, atoms),
        Node::Binary(_, l, r) => {
            reads(nodes, l, slots, atoms);
            reads(nodes, r, slots, atoms);
        }
    }
}

/// How many operators, names and numbers an expression is written with.
pub fn size(nodes: &[Node], expr: Expr) -> usize {
    1 + match nodes[expr.0 as usize] {
        Node::Num(_) | Node::Var(_) | Node::Atom(_) => 0,
        Node::Not(inner) | Node::Neg(inner) | Node::Unary(_, inner) => size(nodes, inner),
        Node::Binary(_, l, r) => size(nodes, l) + size(nodes, r),
    }
}

/// Whether two expressions of one arena are written alike: the same operators over the same names and numbers.
pub fn same(nodes: &[Node], a: Expr, b: Expr) -> bool {
    match (nodes[a.0 as usize], nodes[b.0 as usize]) {
        (Node::Not(x), Node::Not(y)) | (Node::Neg(x), Node::Neg(y)) => same(nodes, x, y),
        (Node::Unary(f, x), Node::Unary(g, y)) => f == g && same(nodes, x, y),
        (Node::Binary(o, l, r), Node::Binary(p, m, s)) => o == p && same(nodes, l, m) && same(nodes, r, s),
        (x, y) => x == y,
    }
}

/// A number, as an expression.
pub fn number(names: &mut dyn Names, n: f64) -> Expr {
    push(names, Node::Num(n))
}

/// Text that is not an expression this reads, as a name no host answers for.
pub fn unreadable(names: &mut dyn Names) -> Expr {
    let slot = names.atom("\u{1}unreadable") as u32;
    push(names, Node::Atom(slot))
}

/// Every variable slot and host name whose number reaches what an expression computes: read through arithmetic or a
/// function, not only through a comparison, `!`, `&&` or `||`, which compute a truth.
pub fn measures(nodes: &[Node], expr: Expr, slots: &mut Vec<usize>, atoms: &mut Vec<usize>) {
    match nodes[expr.0 as usize] {
        Node::Num(_) | Node::Not(_) => {}
        Node::Var(slot) => slots.push(slot as usize),
        Node::Atom(slot) => atoms.push(slot as usize),
        Node::Neg(inner) | Node::Unary(_, inner) => measures(nodes, inner, slots, atoms),
        Node::Binary(Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Eq | Op::Ne | Op::Same | Op::NotSame | Op::And | Op::Or, ..) => {}
        Node::Binary(_, l, r) => {
            measures(nodes, l, slots, atoms);
            measures(nodes, r, slots, atoms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(nodes: Vec<Node>) -> Value {
        let root = Expr(nodes.len() as u32 - 1);
        eval(&nodes, root, &|_| Value::Unknown, &[])
    }

    #[test]
    fn an_operator_computes_as_the_loader_does_in_f32_bitwise_and_functions_included() {
        let sum = vec![Node::Num(0.1), Node::Num(0.2), Node::Binary(Op::Add, Expr(0), Expr(1)), Node::Num(0.3), Node::Binary(Op::Eq, Expr(2), Expr(3))];
        assert_eq!(run(sum), Value::Num(1.0));
        assert_eq!(run(vec![Node::Num(6.0), Node::Num(3.0), Node::Binary(Op::BitAnd, Expr(0), Expr(1))]), Value::Num(2.0));
        assert_eq!(run(vec![Node::Num(-2.5), Node::Unary(Unary::Abs, Expr(0))]), Value::Num(2.5));
        assert_eq!(run(vec![Node::Num(1.0), Node::Unary(Unary::Random, Expr(0))]), Value::Unknown);
    }

    #[test]
    fn two_expressions_are_the_same_where_written_alike_operator_by_operator_and_operand_by_operand() {
        let mut nodes = Vec::new();
        let mut written = |of: &[Node]| {
            let at = nodes.len() as u32;
            nodes.extend(of.iter().map(|n| match *n {
                Node::Not(e) => Node::Not(Expr(e.0 + at)),
                Node::Neg(e) => Node::Neg(Expr(e.0 + at)),
                Node::Unary(f, e) => Node::Unary(f, Expr(e.0 + at)),
                Node::Binary(o, l, r) => Node::Binary(o, Expr(l.0 + at), Expr(r.0 + at)),
                n => n,
            }));
            Expr(nodes.len() as u32 - 1)
        };
        let tree = |function: Unary, op: Op, one: f64, outer: fn(Expr) -> Node| {
            [Node::Var(0), Node::Unary(function, Expr(0)), Node::Neg(Expr(1)), Node::Num(one), Node::Binary(op, Expr(2), Expr(3)), outer(Expr(4))]
        };
        let a = written(&tree(Unary::Abs, Op::Add, 1.0, Node::Not));
        let b = written(&tree(Unary::Abs, Op::Add, 1.0, Node::Not));
        let others = [
            written(&tree(Unary::Sin, Op::Add, 1.0, Node::Not)),
            written(&tree(Unary::Abs, Op::Sub, 1.0, Node::Not)),
            written(&tree(Unary::Abs, Op::Add, 2.0, Node::Not)),
            written(&tree(Unary::Abs, Op::Add, 1.0, Node::Neg)),
        ];
        assert!(same(&nodes, a, b));
        assert_eq!(others.map(|other| same(&nodes, a, other)), [false; 4]);
    }

    #[test]
    fn a_name_whose_number_reaches_the_value_is_measured_and_one_only_compared_or_joined_is_not() {
        let nodes = [Node::Var(0), Node::Atom(1), Node::Binary(Op::Sub, Expr(0), Expr(1)), Node::Unary(Unary::Floor, Expr(2)), Node::Var(2), Node::Num(0.5), Node::Binary(Op::Gt, Expr(4), Expr(5)), Node::Var(3), Node::Not(Expr(7)), Node::Binary(Op::And, Expr(6), Expr(8)), Node::Binary(Op::Mul, Expr(3), Expr(9))];
        let (mut slots, mut atoms) = (Vec::new(), Vec::new());
        measures(&nodes, Expr(10), &mut slots, &mut atoms);
        assert_eq!((slots, atoms), (vec![0], vec![1]));
    }

    #[test]
    fn a_variable_read_alone_names_its_slot_and_anything_else_names_none() {
        let nodes = [Node::Var(7), Node::Num(1.0), Node::Binary(Op::Sub, Expr(1), Expr(0))];
        assert_eq!([0, 1, 2].map(|at| Expr(at).variable(&nodes)), [Some(7), None, None]);
    }

    #[test]
    fn a_name_given_a_value_reads_as_it_and_any_other_through_the_atoms() {
        let nodes = [Node::Atom(0), Node::Atom(1), Node::Binary(Op::Sub, Expr(0), Expr(1))];
        let named = |atom: usize| (atom == 0).then_some(Value::Num(5.0));
        assert_eq!(eval_named(&nodes, Expr(2), &|_| Value::Unknown, (&[Value::Unknown, Value::Num(2.0)], &named)), Value::Num(3.0));
    }
}

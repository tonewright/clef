// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use xxmi_eval::Host;
use xxmi_logic::Condition;
use xxmi_syntax::link::registered;
use xxmi_syntax::statement::{Line, List, Statement};
use xxmi_syntax::{Binary, Document, Expr, Fate, Node, Nodes, Optimistic, Register, SectionKind, Span, Stage, Unary};

use super::lists::{self, Lists};
use super::overrides::Override;
use super::{texture, ComponentInfo, DrawCall};

type Slots = BTreeMap<String, Vec<(u32, u32, Condition)>>;

#[derive(Default)]
pub(super) struct Reach {
    armed: BTreeSet<String>,
    plain: BTreeSet<String>,
    given_at: BTreeSet<(u32, String)>,
    plain_at: BTreeSet<(u32, String)>,
}

#[derive(Default)]
struct Arms {
    under: BTreeSet<usize>,
    given: BTreeSet<usize>,
    copies: BTreeMap<String, Vec<(usize, Option<u32>, String)>>,
}

pub(super) type Parts<'a> = (&'a BTreeMap<String, u32>, &'a BTreeMap<String, (u32, String)>);

pub(super) fn reached(host: &dyn Host, (document, namespace): (&Document, Option<&str>), lists: &Lists<'_>, (named, dressed): Parts<'_>) -> BTreeMap<u32, Reach> {
    let arms = arms(host, document, namespace);
    let mut out: BTreeMap<u32, Reach> = BTreeMap::new();
    if arms.under.is_empty() {
        return out;
    }
    for (section, component) in named.iter().map(|(s, c)| (s, *c)).chain(dressed.iter().map(|(s, (c, _))| (s, *c))) {
        arms.bound(section, false, out.entry(component).or_default());
    }
    let components: Vec<u32> = out.keys().copied().collect();
    for component in components {
        for (list, armed) in walk(lists, component, &arms.under) {
            arms.bound(list, armed, out.entry(component).or_default());
        }
    }
    out
}

impl Arms {
    fn bound(&self, section: &str, armed: bool, into: &mut Reach) {
        for (line, register, resource) in self.copies.get(section).into_iter().flatten() {
            let at = match armed || self.under.contains(line) {
                true => {
                    into.armed.insert(resource.clone());
                    self.given.contains(line).then_some(&mut into.given_at)
                }
                false => {
                    into.plain.insert(resource.clone());
                    Some(&mut into.plain_at)
                }
            };
            at.into_iter().for_each(|at| at.extend(register.map(|register| (register, resource.clone()))));
        }
    }
}

fn walk<'a>(lists: &'a Lists<'_>, component: u32, under: &BTreeSet<usize>) -> BTreeMap<&'a str, bool> {
    let mut out: BTreeMap<&str, bool> = BTreeMap::new();
    let mut ways: Vec<(&str, bool, usize)> = lists.ran_by(component).map(|(list, at)| (list, under.contains(&at), 1)).collect();
    while let Some((list, armed, depth)) = ways.pop() {
        if depth > xxmi_eval::DEPTH || out.get(list).is_some_and(|was| !was || armed) {
            continue;
        }
        out.insert(list, armed);
        ways.extend(lists.onward(list).map(|(to, at)| (to, armed || at.is_some_and(|at| under.contains(&at)), depth + 1)));
    }
    out
}

pub(super) type Reached<'a> = (&'a BTreeMap<u32, Reach>, &'a mut BTreeMap<u32, ComponentInfo>);

pub(super) fn state(slots: &mut Slots, calls: &mut [DrawCall], files: &BTreeMap<Arc<str>, String>, overrides: &[Override], namespace: Option<&str>, (reached, components): Reached<'_>) {
    let swapped: BTreeSet<&str> = overrides.iter().flat_map(Override::swapped).collect();
    lists::state_bound(slots, calls, files, &swapped, namespace);
    if reached.values().all(|r| r.armed.is_empty()) {
        return;
    }
    let across = |resource: &str| xxmi_eval::across(namespace, resource);
    let armed_on = |resource: &str, component: u32| reached.get(&component).is_some_and(|r| r.armed.contains(&across(resource)) && !r.plain.contains(&across(resource)));
    let hashed: BTreeSet<String> = swapped.iter().map(|s| across(s)).collect();
    let mut parts: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    for (resource, at) in slots.iter() {
        parts.entry(resource.clone()).or_default().extend(at.iter().map(|(_, component, _)| *component));
    }
    for call in calls.iter() {
        for (_, resource) in call.bound.iter().flatten().flat_map(|way| &way.registers) {
            resource.iter().for_each(|r| _ = parts.entry(r.clone()).or_default().insert(call.component));
        }
    }
    let elsewhere = |resource: &str, component: u32| {
        let Some(file) = files.get(resource).filter(|_| armed_on(resource, component) && hashed.contains(&across(resource))) else { return false };
        let named = texture::components_in(file);
        if named.is_empty() { parts.get(resource).is_some_and(|on| on.len() > 1) } else { !named.contains(&component) }
    };
    let mut live: BTreeSet<(u32, u32, String)> = BTreeSet::new();
    for (resource, at) in slots.iter() {
        live.extend(at.iter().map(|(slot, component, _)| (*slot, *component, across(resource))));
    }
    let overruled = |resource: &str, slot: u32, component: u32| {
        let resource = across(resource);
        let Some(reach) = reached.get(&component).filter(|_| !hashed.contains(&resource)) else { return false };
        let plain = |other: &String| reach.plain_at.contains(&(slot, other.clone()));
        reach.given_at.contains(&(slot, resource.clone())) && !plain(&resource) && live.iter().any(|(at, on, other)| (*at, *on) == (slot, component) && *other != resource && plain(other))
    };
    for (resource, at) in slots.iter_mut() {
        at.retain(|(slot, component, _)| !elsewhere(resource, *component) && !overruled(resource, *slot, *component));
    }
    for call in calls {
        let component = call.component;
        for way in call.bound.iter_mut().flatten() {
            way.registers.retain(|(slot, resource)| resource.as_deref().is_none_or(|r| !elsewhere(r, component) && !overruled(r, *slot, component)));
        }
    }
    for (resource, at) in slots.iter().filter(|(resource, _)| hashed.contains(&across(resource))) {
        for (_, component, _) in at {
            let Some(info) = components.get_mut(component) else { continue };
            match armed_on(resource, *component) {
                true => info.armed.insert(resource.clone()),
                false => info.plain.insert(resource.clone()),
            };
        }
    }
}

fn arms(host: &dyn Host, document: &Document, namespace: Option<&str>) -> Arms {
    let source = document.source();
    let lowered = |span: Span| String::from_utf8_lossy(span.of(source)).to_ascii_lowercase();
    let mut out = Arms::default();
    if !document.lines().iter().any(|line| may_test_shader(line.text.of(source))) {
        return out;
    }
    let tags = xxmi_eval::filters(host.framework()).shaders();
    let lists: Vec<(Span, List)> = document.sections().iter().enumerate().filter(|(_, s)| s.fate == Fate::Kept).map(|(at, s)| (s.name, xxmi_syntax::statement::read(document, at as u32, &Optimistic))).collect();
    let mut given = Given::default();
    for key in document.sections().iter().filter(|s| s.fate == Fate::Kept && s.kind == SectionKind::Key) {
        for line in document.lines().get(key.header as usize + 1..key.end as usize).into_iter().flatten() {
            if let xxmi_syntax::Kind::Entry { key, .. } = line.kind {
                given.keyed(lowered(key));
            }
        }
    }
    let mut tested: BTreeSet<usize> = BTreeSet::new();
    for (_, list) in &lists {
        let stages = Tested { nodes: &list.nodes, source, given: None };
        armed_lines(list, (&stages, tags), &lowered, |line, armed| {
            given.note(line.statement, armed, &list.nodes, &lowered);
            if armed {
                tested.insert(line.line as usize);
            }
        });
    }
    for (name, list) in &lists {
        let stages = Tested { nodes: &list.nodes, source, given: Some(&given) };
        let mut copies: Vec<(usize, Option<u32>, String)> = Vec::new();
        armed_lines(list, (&stages, tags), &lowered, |line, armed| {
            if let Statement::Copy { destination, source: from, .. } = line.statement {
                if let Some((Register::Texture(Stage::Pixel), register)) = xxmi_syntax::slot(&lowered(destination)) {
                    copies.push((line.line as usize, register, xxmi_eval::across(namespace, &lowered(from))));
                }
            }
            if armed {
                out.under.insert(line.line as usize);
                if !tested.contains(&(line.line as usize)) {
                    out.given.insert(line.line as usize);
                }
            }
        });
        let name = lowered(*name);
        if let Some(space) = namespace {
            out.copies.insert(registered(&name, space), copies.clone());
        }
        out.copies.insert(name, copies);
    }
    out
}

fn armed_lines(list: &List, (stages, tags): (&Tested<'_>, &[f64]), lowered: &dyn Fn(Span) -> String, mut each: impl FnMut(&Line, bool)) {
    let tested = |test: Expr| (stages.arm_of(test, tags), stages.tests(test), stages.pinned(test, lowered) && !stages.tests(test));
    let mut arms: Vec<(bool, bool)> = Vec::new();
    for line in &list.lines {
        match line.statement {
            Statement::If(test) => {
                let (arm, any, own) = tested(test);
                arms.push((arm && !own, any));
            }
            Statement::ElseIf(test) => {
                let (arm, any, own) = tested(test);
                arms.last_mut().into_iter().for_each(|(was, before)| (*was, *before) = (!own && (*before || arm), *before || any));
            }
            Statement::Else => arms.last_mut().into_iter().for_each(|(was, before)| *was = *before),
            Statement::EndIf => _ = arms.pop(),
            _ => {}
        }
        each(line, arms.iter().any(|(arm, _)| *arm));
    }
}

#[derive(Default)]
struct Given {
    values: BTreeMap<String, Values>,
}

#[derive(Default)]
struct Values {
    armed: Vec<f32>,
    plain: Vec<f32>,
    moved: bool,
}

impl Given {
    fn note(&mut self, statement: Statement, armed: bool, nodes: &Nodes, lowered: &dyn Fn(Span) -> String) {
        let (name, value) = match statement {
            Statement::Assign { target, value } => (lowered(target), number(nodes, value)),
            Statement::Global { name, value, .. } => (lowered(name), value.map_or(Some(0.0), |value| lowered(value).trim().parse().ok())),
            Statement::Local { name, .. } => (lowered(name), None),
            _ => return,
        };
        let values = self.values.entry(name).or_default();
        match (value, armed && !matches!(statement, Statement::Global { .. })) {
            (None, _) => values.moved = true,
            (Some(value), true) => values.armed.push(value),
            (Some(value), false) => values.plain.push(value),
        }
    }

    fn keyed(&mut self, name: String) {
        if name.starts_with('$') {
            self.values.entry(name).or_default().moved = true;
        }
    }

    fn only_armed(&self, name: &str, value: f32) -> bool {
        self.values.get(name).is_some_and(|given| !given.moved && given.armed.contains(&value) && !given.plain.contains(&value))
    }
}

fn number(nodes: &Nodes, value: Expr) -> Option<f32> {
    match nodes.get(value) {
        Node::Number { value, .. } => Some(value),
        Node::Unary(Unary::Minus, of) => number(nodes, of).map(|value| -value),
        _ => None,
    }
}

fn may_test_shader(text: &[u8]) -> bool {
    let worded = |at: Option<usize>| at.and_then(|at| text.get(at)).is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$' | b'\\' | b'-'));
    let stage = |at: usize| matches!(text[at].to_ascii_lowercase(), b'p' | b'v') && text[at + 1].eq_ignore_ascii_case(&b's');
    let token = |at: usize| stage(at) && !worded(at.checked_sub(1)) && !worded(Some(at + 2));
    text.get(..2).is_some_and(|head| head.eq_ignore_ascii_case(b"if") || head.eq_ignore_ascii_case(b"el")) && (0..text.len().saturating_sub(1)).any(token)
}

struct Tested<'a> {
    nodes: &'a Nodes,
    source: &'a [u8],
    given: Option<&'a Given>,
}

impl Tested<'_> {
    fn stage(&self, at: Expr) -> bool {
        matches!(self.nodes.get(at), Node::Shader(span) if matches!(span.of(self.source), [b'p' | b'P' | b'v' | b'V', b's' | b'S']))
    }

    fn tests(&self, test: Expr) -> bool {
        match self.nodes.get(test) {
            Node::Shader(_) => self.stage(test),
            Node::Unary(_, of) => self.tests(of),
            Node::Binary(_, a, b) => self.tests(a) || self.tests(b),
            _ => false,
        }
    }

    fn pinned(&self, test: Expr, lowered: &dyn Fn(Span) -> String) -> bool {
        let register = |at: Expr| matches!(self.nodes.get(at), Node::Target(span) if matches!(xxmi_syntax::slot(&lowered(span)), Some((Register::Texture(Stage::Pixel), _))));
        let number = |at: Expr| matches!(self.nodes.get(at), Node::Number { .. });
        match self.nodes.get(test) {
            Node::Binary(Binary::And, a, b) => self.pinned(a, lowered) || self.pinned(b, lowered),
            Node::Binary(Binary::Or, a, b) => self.pinned(a, lowered) && self.pinned(b, lowered),
            Node::Binary(Binary::Eq, a, b) => (register(a) && number(b)) || (register(b) && number(a)),
            _ => false,
        }
    }

    fn given_armed(&self, variable: Expr, value: Expr) -> bool {
        let (Some(given), Node::Variable(name), Some(value)) = (self.given, self.nodes.get(variable), number(self.nodes, value)) else { return false };
        given.only_armed(&String::from_utf8_lossy(name.of(self.source)).to_ascii_lowercase(), value)
    }

    fn arm_of(&self, test: Expr, tags: &[f64]) -> bool {
        let tagged = |shader: Expr, value: Expr| self.stage(shader) && matches!(self.nodes.get(value), Node::Number { value, .. } if tags.iter().any(|tag| *tag as f32 == value));
        match self.nodes.get(test) {
            Node::Binary(Binary::Eq, a, b) if tagged(a, b) || tagged(b, a) => false,
            Node::Binary(Binary::Eq, a, b) if self.given_armed(a, b) || self.given_armed(b, a) => true,
            Node::Shader(_) => self.stage(test),
            Node::Unary(_, of) => self.arm_of(of, tags),
            Node::Binary(_, a, b) => self.arm_of(a, tags) || self.arm_of(b, tags),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::fixture::draws;

    fn ini(bind: &str, file: &str) -> String {
        format!(
            "[ShaderOverrideFix]\nhash = 5773acbe4d2a8c46\nfilter_index = 1000\n[TextureOverrideComponent2]\nhash = aaaaaaaa\nmatch_first_index = 0\nmatch_index_count = 30\nhandling = skip\nrun = CommandListFix\ndrawindexed = 30, 0, 0\n\
             [CommandListFix]\n{bind}\n{SWAP}[ResourceTexture7]\nfilename = Textures/{file}\n"
        )
    }

    const SWAP: &str = "[TextureOverrideTexture7]\nhash = bbbbbbbb\nthis = ResourceTexture7\n";
    const ARM: &str = "if ps == 1000\n    ps-t1 = ResourceTexture7\nendif";
    const ELSEWHERE: &str = "Components-4 t=bbbbbbbb.dds";
    const TWICE: &str = "[TextureOverrideComponent3]\nhash = aaaaaaaa\nmatch_first_index = 30\nmatch_index_count = 30\nhandling = skip\nrun = CommandListFix\ndrawindexed = 30, 30, 0\n";

    fn stated(ini: &str) -> bool {
        let read = draws(ini);
        let bound = read.calls.iter().flat_map(|c| c.bound.iter().flatten()).any(|way| way.registers.iter().any(|(_, r)| r.as_deref() == Some("resourcetexture7")));
        bound || read.statements.iter().any(|s| s.resource == "resourcetexture7" && s.register.is_some())
    }

    #[test]
    fn a_shader_arm_binding_another_parts_swap_states_nothing_about_this_part() {
        assert!(!stated(&ini(ARM, ELSEWHERE)));
    }

    #[test]
    fn a_shader_arm_binding_this_parts_own_file_or_a_resource_swapped_by_no_hash_stands() {
        assert!(stated(&ini(ARM, "Components-1-2 t=bbbbbbbb.dds")));
        assert!(stated(&(ini(ARM, "Body.dds").replace(SWAP, "") + TWICE)));
    }

    #[test]
    fn a_shader_arm_binding_a_swap_whose_file_numbers_no_part_states_nothing_where_bound_on_several_parts() {
        assert!(!stated(&(ini(ARM, "Components-D t=bbbbbbbb.dds") + TWICE)));
        assert!(stated(&ini(ARM, "Body.dds")));
    }

    #[test]
    fn an_arm_of_a_value_a_shader_test_gives_binding_a_file_swapped_by_no_hash_states_nothing_where_the_part_binds_another_there_outside_every_arm() {
        const GIVEN: &str = "if $pass == 2\n    ps-t1 = ResourceTexture7\nendif\n[Constants]\nglobal $pass\n[CommandListPass]\nif ps == 1000\n    $pass = 2\nendif";
        let beside = |arm: &str, register: u32| ini(&format!("run = CommandListPass\nps-t{register} = ResourceOther\n{arm}"), "Body.dds").replace(SWAP, "[ResourceOther]\nfilename = Textures/Other.dds\n");
        assert!(!stated(&beside(GIVEN, 1)));
        assert!(stated(&beside(GIVEN, 2)));
        assert!(stated(&beside(ARM, 1)));
    }

    fn armed(ini: &str) -> Vec<(u32, bool)> {
        draws(ini).components.iter().map(|c| (c.id, c.armed.iter().any(|r| r.ends_with("texture7")))).collect()
    }

    fn plain(ini: &str) -> Vec<(u32, bool)> {
        draws(ini).components.iter().map(|c| (c.id, c.plain.iter().any(|r| r.ends_with("texture7")))).collect()
    }

    #[test]
    fn a_shader_arms_bind_of_a_swap_is_armed_on_the_part_running_it_and_not_on_a_part_that_also_binds_it_plainly() {
        let plain = TWICE.replace("drawindexed", "ps-t1 = ResourceTexture7\ndrawindexed");
        let both = ini(ARM, "Components-2-3 t=bbbbbbbb.dds") + &plain;
        assert_eq!((armed(&both), self::plain(&both)), (vec![(2, true), (3, false)], vec![(2, false), (3, true)]));
        let vertex = ini(&format!("{ARM}\nvs-t1 = ResourceTexture7"), "Components-2 t=bbbbbbbb.dds");
        assert_eq!((armed(&vertex), self::plain(&vertex)), (vec![(2, true)], vec![(2, false)]));
        for runs in ["if ps == 1000\n    run = CommandListBind\nendif\nrun = CommandListBind", "run = CommandListBind\nif ps == 1000\n    run = CommandListBind\nendif"] {
            assert_eq!(armed(&ini(&format!("{runs}\n[CommandListBind]\nps-t1 = ResourceTexture7"), "Components-2 t=bbbbbbbb.dds")), [(2, false)], "{runs}");
        }
    }

    #[test]
    fn a_list_as_deep_as_the_loader_runs_is_walked() {
        let chain: String = (1..=15).map(|n| format!("[CommandListL{n}]\n{}\n", if n == 15 { String::from("ps-t1 = ResourceTexture7") } else { format!("run = CommandListL{}", n + 1) })).collect();
        assert_eq!(armed(&ini(&format!("if ps == 1000\n    run = CommandListL1\nendif\n{chain}"), "Components-2 t=bbbbbbbb.dds")), [(2, true)]);
    }

    #[test]
    fn a_branch_that_needs_what_the_game_binds_at_a_pixel_register_is_the_parts_own_pass_though_it_follows_a_shader_test() {
        let pinned = |test: &str| format!("if ps == 1000\n    ps-t2 = ResourceOther\nelif {test}\n    ps-t1 = ResourceTexture7\nendif");
        for test in ["(ps-t0 == 1718.3 || ps-t0 == 1718.6) && ps-t1 == 7750002", "$on == 1 && ps-t1 == 7750002"] {
            assert_eq!(armed(&ini(&pinned(test), "Components-2 t=bbbbbbbb.dds")), [(2, false)], "{test}");
            assert!(stated(&(ini(&pinned(test), "Components-D t=bbbbbbbb.dds") + TWICE)), "{test}");
        }
        for test in ["ps-t0 == 1718.3 || $on == 1", "ps-t0 != 1718.3", "vs-t0 == 1718.3", "vs == 2000 && ps-t0 == 1718.3"] {
            assert_eq!(armed(&ini(&pinned(test), "Components-2 t=bbbbbbbb.dds")), [(2, true)], "{test}");
        }
    }

    #[test]
    fn a_bind_is_armed_under_any_spelling_of_a_pixel_or_vertex_shader_test_and_in_a_list_run_under_one_and_not_under_another_stages() {
        let arms = [
            "if $on == 1\nelse if ps==1000\n    ps-t1 = ResourceTexture7\nendif",
            "if $on == 1 && (ps == 1000)\n    ps-t1 = ResourceTexture7\nendif",
            "if !(ps == 1000)\n    ps-t1 = ResourceTexture7\nendif",
            "if $on == 1\n    ps-t2 = ResourceOther\nelse if ps == 1000\n    ps-t1 = ResourceTexture7\nendif",
            "if ps == 1000\n    run = CommandListBind\nendif\n[CommandListBind]\nps-t1 = ResourceTexture7",
        ];
        let stages = ["VS", "Ps"].map(|stage| format!("if {stage} == 1000\n    ps-t1 = ResourceTexture7\nendif"));
        for arm in arms.into_iter().map(String::from).chain(stages) {
            assert_eq!(armed(&ini(&arm, "Components-2 t=bbbbbbbb.dds")), [(2, true)], "{arm}");
        }
        for other in ["hs", "ds", "gs", "cs"] {
            let arm = format!("if {other} == 3381.3333 && ps == 1000 || {other} == 3381.4444\n    ps-t1 = ResourceTexture7\nendif");
            assert_eq!(armed(&ini(&arm, "Components-2 t=bbbbbbbb.dds")), [(2, true)], "{arm}");
            let alone = format!("if {other} == 3381.3333\n    ps-t1 = ResourceTexture7\nelse\n    ps-t2 = ResourceTexture7\nendif\nif ps == 1000\nendif");
            assert_eq!(armed(&ini(&alone, "Components-2 t=bbbbbbbb.dds")), [(2, false)], "{alone}");
        }
    }

    #[test]
    fn a_test_of_a_number_a_variable_is_given_only_under_a_shader_test_is_an_arm_and_of_one_it_is_given_plainly_too_is_not() {
        let given = |plain: &str| format!("run = CommandListPass\nif $pass == 2\n    ps-t1 = ResourceTexture7\nendif\n[Constants]\nglobal $pass\n[CommandListPass]\nif ps == 1000\n    $pass = 2\nendif\n{plain}");
        assert_eq!(armed(&ini(&given(""), "Components-2 t=bbbbbbbb.dds")), [(2, true)]);
        assert_eq!(armed(&ini(&given("$pass = 2\n"), "Components-2 t=bbbbbbbb.dds")), [(2, false)]);
        assert_eq!(armed(&ini(&given("$pass = $pass + 1\n"), "Components-2 t=bbbbbbbb.dds")), [(2, false)]);
        assert_eq!(armed(&ini(&given("[KeyPass]\nkey = x\ntype = cycle\n$pass = 0,1\n"), "Components-2 t=bbbbbbbb.dds")), [(2, false)]);
    }

    #[test]
    fn a_list_run_by_its_namespaced_name_is_walked_as_the_loader_walks_it() {
        let runs = |arm: &str, plain: &str| format!("namespace = Mine\n{}", ini(&format!("{arm}\n{plain}\n[CommandListBind]\nps-t1 = ResourceTexture7"), "Components-2 t=bbbbbbbb.dds"));
        let arm = "if ps == 1000\n    run = CommandList\\Mine\\Bind\nendif";
        assert_eq!(armed(&runs(arm, "")), [(2, true)]);
        assert_eq!(armed(&runs(ARM, "run = CommandList\\Mine\\Bind")), [(2, false)]);
    }

    #[test]
    fn a_shader_arms_bind_on_a_section_that_dresses_the_games_part_is_armed_there() {
        let ini = format!("[ShaderOverrideFix]\nhash = 5773acbe4d2a8c46\nfilter_index = 1000\n[TextureOverrideEvelynFaceIB]\nhash = ddf4efa6\n{ARM}\n{SWAP}[ResourceTexture7]\nfilename = Textures/Face.dds\n");
        let read = crate::draws(&xxmi_frameworks::ZZMI, &ini);
        assert_eq!(read.components.iter().map(|c| (c.own.is_some(), c.armed.contains("resourcetexture7"))).collect::<Vec<_>>(), [(true, true)]);
    }

    #[test]
    fn a_test_of_the_frameworks_own_shader_tag_is_no_arm_and_its_else_is_one() {
        let tagged = "if ps == 1718.1\n    ps-t1 = ResourceTexture7\nendif";
        let other = "if ps == 1718.1\n    ps-t2 = ResourceOther\nelse\n    ps-t1 = ResourceTexture7\nendif";
        assert_eq!([armed(&ini(tagged, "Components-2 t=bbbbbbbb.dds")), armed(&ini(other, "Components-2 t=bbbbbbbb.dds"))], [[(2, false)], [(2, true)]]);
    }

    #[test]
    fn a_bind_under_no_shader_test_stands_in_an_ini_that_tags_shaders() {
        assert!(stated(&ini("ps-t1 = ResourceTexture7", ELSEWHERE)));
        assert!(stated(&ini("if vs-cb4 == 3381.7777\n    ps-t1 = ResourceTexture7\nendif", ELSEWHERE)));
        assert!(stated(&ini("if $on == 1\n    ps-t1 = ResourceTexture7\nelif ps == 1000\n    ps-t2 = ResourceOther\nendif", ELSEWHERE)));
        assert!(stated(&ini("if $on == 1\n    ps-t2 = ResourceOther\nelse\n    ps-t1 = ResourceTexture7\nendif\nif ps == 1000\nendif", ELSEWHERE)));
    }

    #[test]
    fn an_elif_on_a_shader_and_the_else_past_it_are_arms_and_endif_closes_them() {
        let chain = "if $on == 1\n    ps-t2 = ResourceOther\nelif vs == 1000\n    ps-t3 = ResourceOther\nelse\n    ps-t1 = ResourceTexture7\nendif";
        assert!(!stated(&ini(chain, ELSEWHERE)));
        assert!(!stated(&ini("if !(ps == 1000)\n    ps-t2 = ResourceOther\nelse\n    ps-t1 = ResourceTexture7\nendif", ELSEWHERE)));
        let closed = "if ps == 1000\n    ps-t2 = ResourceOther\nendif\nps-t1 = ResourceTexture7";
        assert!(stated(&ini(closed, ELSEWHERE)));
    }
}

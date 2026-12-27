// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt::Write;

use xxmi_framework_table::fixture::LOADER;
use xxmi_program::Program;
use xxmi_host::Scene;
use xxmi_kinds::{inputs, kinds};

use super::{disagreements, Random};

const SWITCHES: usize = 3;
const FLAGS: usize = 3;
const LISTS: usize = 3;
const PARTS: usize = 2;
const CHECKED: usize = 2;

#[derive(Clone)]
pub(super) enum Node {
    Line(String),
    If(Vec<(String, Vec<Node>)>),
}

#[derive(Clone)]
pub(super) struct Section {
    pub(super) header: String,
    body: Vec<Node>,
}

struct Writer {
    random: Random,
    draws: usize,
    untold: bool,
}

impl Writer {
    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.random.below(of.len())]
    }

    fn variable(&mut self) -> String {
        match self.random.below(2) {
            0 => format!("$switch{}", self.random.below(SWITCHES)),
            _ => format!("$flag{}", self.random.below(FLAGS)),
        }
    }

    fn number(&mut self, depth: usize) -> String {
        match self.random.below(if depth == 0 { 4 } else { 6 }) {
            0 => self.random.below(4).to_string(),
            1..=3 => self.variable(),
            4 => format!("({} {} {})", self.number(depth - 1), self.pick(&["+", "-", "*"]), self.number(depth - 1)),
            _ => self.condition(depth - 1),
        }
    }

    fn condition(&mut self, depth: usize) -> String {
        match self.random.below(if depth == 0 { 8 } else { 11 }) {
            0 => {
                let held = if self.untold { ["ps-t0", "ps-t1"] } else { ["ResourceFilled"; 2] };
                format!("{} {} null", self.pick(&held), self.pick(&["===", "!=="]))
            }
            1 if self.untold => String::from("vs-cb4 == 3"),
            1..=7 => format!("{} {} {}", self.variable(), self.pick(&["==", "!=", "<", "<=", ">", ">="]), self.number(depth.min(1))),
            8 => format!("({} && {})", self.condition(depth - 1), self.condition(depth - 1)),
            9 => format!("({} || {})", self.condition(depth - 1), self.condition(depth - 1)),
            _ => format!("!({})", self.condition(depth - 1)),
        }
    }

    fn resource(&mut self) -> String {
        match self.random.below(4) {
            0 if !self.untold => String::from("ResourceKept"),
            _ => format!("ResourceSheet{}", self.random.below(3)),
        }
    }

    fn line(&mut self, list: usize) -> String {
        let phase = self.pick(&["", "", "", "", "", "pre ", "post "]);
        match self.random.below(12) {
            0..=2 => format!("{phase}$flag{} = {}", self.random.below(FLAGS), self.number(2)),
            3 | 4 if list < LISTS => format!("{phase}run = CommandListL{}", list + self.random.below(LISTS - list)),
            3..=7 if self.untold => format!("{phase}$flag{} = {}", self.random.below(FLAGS), self.number(1)),
            3..=6 => format!("{phase}ps-t{} = {}{}", self.random.below(3), self.pick(&["", "ref ", "copy ", "ref ", "copy unless_null ", "ref unless_null "]), self.resource()),
            7 => format!("{phase}ps-t{} = null", self.random.below(3)),
            8 | 9 if self.untold => format!("{phase}checktextureoverride = ps-t{}", self.random.below(2)),
            8 if self.random.below(2) == 0 => format!("{phase}ResourceFilled = {}", self.pick(&["null", "ref ResourceSheet0", "copy ResourceSheet1"])),
            8 => format!("{phase}ResourceKept = {}ps-t{}", self.pick(&["ref ", "copy "]), self.random.below(3)),
            _ => {
                self.draws += 1;
                format!("{phase}drawindexed = 3, {}, 0", self.draws * 3)
            }
        }
    }

    fn body(&mut self, list: usize, depth: usize) -> Vec<Node> {
        (0..1 + self.random.below(4))
            .map(|_| match depth > 0 && self.random.below(3) == 0 {
                false => Node::Line(self.line(list)),
                true => {
                    let mut arms = vec![(format!("if {}", self.condition(2)), self.body(list, depth - 1))];
                    if self.random.below(4) == 0 {
                        arms.push((format!("else if {}", self.condition(1)), self.body(list, depth - 1)));
                    }
                    if self.random.below(2) == 0 {
                        arms.push((String::from("else"), self.body(list, depth - 1)));
                    }
                    Node::If(arms)
                }
            })
            .collect()
    }
}

pub(super) fn written(seed: u64) -> Vec<Section> {
    let mut writer = Writer { random: Random(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(seed + 1)), draws: 0, untold: seed.is_multiple_of(2) };
    let mut out = vec![Section { header: String::from("[Constants]"), body: Vec::new() }];
    for at in 0..SWITCHES {
        out[0].body.push(Node::Line(format!("global persist $switch{at} = {}", writer.random.below(3))));
        let (kind, list) = writer.pick(&[("cycle", "0,1"), ("cycle", "0,1,2"), ("cycle", "1,3"), ("toggle", "3")]);
        out.push(Section { header: format!("[KeySwitch{at}]\nkey = {at}\ntype = {kind}\n$switch{at} = {list}"), body: Vec::new() });
    }
    for at in 0..FLAGS {
        out[0].body.push(Node::Line(format!("global $flag{at} = {}", writer.random.below(3))));
    }
    (0..3).for_each(|at| out.push(Section { header: format!("[ResourceSheet{at}]"), body: vec![Node::Line(format!("filename = {at}.dds"))] }));
    ["[ResourceKept]", "[ResourceFilled]\nfilename = filled.dds"].into_iter().for_each(|header| out.push(Section { header: header.to_string(), body: Vec::new() }));
    let present = writer.body(0, 2);
    out.push(Section { header: String::from("[Present]"), body: present });
    for at in 0..LISTS {
        let body = writer.body(at + 1, 2);
        out.push(Section { header: format!("[CommandListL{at}]"), body });
    }
    for at in 0..PARTS {
        let (hash, body) = ((at + 1).to_string().repeat(8), writer.body(0, 2));
        out.push(Section { header: format!("[TextureOverridePart{at}]\nhash = {hash}\nmatch_first_index = 0\nmatch_index_count = 30"), body });
    }
    for at in 0..if writer.untold { CHECKED } else { 0 } {
        let line = |writer: &mut Writer| match writer.random.below(3) {
            0 => format!("this = {}", writer.resource()),
            _ => format!("$flag{} = {}", writer.random.below(FLAGS), writer.random.below(4)),
        };
        let mut body: Vec<Node> = (0..1 + writer.random.below(2)).map(|_| Node::Line(line(&mut writer))).collect();
        if writer.random.below(2) == 0 {
            body = vec![Node::If(vec![(format!("if {}", writer.condition(1)), body)])];
        }
        out.push(Section { header: format!("[TextureOverrideSheet{at}]\nhash = {}", ["a", "b"][at].repeat(8)), body });
    }
    out
}

pub(super) fn text(sections: &[Section]) -> String {
    fn body(nodes: &[Node], out: &mut String) {
        for node in nodes {
            match node {
                Node::Line(line) => _ = writeln!(out, "{line}"),
                Node::If(arms) => {
                    for (head, inner) in arms {
                        _ = writeln!(out, "{head}");
                        body(inner, out);
                    }
                    out.push_str("endif\n");
                }
            }
        }
    }
    let mut out = String::new();
    for section in sections {
        _ = writeln!(out, "{}", section.header);
        body(&section.body, &mut out);
    }
    out
}

fn cuts(nodes: &[Node]) -> Vec<Vec<Node>> {
    let mut out = Vec::new();
    for (at, node) in nodes.iter().enumerate() {
        let with = |instead: Vec<Node>| [&nodes[..at], &instead, &nodes[at + 1..]].concat();
        out.push(with(Vec::new()));
        let Node::If(arms) = node else { continue };
        out.extend(arms.iter().map(|(_, inner)| with(inner.clone())));
        for arm in 0..arms.len() {
            if arm > 0 {
                out.push(with(vec![Node::If([&arms[..arm], &arms[arm + 1..]].concat())]));
            }
            for inner in cuts(&arms[arm].1) {
                let mut cut = arms.clone();
                cut[arm].1 = inner;
                out.push(with(vec![Node::If(cut)]));
            }
        }
    }
    out
}

type Said<'a> = &'a dyn Fn(&[Section]) -> Vec<String>;

fn smallest(mut sections: Vec<Section>, said: Said) -> Vec<Section> {
    'smaller: loop {
        for at in (0..sections.len()).filter(|&at| !["[Constants", "[Key", "[Resource"].iter().any(|kept| sections[at].header.starts_with(kept))) {
            let whole = [&sections[..at], &sections[at + 1..]].concat();
            let cut = cuts(&sections[at].body).into_iter().map(|body| {
                let mut cut = sections.clone();
                cut[at].body = body;
                cut
            });
            if let Some(smaller) = std::iter::once(whole).chain(cut).find(|cut| !said(cut).is_empty()) {
                sections = smaller;
                continue 'smaller;
            }
        }
        return sections;
    }
}

pub(super) fn wrong(seeds: std::ops::Range<u64>, said: Said, spelled: &dyn Fn(&[Section]) -> String) -> Vec<String> {
    let found = seeds.filter(|&seed| !said(&written(seed)).is_empty());
    found
        .take(3)
        .map(|seed| {
            let small = smallest(written(seed), said);
            format!("seed {seed}: {}\n{}", said(&small)[0], spelled(&small))
        })
        .collect()
}

fn said(sections: &[Section]) -> Vec<String> {
    let source = text(sections);
    let counts = !inputs(&kinds(&LOADER, &[&Program::read(&source)]), &Scene::at_rest(&LOADER)).resting.is_empty();
    if counts { Vec::new() } else { disagreements(&LOADER, &source, 24) }
}

#[test]
fn an_ini_made_at_random_draws_what_a_concrete_run_draws_at_every_state() {
    let found = wrong(0..200, &said, &text);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
#[ignore = "as many inis as CLEF_INIS says"]
fn as_many_inis_made_at_random_as_asked_draw_what_a_concrete_run_draws() {
    let count = std::env::var("CLEF_INIS").ok().and_then(|n| n.parse().ok()).expect("set CLEF_INIS to a number");
    let found = wrong(0..count, &said, &text);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

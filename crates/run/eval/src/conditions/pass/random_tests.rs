// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt::Write;

use xxmi_tried::{Trial, Tried};

use super::super::machine::{self, Beside, Under};
use super::super::{Joins, HOME};
use xxmi_framework_table::{fixture::LOADER, Does, Framework, Library, List};
use xxmi_host::{Host, Scene};
use xxmi_given::Inputs;
use xxmi_program::{Program, Role};

const SEEDS: u64 = 400;
const SHADERS: [&str; 6] = ["ps == 1000", "ps == 1001", "ps != 1001", "ps == 1002", "ps > 1000", "ps == 0"];
const COPIES: [&str; 8] = ["Resource\\Sheets\\Diffuse = ref ResourceA", "run = CommandList\\Sheets\\SetTextures", "ps-t1 = ref Resource\\Sheets\\Diffuse", "ps-t2 = null", "ResourceA = ref ps-t1", "ps-t1 = ref ResourceFull", "ResourceC = ref ResourceB", "ps-t0 = ref ResourceC unless_null"];
const DIFFUSE: Role = Role::new("diffuse");
const SHEETED: Framework = Framework {
    libraries: &[Library { namespace: "sheets", slot: None, spellings: &[("diffuse", DIFFUSE)], lists: &[List { name: "settextures", sets: &[DIFFUSE], at: &[0], reads: &[], numbers: &[], does: Does::Binds }] }],
    ..LOADER
};
const REST: &str = "[CustomShaderS]\nvs = Quad.hlsl\nps = Assemble.hlsl\no0 = set_viewport ResourceFull\ndraw = 4, 0\n[ResourceA]\nfilename = a.dds\n[ResourceB]\nfilename = b.dds\n[ResourceC]\n[ResourceFull]\n";

struct Writer {
    seed: u64,
    draws: usize,
    variables: Vec<&'static str>,
    lists: Vec<&'static str>,
    out: String,
}

impl Writer {
    fn below(&mut self, of: usize) -> usize {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 33) as usize % of
    }

    fn of(&mut self, all: &[&'static str]) -> &'static str {
        all[self.below(all.len())]
    }

    fn line(&mut self, line: &str) {
        writeln!(self.out, "{line}").unwrap();
    }

    fn condition(&mut self) -> String {
        let (shader, variable, held) = (self.of(&SHADERS), self.of(&self.variables.clone()), self.below(3));
        match self.below(7) {
            0..=2 => shader.into(),
            3 => format!("{shader} && {variable} == {held}"),
            4 => format!("{shader} || {variable} == {held}"),
            _ => format!("{variable} == {held}"),
        }
    }

    fn draw(&mut self) {
        self.draws += 3;
        self.line(&format!("drawindexed = {}, 0, 0", self.draws));
    }

    fn body(&mut self, depth: usize, lists: bool) {
        for _ in 0..1 + self.below(4) {
            match self.below(if depth > 0 { 11 } else { 8 }) {
                0 | 1 => {
                    let variable = self.of(&self.variables.clone());
                    let phase = self.of(&["post ", "", "", "", "", "", "", ""]);
                    let value = if self.below(5) == 0 { format!("{variable} + 1") } else { self.below(3).to_string() };
                    self.line(&format!("{phase}{variable} = {value}"));
                }
                2..=4 => {
                    let (slot, resource) = (self.below(4), self.of(&["A", "B", "C"]));
                    self.line(&format!("ps-t{slot} = Resource{resource}"));
                }
                5 => {
                    let copy = self.of(&COPIES);
                    self.line(copy);
                }
                6 => self.draw(),
                7 if lists => {
                    let list = self.of(&self.lists.clone());
                    self.line(&format!("run = {list}"));
                }
                7 => {}
                _ => self.branch(depth - 1, lists),
            }
        }
    }

    fn branch(&mut self, depth: usize, lists: bool) {
        for word in ["if", "elif"] {
            if word == "if" || self.below(3) == 0 {
                let condition = self.condition();
                self.line(&format!("{word} {condition}"));
                self.body(depth, lists);
            }
        }
        if self.below(2) == 0 {
            self.line("else");
            self.body(depth, lists);
        }
        self.line("endif");
    }

    fn ini(&mut self, own: &str, tags: usize) -> String {
        self.line(&format!("namespace = {own}"));
        for tag in 0..tags {
            self.line(&format!("[ShaderOverride{tag}]\nhash = {}\nfilter_index = {}", tag + 1, 1000 + tag));
        }
        self.line("[Constants]\nglobal $x = 0\nglobal $y = 0\nglobal persist $switch = 0\n[KeyS]\nkey = 1\ntype = cycle\n$switch = 0,1");
        if self.below(3) == 0 {
            self.line("[Present]");
            self.body(1, false);
        }
        for section in 0..1 + self.below(4) {
            let hash = self.of(&["11111111", "22222222"]);
            let range = self.of(&["", "match_first_index = 0\nmatch_index_count = 3\n", "match_first_index = 3\nmatch_index_count = 3\n"]);
            self.line(&format!("[TextureOverride{section}]\nhash = {hash}\n{range}"));
            self.body(2, true);
            self.draw();
        }
        self.line("[CommandListL]");
        self.body(1, false);
        self.line(REST);
        std::mem::take(&mut self.out)
    }
}

fn written(seed: u64) -> Vec<(&'static str, String)> {
    let mut writer = Writer { seed: seed * 7919 + 13, draws: 0, variables: vec!["$x", "$y", "$switch", "$\\Theirs\\x"], lists: vec!["CommandListL", "CustomShaderS", "CommandList\\Theirs\\L"], out: String::new() };
    (0..5).for_each(|_| _ = writer.below(2));
    let (two, tags) = (writer.below(2) == 0, 1 + writer.below(3));
    if !two {
        writer.variables.pop();
        writer.lists.pop();
        return vec![("mine.ini", writer.ini("Mine", tags))];
    }
    let mine = writer.ini("Mine", tags);
    (writer.variables[3], writer.lists[2]) = ("$\\Mine\\x", "CommandListL");
    let tags = tags * writer.below(2);
    vec![("mine.ini", mine), ("theirs.ini", writer.ini("Theirs", tags))]
}

#[test]
fn what_a_part_does_under_each_shader_is_what_an_ini_read_under_that_shader_alone_does() {
    let (scene, mut told) = (Scene::at_rest(&SHEETED), 0);
    for seed in 0..SEEDS {
        let texts = written(seed);
        let programs = Program::read_beside(&[], &texts.iter().map(|(name, text)| (*name, text.as_str())).collect::<Vec<_>>());
        let programs: Vec<&Program> = programs.iter().collect();
        let hosts: Vec<&dyn Host> = programs.iter().map(|_| &scene as &dyn Host).collect();
        let reach = xxmi_program::reaching(&programs);
        for (at, home) in programs.iter().enumerate() {
            let choices = xxmi_tried::choices(home, &programs, scene.framework().tags());
            let runs = choices.iter().map(Vec::len).max().unwrap_or(0);
            let joins = Joins::default();
            let pins = |run: usize| choices.iter().map(|of| of[run % of.len()].clone()).collect::<Vec<_>>();
            let beside = |pins: &_| Beside::of(&programs, &hosts, &reach, at, Some(pins));
            let base = pins(0);
            let (_, mut tried) = machine::tried((home, hosts[at]), (&Inputs::default(), &Default::default()), beside(&base), Under { pins: Some(&base), tries: &choices, joins: Some(&joins) });
            for under in 0..runs {
                let pins = pins(under);
                let alone = machine::run((home, hosts[at]), (&Inputs::default(), &Default::default()), beside(&pins), Under { pins: Some(&pins), joins: Some(&joins), ..Under::default() });
                let statements = alone.index.statements.max(1);
                for part in 0..choices.len() {
                    let ours = |row: usize| home.index.entries.iter().position(|had| *had == Some(row)).is_some_and(|entry| xxmi_program::set_of(home, entry, choices.len()) == part);
                    let shots = alone.shots.iter().filter(|(key, _)| ours(key.0 / statements) && (key.1 != HOME || key.2 == HOME)).map(|(key, shots)| (*key, shots.clone())).collect();
                    let ran = alone.ran.iter().filter(|(line, _)| ours(*line / statements)).map(|(line, when)| (*line, when.clone())).collect();
                    let beside = vec![tried.of[part][under].clone(), vec![tried.trials.len()]];
                    tried.trials.push(Trial { shots, ran });
                    let two = Tried { trials: std::mem::take(&mut tried.trials), of: vec![beside] };
                    let (made, _) = two.parts(0).expect("two ways to have read it");
                    assert!(made[0] == made[1], "seed {seed}, part {part} of {}, shader {under}\n{}", texts[at].0, texts.iter().map(|(_, text)| text.as_str()).collect::<String>());
                    drop(made);
                    tried.trials = two.trials;
                    told += 1;
                }
            }
        }
    }
    assert!(told > SEEDS as usize);
}

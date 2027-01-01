// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A list one section runs several times over, each run posing what it draws by a pass of its own: read as so many lists
//! and passes, each run once, since a reader tells a pass from another by its section.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use xxmi_expr::{Binary, Node};

use crate::{bytes, statement, Document, Fate, Flow, Kind, Line, Optimistic, Origin, SectionKind};

// What stands between a section's name and which run of it a copy is.
const MARK: char = '~';

// What stands before the first copy, which no ini holds: an author's own section of a copy's name is no copy.
const HEAD: &str = "; each list run again, apart";

// What the copies may add to a source smaller than it, in bytes: each holds a list whole, so a few lines could ask for
// any length.
const COPIED: usize = 1 << 16;

// The fewest bytes a copied section takes: its name in brackets, and its line.
const SECTION: usize = 4;

// The most runs of a list, and arms of an `if` they stand in, compared to tell two runs apart, which a mod's few runs
// take some tens of.
const COMPARED: usize = 1 << 20;

/// `source` with every run past the first of a list that dispatches a pass and then draws, made from one section on one
/// way through it, naming a copy of the list, whose passes are copies too; `None` where it runs none so. The copies
/// stand after every line of `source`, and each line keeps its number.
pub fn apart(source: &str) -> Option<String> {
    let dispatches = |line: &str| line.trim_start().get(..8).is_some_and(|key| key.eq_ignore_ascii_case("dispatch"));
    if bytes::is_wide(source.as_bytes()) || !source.lines().any(dispatches) {
        return None;
    }
    let document = Document::parse(source.as_bytes(), Origin::Included);
    let lists = lists(&document);
    if lists.is_empty() || document.stop().is_some() {
        return None;
    }
    let mut renamed: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
    let mut walk = Walk { document: &document, lists: &lists, moved: OnceCell::new(), left: COMPARED };
    for section in (0..document.sections().len() as u32).filter(|&at| document.sections()[at as usize].fate == Fate::Kept) {
        walk.repeats(section, &mut renamed)?;
    }
    let copies: BTreeSet<(u32, u32)> = renamed.values().copied().collect();
    if copies.iter().map(|(list, _)| 1 + lists[list].len()).sum::<usize>() > COPIED / SECTION {
        return None;
    }
    let names: BTreeSet<String> = document.sections().iter().filter(|section| section.fate == Fate::Kept).map(|section| text(&document, section.name).to_ascii_lowercase()).collect();
    let named = |at: u32| text(&document, document.sections()[at as usize].name);
    let taken = |at: u32, n: u32| names.contains(&copy(named(at), n).to_ascii_lowercase());
    if copies.is_empty() || copies.iter().any(|&(list, n)| taken(list, n) || lists[&list].values().any(|&pass| taken(pass, n))) {
        return None;
    }
    let mut out = String::with_capacity(source.len() * 2);
    for (at, line) in document.lines().iter().enumerate() {
        match renamed.get(&(at as u32)) {
            Some(&(list, n)) => out.push_str(&rerun(&document, line, &copy(named(list), n))),
            None => out.push_str(text(&document, line.at)),
        }
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(HEAD);
    out.push('\n');
    let passes: BTreeSet<(u32, u32)> = copies.iter().flat_map(|&(list, n)| lists[&list].values().map(move |&pass| (pass, n))).collect();
    for &(section, n) in copies.iter().chain(&passes) {
        out.push_str(&format!("[{}]\n", copy(named(section), n)));
        for (at, line) in document.body(section) {
            let run = lists.get(&section).and_then(|runs| runs.get(&at));
            let line = run.map_or_else(|| text(&document, line.at).to_string(), |&pass| rerun(&document, &line, &copy(named(pass), n)));
            out.push_str(line.trim_end_matches(['\r', '\n']));
            out.push('\n');
        }
        if out.len() > source.len() + COPIED.max(source.len()) {
            return None;
        }
    }
    Some(out)
}

/// The section of an ini that a name in its answer stands for: the one [`apart`] copied where the name is a copy's, or
/// itself. `document` is the ini, as its author wrote it or as [`apart`] gave it.
pub fn original<'n>(document: &Document, name: &'n str) -> &'n str {
    let own = |at: u32| document.sections()[at as usize].header < end(document);
    match document.section_named(name.as_bytes()).is_some_and(own) {
        true => name,
        false => copied(name),
    }
}

/// `name` as it is without which copy made by [`apart`] it says it is, where it says so.
pub fn copied(name: &str) -> &str {
    name.rsplit_once(MARK).filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map_or(name, |(name, _)| name)
}

/// The line of `document` a line of a copy made by [`apart`] was copied from, or its own number.
pub(crate) fn origin(document: &Document, line: u32) -> u32 {
    let own = || {
        let at = document.section_holding(line)?;
        let name = text(document, document.sections()[at as usize].name);
        let from = document.section_named(Some(copied(name)).filter(|from| from.len() < name.len() && end(document) <= line)?.as_bytes())?;
        document.body(from).nth((line - document.sections()[at as usize].header).checked_sub(1)? as usize)
    };
    own().map_or(line, |(at, _)| at)
}

/// A line of `document` as its author counts it, from 1, and which copy made by [`apart`] it is of, where it is of one.
pub fn counted(document: &Document, line: u32) -> String {
    let (from, at) = (origin(document, line), document.section_holding(line));
    let name = at.filter(|_| from != line).map_or("", |at| text(document, document.sections()[at as usize].name));
    format!("{}{}", from + 1, &name[copied(name).len()..])
}

/// The line the copies made by [`apart`] start at, past the end where there is none.
pub(crate) fn end(document: &Document) -> u32 {
    let copies = || document.sections().iter().filter(|section| copied(text(document, section.name)).len() < text(document, section.name).len());
    let first = copies().map(|section| section.header).find(|&header| header.checked_sub(1).is_some_and(|above| text(document, document.lines()[above as usize].at).trim_end() == HEAD));
    first.unwrap_or(document.lines().len() as u32)
}

// A variable's name without the namespace it is spelled in, as one line may spell it and the next leave it out.
fn bare(name: &str) -> String {
    name.trim_start_matches('$').rsplit('\\').next().unwrap_or_default().to_ascii_lowercase()
}

fn copy(name: &str, n: u32) -> String {
    format!("{name}{MARK}{n}")
}

fn text<'s>(document: &Document<'s>, span: crate::Span) -> &'s str {
    std::str::from_utf8(document.text(span)).unwrap_or_default()
}

fn rerun(document: &Document, line: &Line, target: &str) -> String {
    let Kind::Entry { key, .. } = line.kind else { return text(document, line.at).to_string() };
    format!("{} = {target}\n", text(document, key))
}

fn ran(document: &Document, line: &Line, want: SectionKind) -> Option<u32> {
    let Kind::Entry { key, value } = line.kind else { return None };
    let (key, target) = (document.text(key), document.text(value).trim_ascii());
    (statement::may_run(key) && matches!(statement::run_phase(key), Some(statement::Phase::Default | statement::Phase::Pre)) && SectionKind::of(target) == want).then(|| document.section_named(target)).flatten()
}

// Each list that dispatches a pass and then draws, with the line each of its passes is run on.
fn lists(document: &Document) -> BTreeMap<u32, BTreeMap<u32, u32>> {
    let of = |want: SectionKind| (0..document.sections().len() as u32).filter(move |&at| document.sections()[at as usize].fate == Fate::Kept && document.sections()[at as usize].kind == want);
    let keyed = |line: &Line, word: &[u8]| matches!(line.kind, Kind::Entry { key, .. } if document.text(key).eq_ignore_ascii_case(word));
    let passes: BTreeSet<u32> = of(SectionKind::CustomShader).filter(|&at| document.body(at).any(|(_, line)| keyed(&line, b"dispatch"))).collect();
    let runs = |list: u32| {
        let runs: BTreeMap<u32, u32> = document.body(list).filter_map(|(at, line)| Some((at, ran(document, &line, SectionKind::CustomShader).filter(|pass| passes.contains(pass))?))).collect();
        let (first, _) = runs.first_key_value()?;
        document.body(list).any(|(at, line)| at > *first && keyed(&line, b"drawindexed")).then_some(runs)
    };
    if passes.is_empty() { BTreeMap::new() } else { of(SectionKind::CommandList).filter_map(|at| Some((at, runs(at)?))).collect() }
}

// An arm of an `if` the walk stands in, what it says a variable holds or does not, and the arm that one stands in.
struct Arm {
    of: usize,
    then: bool,
    says: Vec<(String, f32, bool)>,
    above: Option<usize>,
}

// An `if` the walk is inside: where its `else` and its end stand, and its arm.
struct Inside {
    split: usize,
    end: usize,
    arm: usize,
}

struct Walk<'d> {
    document: &'d Document<'d>,
    lists: &'d BTreeMap<u32, BTreeMap<u32, u32>>,
    // Each variable a line sets that a section's run may pass between two lines of it.
    moved: OnceCell<BTreeSet<String>>,
    left: usize,
}

impl Walk<'_> {
    // Each line of `section` that runs a list again, with the list and which copy of it runs there: the first no run that
    // may be on the same way names. `None` past the work this is worth.
    fn repeats(&mut self, section: u32, out: &mut BTreeMap<u32, (u32, u32)>) -> Option<()> {
        let (document, lists) = (self.document, self.lists);
        let run = |line: &Line| ran(document, line, SectionKind::CommandList).filter(|list| lists.contains_key(list));
        let mut met = BTreeSet::new();
        if document.body(section).filter_map(|(_, line)| run(&line)).all(|list| met.insert(list)) {
            return Some(());
        }
        let read = statement::read(document, section, &Optimistic);
        let (mut arms, mut inside): (Vec<Arm>, Vec<Inside>) = (Vec::new(), Vec::new());
        let mut runs: BTreeMap<u32, Vec<(u32, Option<usize>)>> = BTreeMap::new();
        for (at, flow) in read.flow.iter().enumerate() {
            while inside.pop_if(|inside| inside.end == at).is_some() {}
            match *flow {
                Flow::If { head, then, otherwise, end: Some(_) } => {
                    let split = at + 1 + then as usize;
                    let halves = matches!(read.flow.get(split), Some(Flow::Split(_)));
                    let above = inside.last().map(|inside| inside.arm);
                    // `[Present]` sets its variables as it runs, where other sections find them as it left them.
                    let says = if document.sections()[section as usize].kind == SectionKind::Present { Vec::new() } else { self.says(&read, &read.lines[head as usize].statement) };
                    // Not all of several holding says nothing of one.
                    let not = if let [(name, value, true)] = &says[..] { vec![(name.clone(), *value, false)] } else { Vec::new() };
                    arms.push(Arm { of: at, then: true, says, above });
                    arms.push(Arm { of: at, then: false, says: not, above });
                    inside.push(Inside { split, end: split + otherwise as usize + usize::from(halves), arm: arms.len() - 2 });
                }
                Flow::Split(_) => {
                    if let Some(inside) = inside.last_mut().filter(|inside| inside.split == at) {
                        inside.arm += 1;
                    }
                }
                Flow::Line(line) => {
                    let line = read.lines[line as usize].line;
                    let Some(list) = run(&document.lines()[line as usize]) else { continue };
                    let here = inside.last().map(|inside| inside.arm);
                    let before = runs.entry(list).or_default();
                    self.left = self.left.checked_sub(before.len())?;
                    let mut taken = BTreeSet::new();
                    for &(n, there) in before.iter() {
                        if !taken.contains(&n) && !self.parted(&arms, here, there)? {
                            taken.insert(n);
                        }
                    }
                    let n = (1..).find(|n| !taken.contains(n)).unwrap_or(1);
                    before.push((n, here));
                    if n > 1 {
                        out.insert(line, (list, n));
                    }
                }
                _ => {}
            }
        }
        Some(())
    }

    // Whether no way through a section passes both arms.
    fn parted(&mut self, arms: &[Arm], here: Option<usize>, there: Option<usize>) -> Option<bool> {
        let above = |arm: Option<usize>| std::iter::successors(arm, |&arm| arms[arm].above).map(|arm| &arms[arm]);
        for a in above(here) {
            for b in above(there) {
                self.left = self.left.checked_sub(1 + a.says.len() * b.says.len())?;
                let denied = |(name, value, is): &(String, f32, bool)| b.says.iter().any(|(had, other, was)| had == name && if *is && *was { value != other } else { is != was && value == other });
                if a.of == b.of && a.then != b.then || a.says.iter().any(denied) {
                    return Some(true);
                }
            }
        }
        Some(false)
    }

    // What a condition says each variable that nothing moves as a section runs holds, where it holds.
    fn says(&self, read: &statement::List, condition: &statement::Statement) -> Vec<(String, f32, bool)> {
        let (mut says, mut left) = (Vec::new(), match condition {
            statement::Statement::If(condition) | statement::Statement::ElseIf(condition) => vec![*condition],
            _ => Vec::new(),
        });
        while let Some(condition) = left.pop() {
            match read.nodes.get(condition) {
                Node::Binary(Binary::And, a, b) => left.extend([a, b]),
                Node::Binary(Binary::Eq, a, b) => {
                    if let (Node::Variable(name), Node::Number { value, .. }) | (Node::Number { value, .. }, Node::Variable(name)) = (read.nodes.get(a), read.nodes.get(b)) {
                        says.push((bare(text(self.document, name)), value, true));
                    }
                }
                _ => {}
            }
        }
        says.retain(|(name, ..)| !self.moved().contains(name));
        says
    }

    fn moved(&self) -> &BTreeSet<String> {
        self.moved.get_or_init(|| {
            let document = self.document;
            let runs = |kind: SectionKind| !matches!(kind, SectionKind::Constants | SectionKind::Present | SectionKind::Key | SectionKind::Preset);
            let sections = (0..document.sections().len() as u32).filter(|&at| runs(document.sections()[at as usize].kind));
            let lines = sections.flat_map(|at| document.body(at));
            let set = |(_, line): (u32, Line)| match line.kind {
                // `if $x == 1` is split at its first `=` too.
                Kind::Entry { key, value } if !text(document, value).starts_with('=') => {
                    let key = text(document, key).split_ascii_whitespace().last()?;
                    let set = if key.eq_ignore_ascii_case("store") { text(document, value).split(',').next()?.trim() } else { key };
                    set.starts_with('$').then(|| bare(set))
                }
                _ => None,
            };
            lines.filter_map(set).collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{apart, original};
    use crate::{draw_line_numbers, Document, Origin};

    const SPLIT: &str = "[TextureOverrideA]\nif $x == 0\n    run = CommandListPosed\nelse\n    $set = 1\n    run = CommandListPosed\n    $set = 2\n    run = CommandListPosed\nendif\nrun = CommandListPosed\n[CommandListPosed]\nrun = CustomShaderPose\ndrawindexed = $n, 0, 0\n[CustomShaderPose]\ncs = Pose.hlsl\nx150 = $set\ndispatch = 1, 1, 1\n[CommandListLast]\ndrawindexed = 3, 0, 0";

    #[test]
    fn a_list_run_again_on_one_way_through_a_section_is_a_copy_running_copies_of_its_passes_and_its_draws_keep_their_numbers() {
        let made = apart(SPLIT).unwrap();
        let runs: Vec<&str> = made.lines().filter_map(|line| line.trim().strip_prefix("run = ")).collect();
        assert_eq!(runs, ["CommandListPosed", "CommandListPosed", "CommandListPosed~2", "CommandListPosed~3", "CustomShaderPose", "CustomShaderPose~2", "CustomShaderPose~3"]);
        assert_eq!(made.matches("x150 = $set").count(), 3);
        assert_eq!(draw_line_numbers(&made), draw_line_numbers(SPLIT));
        let document = Document::parse(made.as_bytes(), Origin::Included);
        let drawn: Vec<u32> = (0..).zip(made.lines()).filter(|(_, line)| line.starts_with("drawindexed = $n")).map(|(at, _)| super::origin(&document, at)).collect();
        assert_eq!(drawn, [12, 12, 12]);
        let counted: Vec<String> = (0..).zip(made.lines()).filter(|(_, line)| line.starts_with("drawindexed = $n")).map(|(at, _)| super::counted(&document, at)).collect();
        assert_eq!(counted, ["13", "13~2", "13~3"]);
        assert_eq!(["CustomShaderPose~3", "CustomShaderPose"].map(|name| original(&document, name)), ["CustomShaderPose"; 2]);
        let own = format!("{}\n[CustomShaderPose~2]\ncs = Other.hlsl\nx150 = $set\ndispatch = 1, 1, 1\n", SPLIT.replace("    $set = 2\n    run = CommandListPosed\n", "").replace("run = CommandListPosed\n[CommandListPosed]", "[CommandListPosed]").replace("drawindexed = 3, 0, 0", "x = 1") + "\n[CommandListPosed~2]\nrun = CustomShaderPose\ndrawindexed = $n, 0, 0");
        let document = Document::parse(own.as_bytes(), Origin::Included);
        let last = own.lines().position(|line| line == "[CommandListPosed~2]").unwrap() + 2;
        assert_eq!((apart(&own), super::origin(&document, last as u32), draw_line_numbers(&own).last()), (None, last as u32, Some(&last)), "an author's own section of such a name is no copy");
        assert_eq!(["CommandListPosed~2", "CustomShaderPose~3", "Custom~Shader"].map(|name| original(&document, name)), ["CommandListPosed~2", "CustomShaderPose", "Custom~Shader"]);
    }

    #[test]
    fn the_runs_of_a_list_are_counted_on_the_way_that_runs_it_most_as_the_loader_parts_the_ways() {
        let rest = SPLIT.split_once("[CommandListPosed]").unwrap().1;
        let run = "run = CommandListPosed";
        for (body, last) in [
            (format!("if $x == 0\n{run}\nelse junk\n{run}\nendif"), "CommandListPosed~2"),
            (format!("if $x == 0\n{run}\nif $y == 0\n{run}\n{run}\nelse\n$z = 1\nendif\nelif $x == 1\n{run}\nelse\n$z = 2\nendif\n{run}"), "CommandListPosed~4"),
        ] {
            let made = apart(&format!("[TextureOverrideA]\n{body}\n[CommandListPosed]{rest}")).unwrap();
            let runs: Vec<&str> = made.lines().filter_map(|line| line.strip_prefix("run = CommandList")).collect();
            assert_eq!(runs.last().copied(), last.strip_prefix("CommandList"), "{body}");
        }
    }

    #[test]
    fn a_list_run_once_on_each_way_or_drawing_by_no_pass_is_left_as_it_is() {
        let once = "[TextureOverrideA]\nif $x == 0\nrun = CommandListPosed\nelif $x == 1\nrun = CommandListPosed\nendif\n";
        let rest = SPLIT.split_once("[CommandListPosed]").unwrap().1;
        assert_eq!(apart(&format!("{once}[CommandListPosed]{rest}")), None);
        let apart_by = |first: &str, between: &str, second: &str| apart(&format!("[TextureOverrideA]\nif {first}\nrun = CommandListPosed\nendif\n{between}if {second}\nrun = CommandListPosed\nendif\n[CommandListPosed]{rest}")).is_some();
        let (one, other) = ("$x == 0", "$y == 1 && $X == 1");
        assert_eq!([apart_by(one, "", other), apart_by(one, "$x = 1\n", other), apart_by(one, "", "$y == 1"), apart_by("$x == 1 && $y == 2", "", "$x == 1")], [false, true, true, true]);
        assert_eq!([r"$\mine\x = 1", "pre $x = 1", "store = $x, ResourceNow, 1"].map(|set| apart_by(one, &format!("{set}\n"), other)), [true; 3]);
        assert_eq!(apart(&SPLIT.replace("run = CustomShaderPose\n", "")), None);
        assert_eq!(apart(&format!("{SPLIT}\n[CommandListPosed~2]\n$x = 1\n")), None);
        let many = format!("[TextureOverrideA]\n{}[CommandListPosed]\n{}", "run = CommandListPosed\n".repeat(20_000), SPLIT.split_once("[CommandListPosed]").unwrap().1);
        assert_eq!(apart(&many), None);
    }
}

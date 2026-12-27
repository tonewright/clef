// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Testing a declared component with a constant changed in one member of a load set.

use xxmi_host::Scene;
use xxmi_program::Program;
use crate::{Framework, Mod, Refused};

/// A declaration probe retains the original load-set names without offering instruction access.
pub struct Probe {
    program: Program,
    framework: &'static Framework,
    lines: Vec<(String, usize)>,
    any: bool,
}

impl Mod {
    /// Resolve declaration probes together, in request order. Unknown paths or excessive work fail the selection.
    pub fn with_probes<T: Send>(&self, paths: &[&str], run: impl FnOnce(&[Probe]) -> T + Send) -> Result<T, Refused> {
        let places = self.places(paths)?;
        let framework = self.gathered.framework();
        xxmi_gathered::bounded(|| {
            let probes: Vec<_> = self.gathered.programs(&places).into_iter().zip(places).map(|(program, at)| {
                let text = &self.gathered.inis()[at].text;
                let numbers = xxmi_syntax::draw_line_numbers(text);
                let shape = xxmi_ini::shape(framework, text);
                let mut lines = Vec::new();
                for call in shape.calls.iter().filter(|c| c.count != 0) {
                    for &ordinal in call.ordinal.iter().chain(&call.ordinals) {
                        if let Some(&line) = numbers.get(ordinal) {
                            lines.push((format!("textureoverridecomponent{}", call.component), line));
                        }
                    }
                }
                Probe { program, framework, lines, any: !shape.calls.is_empty() }
            }).collect();
            run(&probes)
        }).ok_or(Refused::TooLarge)
    }
}

impl Probe {
    /// Whether this ini declares any component calls, including a zero count.
    pub fn has_calls(&self) -> bool { self.any }

    /// The initial number declared for a variable.
    pub fn declared(&self, name: &str) -> Option<f64> { self.program.declared(name) }

    /// Whether any nonempty numbered component runs with an optional constant held.
    pub fn draws(&self, held: Option<(&str, i32)>) -> bool {
        let pinned = held.map(|(name, value)| (name.to_owned(), f64::from(value))).into_iter().collect();
        let settled = xxmi_settle::settle(&self.program, &Scene::drawing(self.framework, &self.program), &pinned);
        self.lines.iter().any(|(section, line)| settled.ran(section, *line))
    }
}

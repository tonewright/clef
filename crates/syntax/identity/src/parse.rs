// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::statement::declarations;
use xxmi_syntax::{Document, Kind, Origin, SectionKind, Span};

use super::ModIni;

/// Parse one mod's ini, as the loader reads it.
///
/// Permissive by design: unknown sections and directives are skipped, never
/// rejected. What the loader itself refuses is not read: a section it drops as a
/// duplicate and everything in it, a `key =` with no value, a declaration it
/// would not make.
pub fn parse(source: &str) -> ModIni {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let document = Document::parse(source.as_bytes(), Origin::Included);
    let lines = xxmi_syntax::kept::kept(source, &document);
    let text = |span: Span| &source[span.from as usize..span.to as usize];

    let declared = document.declared_namespace().map(|value| String::from_utf8_lossy(value).into_owned());
    let mut out = ModIni { namespace: declared, ..ModIni::default() };
    let mut section = Section::Other;

    for (no, line) in document.lines().iter().enumerate() {
        // The loader's own namespace line, before any header; a `namespace` inside a section is a directive it
        // does not know.
        if let Kind::Namespace { .. } = line.kind {
            continue;
        }
        if lines[no].is_empty() {
            continue;
        }
        let (key, value) = match line.kind {
            Kind::Header { name } => {
                let name = text(name);
                let lower = name.to_ascii_lowercase();
                let kind = SectionKind::of(name.as_bytes());
                // **A shader is something overridden too.** `is_entry_point` asks whether the loader has anything to
                // act on, and `[ShaderOverride*]` and `[ShaderRegex*]` are two things it acts on -- one by hash, one
                // by patching every shader that matches a pattern. A mod made of those and no texture read as a
                // fragment, which the health screen calls "no usable ini" and "enabled but cannot load", of a mod
                // that works.
                out.has_overrides |= matches!(kind, SectionKind::TextureOverride | SectionKind::ShaderOverride | SectionKind::ShaderRegex);
                section = Section::of(kind, &lower);
                continue;
            }
            Kind::Entry { key, value } => (text(key), text(value)),
            _ => continue,
        };

        match &section {
            Section::ResourceModName => data_value(key, value, &mut out.name),
            Section::ResourceModAuthor => data_value(key, value, &mut out.author),
            Section::ResourceModDesc => data_value(key, value, &mut out.description),
            Section::ResourceModLink => data_value(key, value, &mut out.link),
            Section::Constants | Section::Other => {}
        }
    }

    constants(source, &document, &mut out);
    out
}

/// What `[Constants]` declares, as the loader's first pass over it makes the declarations: the identity WWMI Tools
/// writes there, and every persistent variable. A declaration need not initialise: `global persist $ActiveCharacter`
/// alone is a variable the loader starts at zero, and two mods in a real library write it that way.
fn constants(source: &str, document: &Document, out: &mut ModIni) {
    let text = |span: Span| &source[span.from as usize..span.to as usize];
    for (name, value, persist) in declarations(document) {
        let var = &text(name)[1..];
        let value = value.map(text);
        match var.to_ascii_lowercase().as_str() {
            "object_guid" => out.object_guid = value.and_then(|v| v.parse().ok()),
            "mesh_vertex_count" => out.mesh_vertex_count = value.and_then(|v| v.parse().ok()),
            "shapekey_vertex_count" => out.shapekey_vertex_count = value.and_then(|v| v.parse().ok()),
            // Only persistent variables survive a game restart, which is what makes them user-facing variants.
            // The exporter's bookkeeping globals ($mod_id, $state_id, …) are not persistent.
            _ if persist => out.variables.push(var.to_string()),
            _ => {}
        }
    }
}

enum Section {
    Constants,
    ResourceModName,
    ResourceModAuthor,
    ResourceModDesc,
    ResourceModLink,
    Other,
}

impl Section {
    fn of(kind: SectionKind, lower: &str) -> Self {
        match (kind, lower) {
            (SectionKind::Constants, _) => Self::Constants,
            (_, "resourcemodname") => Self::ResourceModName,
            (_, "resourcemodauthor") => Self::ResourceModAuthor,
            (_, "resourcemoddesc") => Self::ResourceModDesc,
            (_, "resourcemodlink") => Self::ResourceModLink,
            _ => Self::Other,
        }
    }
}

fn data_value(key: &str, value: &str, slot: &mut Option<String>) {
    if key.eq_ignore_ascii_case("data") {
        if let Some(clean) = clean_data(value) {
            *slot = Some(clean);
        }
    }
}

/// Unwrap `data = "..."` and reject the exporter's placeholders — surfacing
/// them would put a fake author on half a library.
fn clean_data(raw: &str) -> Option<String> {
    const PLACEHOLDERS: [&str; 5] = [
        "unnamed mod",
        "unknown author",
        "empty mod description",
        "empty mod link",
        "empty mod logo",
    ];
    let v = raw.trim().trim_matches('"').trim();
    (!v.is_empty() && !PLACEHOLDERS.contains(&v.to_ascii_lowercase().as_str()))
        .then(|| v.to_string())
}


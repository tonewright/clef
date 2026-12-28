// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{copy, is, starts, Arguments, Draw, Reader, Statement};
use xxmi_expr::Expr;
use xxmi_expr::names::Referent;
use crate::{SectionKind, Span};

// `drawindexedinstancedindirect`, the longest command: a longer key is none of them.
const LONGEST: usize = 28;

fn named(reader: &Reader, referent: Referent, name: Span) -> bool {
    reader.names.section(referent, reader.bytes(name))
}

pub(super) fn runs(key: &[u8]) -> bool {
    is(key, "run")
}

/// The commands `ParseCommandListGeneralCommands` knows, by key.
pub(super) fn general(reader: &mut Reader, key: Span, value: Span) -> Option<Statement> {
    let k = reader.bytes(key);
    let v = reader.bytes(value);
    if starts(k, "commandlist") {
        return copy::copy_command_list(reader, key, value);
    }
    if starts(k, "filter") {
        return copy::copy_filter(reader, key, value);
    }
    if runs(k) && is(v, "SnapshotInitialTextures") {
        return Some(Statement::SnapshotTextures);
    }
    if runs(k) && is(v, "RestoreInitialTextures") {
        return Some(Statement::RestoreTextures);
    }
    if runs(k) {
        let referent = SectionKind::of(v).run()?;
        return named(reader, referent, value).then_some(Statement::Run { referent, target: value });
    }
    let mut lower = [0u8; LONGEST];
    if k.len() > lower.len() {
        return None;
    }
    let lower = &mut lower[..k.len()];
    lower.copy_from_slice(k);
    lower.make_ascii_lowercase();
    match &*lower {
        b"checktextureoverride" => copy::check(reader, value),
        b"preset" | b"exclude_preset" => named(reader, Referent::Preset, value)
            .then_some(Statement::Preset { name: value, exclude: *lower == *b"exclude_preset" }),
        b"handling" if is(v, "skip") => Some(Statement::Skip),
        b"handling" if is(v, "abort") => Some(Statement::Abort),
        b"reset_per_frame_limits" => {
            let kind = SectionKind::of(v);
            let resource = kind == SectionKind::Resource && !named(reader, Referent::Resource, value);
            let shader = kind.run() == Some(Referent::CustomShader) && !named(reader, Referent::CustomShader, value);
            (!resource && !shader).then_some(Statement::ResetPerFrameLimits)
        }
        b"clear" => copy::clear(reader, value),
        b"analyse_options" => Some(Statement::AnalyseOptions),
        b"dump" => copy::dump(reader, value),
        b"special" if is(v, "upscaling_switch_bb") || is(v, "draw_3dmigoto_overlay") => Some(Statement::Special),
        b"store" => copy::store(reader, value),
        _ => draw(reader, lower, value),
    }
}

pub(super) fn draw(reader: &mut Reader, key: &[u8], value: Span) -> Option<Statement> {
    let v = reader.bytes(value);
    let auto = is(v, "auto");
    let (call, count, indirect) = match key {
        b"draw" if is(v, "from_caller") => (Draw::FromCaller, 0, false),
        b"draw" if auto => (Draw::AutoVertexCount, 0, false),
        b"draw" => (Draw::Draw, 2, false),
        b"drawauto" => (Draw::DrawAuto, 0, false),
        b"drawindexed" if auto => (Draw::AutoIndexCount, 0, false),
        b"drawindexed" => (Draw::DrawIndexed, 3, false),
        b"drawindexedinstanced" if auto => (Draw::AutoIndexInstanceCount, 0, false),
        b"drawindexedinstanced" => (Draw::DrawIndexedInstanced, 5, false),
        b"drawinstanced" => (Draw::DrawInstanced, 4, false),
        b"dispatch" => (Draw::Dispatch, 3, false),
        b"drawindexedinstancedindirect" => (Draw::DrawIndexedInstancedIndirect, 1, true),
        b"drawinstancedindirect" => (Draw::DrawInstancedIndirect, 1, true),
        b"dispatchindirect" => (Draw::DispatchIndirect, 1, true),
        _ => return None,
    };
    let mut arguments = Arguments { values: [Expr(u32::MAX); 5], count: 0 };
    if count == 0 {
        return Some(Statement::Draw { call, target: None, arguments });
    }
    let mut start = value.from as usize;
    let mut target = None;
    if indirect {
        let comma = v.iter().position(|&b| b == b',')?;
        let buffer = Span::new(start, start + comma);
        if !reader.is_target(buffer, true) {
            return None;
        }
        target = Some(buffer);
        start += comma + 1;
    }
    let end = value.to as usize;
    for index in 0..count {
        let comma = reader.source[start..end].iter().position(|&b| b == b',').map(|p| start + p);
        let argument = Span::new(start, comma.unwrap_or(end));
        arguments.values[index] = reader.expression(argument)?;
        arguments.count += 1;
        match comma {
            None => return (index + 1 == count).then_some(Statement::Draw { call, target, arguments }),
            Some(at) => start = at + 1,
        }
    }
    None
}

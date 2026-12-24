// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later


const BINDS: [(&str, u32); 10] = [
    ("vertex_buffer", 0x1),
    ("index_buffer", 0x2),
    ("constant_buffer", 0x4),
    ("shader_resource", 0x8),
    ("stream_output", 0x10),
    ("render_target", 0x20),
    ("depth_stencil", 0x40),
    ("unordered_access", 0x80),
    ("decoder", 0x200),
    ("video_encoder", 0x400),
];

/// What a `dxgi_format_*` or `d3d11_bind_*` keyword stands for, in any case; `None` for any other keyword or a name
/// neither enum holds.
pub fn literal(name: &[u8]) -> Option<f32> {
    let lower = std::str::from_utf8(name).ok()?.to_ascii_lowercase();
    if let Some(format) = lower.strip_prefix("dxgi_format_") {
        return dxgi_family::dxgi_named(format).map(|at| at as f32);
    }
    let bind = lower.strip_prefix("d3d11_bind_")?;
    BINDS.iter().find(|(named, _)| *named == bind).map(|(_, flag)| *flag as f32)
}

/// The `DXGI_FORMAT` a value names as the loader's `ParseFormatString` reads it: a whole decimal number, or a format's
/// name with or without its `DXGI_FORMAT_` prefix, in any case.
pub fn dxgi_format(value: &[u8]) -> Option<u32> {
    let text = std::str::from_utf8(value).ok()?;
    let signed = text.trim_start();
    let digits = signed.strip_prefix(['+', '-']).unwrap_or(signed);
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        let number = digits.parse::<u64>().ok().and_then(|n| u32::try_from(n).ok()).unwrap_or(u32::MAX);
        let number = if signed.starts_with('-') { number.wrapping_neg() } else { number };
        return (number != u32::MAX).then_some(number);
    }
    let lower = text.to_ascii_lowercase();
    dxgi_family::dxgi_named(lower.strip_prefix("dxgi_format_").unwrap_or(&lower))
}

/// A `DXGI_FORMAT`'s name without its prefix; `None` past the formats the loader names.
pub fn dxgi_name(format: u32) -> Option<&'static str> {
    dxgi_family::NAMES.get(format as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::{dxgi_format, dxgi_name, literal};

    #[test]
    fn a_literal_is_its_enum_value_in_any_case() {
        assert_eq!(literal(b"DXGI_FORMAT_BC7_UNORM_SRGB"), Some(99.0));
        assert_eq!(literal(b"dxgi_format_b4g4r4a4_unorm"), Some(115.0));
        assert_eq!(literal(b"D3D11_BIND_SHADER_RESOURCE"), Some(8.0));
        assert_eq!(literal(b"DXGI_FORMAT_BC8_UNORM"), None);
        assert_eq!(literal(b"res_width"), None);
    }

    #[test]
    fn a_layout_format_is_a_name_with_or_without_its_prefix_or_a_number() {
        assert_eq!(dxgi_format(b"R16G16B16A16_UINT"), Some(12));
        assert_eq!(dxgi_format(b"dxgi_format_r16g16b16a16_uint"), Some(12));
        assert_eq!(dxgi_format(b"12"), Some(12));
        assert_eq!(dxgi_format(b"R16G16B16A16_UINTT"), None);
        assert_eq!(dxgi_format(b"-1"), None);
        assert_eq!(dxgi_format(b"4294967296"), None);
        assert_eq!(dxgi_format(b"-0"), Some(0));
        assert_eq!(dxgi_name(12), Some("R16G16B16A16_UINT"));
        assert_eq!(dxgi_name(116), None);
    }
}

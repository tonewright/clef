// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_expr::names::Referent;

/// What a section is to the loader, decided by its name alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SectionKind {
    TextureOverride,
    CommandList,
    Constants,
    Present,
    ShaderOverride,
    CustomShader,
    ShaderRegex,
    BuiltInCommandList,
    BuiltInCustomShader,
    ClearRenderTargetView,
    ClearDepthStencilView,
    ClearUnorderedAccessViewUint,
    ClearUnorderedAccessViewFloat,
    Pool,
    Resource,
    /// A picture filter, apart from a `filter_index` tag.
    Filter,
    Key,
    Include,
    Preset,
    Hunting,
    Logging,
    System,
    Input,
    Device,
    Rendering,
    Loader,
    Profile,
    Stereo,
    ConvergenceMap,
    Unknown,
}

/// Every named kind in the loader's matching order, command lists first; `of` indexes into it by first letter.
const KINDS: [(&str, bool, SectionKind); 29] = [
    ("TextureOverride", true, SectionKind::TextureOverride),
    ("CommandList", true, SectionKind::CommandList),
    ("Constants", false, SectionKind::Constants),
    ("Present", false, SectionKind::Present),
    ("ShaderOverride", true, SectionKind::ShaderOverride),
    ("CustomShader", true, SectionKind::CustomShader),
    ("ShaderRegex", true, SectionKind::ShaderRegex),
    ("BuiltInCommandList", true, SectionKind::BuiltInCommandList),
    ("BuiltInCustomShader", true, SectionKind::BuiltInCustomShader),
    ("ClearRenderTargetView", false, SectionKind::ClearRenderTargetView),
    ("ClearDepthStencilView", false, SectionKind::ClearDepthStencilView),
    ("ClearUnorderedAccessViewUint", false, SectionKind::ClearUnorderedAccessViewUint),
    ("ClearUnorderedAccessViewFloat", false, SectionKind::ClearUnorderedAccessViewFloat),
    ("Pool", true, SectionKind::Pool),
    ("Resource", true, SectionKind::Resource),
    ("Key", true, SectionKind::Key),
    ("Include", true, SectionKind::Include),
    ("Preset", true, SectionKind::Preset),
    ("Hunting", false, SectionKind::Hunting),
    ("Logging", false, SectionKind::Logging),
    ("System", false, SectionKind::System),
    ("Input", false, SectionKind::Input),
    ("Device", false, SectionKind::Device),
    ("Rendering", false, SectionKind::Rendering),
    ("Loader", false, SectionKind::Loader),
    ("Profile", false, SectionKind::Profile),
    ("Stereo", false, SectionKind::Stereo),
    ("ConvergenceMap", false, SectionKind::ConvergenceMap),
    ("Filter", true, SectionKind::Filter),
];

const SHADER_OVERRIDE_KEYS: &[&str] =
    &["hash", "allow_duplicate_hash", "depth_filter", "model", "disable_scissor", "filter_index"];

const SHADER_REGEX_KEYS: &[&str] = &["shader_model", "temps", "filter_index"];

const CUSTOM_SHADER_KEYS: &[&str] = &[
    "vs", "hs", "ds", "gs", "ps", "cs", "max_executions_per_frame", "flags", "blend", "alpha", "mask", "blend[0]",
    "blend[1]", "blend[2]", "blend[3]", "blend[4]", "blend[5]", "blend[6]", "blend[7]", "alpha[0]", "alpha[1]",
    "alpha[2]", "alpha[3]", "alpha[4]", "alpha[5]", "alpha[6]", "alpha[7]", "mask[0]", "mask[1]", "mask[2]",
    "mask[3]", "mask[4]", "mask[5]", "mask[6]", "mask[7]", "alpha_to_coverage", "sample_mask", "blend_factor[0]",
    "blend_factor[1]", "blend_factor[2]", "blend_factor[3]", "blend_state_merge", "depth_enable",
    "depth_write_mask", "depth_func", "stencil_enable", "stencil_read_mask", "stencil_write_mask", "stencil_front",
    "stencil_back", "stencil_ref", "depth_stencil_state_merge", "fill", "cull", "front", "depth_bias",
    "depth_bias_clamp", "slope_scaled_depth_bias", "depth_clip_enable", "scissor_enable", "multisample_enable",
    "antialiased_line_enable", "rasterizer_state_merge", "topology", "sampler",
];

impl SectionKind {
    /// The kind a section name gives, matched as the loader does: prefixes by
    /// "starts with", exact names whole, ASCII case ignored, command lists first.
    pub fn of(name: &[u8]) -> Self {
        let candidates: &[usize] = match name.first().map(u8::to_ascii_lowercase) {
            Some(b't') => &[0],
            Some(b'c') => &[1, 2, 5, 9, 10, 11, 12, 27],
            Some(b'p') => &[3, 13, 17, 25],
            Some(b's') => &[4, 6, 20, 26],
            Some(b'b') => &[7, 8],
            Some(b'r') => &[14, 23],
            Some(b'k') => &[15],
            Some(b'i') => &[16, 21],
            Some(b'h') => &[18],
            Some(b'l') => &[19, 24],
            Some(b'd') => &[22],
            Some(b'f') => &[28],
            _ => &[],
        };
        candidates
            .iter()
            .map(|&i| KINDS[i])
            .find(|(spelled, prefix, _)| matches(name, spelled.as_bytes(), *prefix))
            .map_or(Self::Unknown, |(_, _, kind)| kind)
    }

    /// The kind `name` gives and the rest of the name past the prefix that kind is matched by; the whole name for a
    /// kind matched whole or none.
    pub fn split(name: &str) -> (Self, &str) {
        let kind = Self::of(name.as_bytes());
        (kind, kind.prefix().map_or(name, |prefix| &name[prefix.len()..]))
    }

    /// Whether a section of this kind runs when the game binds or draws what it matches: a texture's, a draw's or a
    /// shader's (LOADER §7).
    pub fn is_override(self) -> bool {
        matches!(self, Self::TextureOverride | Self::ShaderOverride | Self::ShaderRegex)
    }

    /// What a `run` names in a section of this kind, built in or not (LOADER §6.3); `None` for a kind no `run` names.
    pub fn run(self) -> Option<Referent> {
        match self {
            Self::CommandList | Self::BuiltInCommandList => Some(Referent::CommandList),
            Self::CustomShader | Self::BuiltInCustomShader => Some(Referent::CustomShader),
            _ => None,
        }
    }

    pub fn is_command_list(self) -> bool {
        matches!(
            self,
            Self::TextureOverride
                | Self::CommandList
                | Self::Constants
                | Self::Present
                | Self::ShaderOverride
                | Self::CustomShader
                | Self::ShaderRegex
                | Self::BuiltInCommandList
                | Self::BuiltInCustomShader
                | Self::ClearRenderTargetView
                | Self::ClearDepthStencilView
                | Self::ClearUnorderedAccessViewUint
                | Self::ClearUnorderedAccessViewFloat
        )
    }

    /// The prefix a namespaced file stores this section under, `None` for a global section.
    pub fn prefix(self) -> Option<&'static str> {
        KINDS.iter().find(|(_, prefix, kind)| *prefix && *kind == self).map(|(spelled, _, _)| *spelled)
    }

    /// Whether a section of this kind named `name` is parsed as a command list: a `ShaderRegex`
    /// sub-section (`.Pattern`, `.InsertDeclarations`, `.Pattern.Replace`) is not (IH `ParseShaderRegexSections`).
    /// The name splits at dots as `getline` does, which yields no empty last part, so `Foo.` is still the main section.
    pub fn reads_as_list(self, name: &[u8]) -> bool {
        match self {
            Self::ShaderRegex => {
                let suffix = name.get("ShaderRegex".len()..).unwrap_or_default();
                let parts = suffix.split(|&b| b == b'.').count() - usize::from(suffix.ends_with(b"."));
                parts <= 1
            }
            _ => self.is_command_list(),
        }
    }

    /// Whether a line without `=` is kept rather than warned about as malformed.
    pub fn allows_bare_lines(self) -> bool {
        self.is_command_list() || self == Self::Profile
    }

    /// Whether `key` is a setting of this kind, which its command list skips.
    pub fn is_setting(self, key: &[u8]) -> bool {
        if !matches!(self, Self::TextureOverride | Self::ShaderOverride | Self::ShaderRegex | Self::CustomShader | Self::BuiltInCustomShader) {
            return false;
        }
        let mut buffer = [0u8; 25];
        let Some(lower) = buffer.get_mut(..key.len()) else { return false };
        lower.copy_from_slice(key);
        lower.make_ascii_lowercase();
        let lower: &[u8] = lower;
        match self {
            Self::TextureOverride => matches!(
                lower,
                b"hash" | b"format" | b"width" | b"height" | b"width_multiply" | b"height_multiply" | b"override_byte_stride"
                    | b"override_vertex_count" | b"uav_byte_stride" | b"iteration" | b"filter_index" | b"expand_region_copy"
                    | b"deny_cpu_read" | b"match_priority" | b"match_type" | b"match_usage" | b"match_bind_flags"
                    | b"match_cpu_access_flags" | b"match_misc_flags" | b"match_byte_width" | b"match_stride" | b"match_mips"
                    | b"match_format" | b"match_width" | b"match_height" | b"match_depth" | b"match_array" | b"match_msaa"
                    | b"match_msaa_quality" | b"match_first_vertex" | b"match_first_index" | b"match_first_instance"
                    | b"match_vertex_count" | b"match_index_count" | b"match_instance_count"
            ),
            Self::ShaderOverride => SHADER_OVERRIDE_KEYS.iter().any(|k| k.as_bytes() == lower),
            Self::ShaderRegex => SHADER_REGEX_KEYS.iter().any(|k| k.as_bytes() == lower),
            _ => CUSTOM_SHADER_KEYS.iter().any(|k| k.as_bytes() == lower),
        }
    }
}

/// The part the mods' exporters number a section's draws as, `[TextureOverrideComponent<n>]`; none for a section named
/// otherwise.
pub fn numbered_part(section: &str) -> Option<u32> {
    crate::ascii::strip_prefix_ci(section, "TextureOverrideComponent")?.parse().ok()
}

/// Whether a binding names a resource, which holds itself until bound, rather than a slot, which holds the game's.
///
/// The loader's own test: a copy target is a custom resource when its name opens with `resource` (CL
/// `ResourceCopyTarget::ParseTarget`), the name of a Resource section.
pub fn is_resource(name: &str) -> bool {
    SectionKind::of(name.as_bytes()) == SectionKind::Resource
}

/// A pool's slot, `PoolX[index]`: the pool and its index, each trimmed.
pub fn pool_slot(text: &str) -> Option<(&str, &str)> {
    let (pool, index) = text.trim().strip_suffix(']')?.split_once('[')?;
    let pool = pool.trim_end();
    (SectionKind::of(pool.as_bytes()) == SectionKind::Pool).then_some((pool, index.trim()))
}

fn matches(name: &[u8], spelled: &[u8], prefix: bool) -> bool {
    if prefix {
        name.len() >= spelled.len() && name[..spelled.len()].eq_ignore_ascii_case(spelled)
    } else {
        name.eq_ignore_ascii_case(spelled)
    }
}

#[cfg(test)]
mod tests {
    use super::SectionKind;

    #[test]
    fn a_pool_slot_is_a_pool_s_name_and_its_index_trimmed() {
        assert_eq!(super::pool_slot(" PoolMerged [ $instance ] "), Some(("PoolMerged", "$instance")));
        assert_eq!([super::pool_slot("ResourceMerged[1]"), super::pool_slot("PoolMerged"), super::pool_slot("PoolMerged[1")], [None; 3]);
    }

    #[test]
    fn the_first_letter_index_agrees_with_a_walk_over_every_kind() {
        let suffixes = ["", "x", "Foo.Pattern", "Uint", "Float", "List", "CommandList"];
        for (spelled, _, _) in super::KINDS {
            for cut in 0..=spelled.len() {
                for suffix in suffixes {
                    for name in [format!("{}{suffix}", &spelled[..cut]), format!("{}{suffix}", &spelled[..cut]).to_uppercase()] {
                        let walked = super::KINDS
                            .iter()
                            .find(|(s, prefix, _)| super::matches(name.as_bytes(), s.as_bytes(), *prefix))
                            .map_or(SectionKind::Unknown, |(_, _, kind)| *kind);
                        assert_eq!(SectionKind::of(name.as_bytes()), walked, "{name}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_prefix_matches_any_name_that_starts_with_it() {
        assert_eq!(SectionKind::of(b"KeyboardX"), SectionKind::Key);
        assert_eq!(SectionKind::of(b"resourcefoo"), SectionKind::Resource);
        assert_eq!(SectionKind::of(b"FilterHairDiffuse"), SectionKind::Filter);
    }

    #[test]
    fn an_exact_name_matches_only_itself() {
        assert_eq!(SectionKind::of(b"CONSTANTS"), SectionKind::Constants);
        assert_eq!(SectionKind::of(b"ConstantsX"), SectionKind::Unknown);
    }

    #[test]
    fn only_prefixed_kinds_are_namespaced() {
        assert_eq!(SectionKind::TextureOverride.prefix(), Some("TextureOverride"));
        assert_eq!(SectionKind::Present.prefix(), None);
    }

    #[test]
    fn a_name_splits_past_the_prefix_its_kind_is_matched_by() {
        assert_eq!(SectionKind::split("textureoverrideBody"), (SectionKind::TextureOverride, "Body"));
        assert_eq!(SectionKind::split("Constants"), (SectionKind::Constants, "Constants"));
    }

    #[test]
    fn a_section_matched_to_what_the_game_draws_is_an_override() {
        assert!(SectionKind::ShaderRegex.is_override());
        assert!(SectionKind::TextureOverride.is_override());
        assert!(!SectionKind::CommandList.is_override());
    }

    #[test]
    fn a_run_names_a_command_list_or_a_custom_shader_built_in_or_not() {
        use crate::Referent;
        assert_eq!(SectionKind::of(b"BuiltInCommandListX").run(), Some(Referent::CommandList));
        assert_eq!(SectionKind::of(b"builtincustomshaderX").run(), Some(Referent::CustomShader));
        assert_eq!(SectionKind::of(b"CustomShaderX").run(), Some(Referent::CustomShader));
        assert_eq!(SectionKind::of(b"ResourceX").run(), None);
    }

    #[test]
    fn a_shader_regex_name_splits_at_dots_without_an_empty_last_part() {
        assert!(SectionKind::ShaderRegex.reads_as_list(b"ShaderRegexFoo"));
        assert!(SectionKind::ShaderRegex.reads_as_list(b"ShaderRegexFoo."));
        assert!(!SectionKind::ShaderRegex.reads_as_list(b"ShaderRegexFoo.Pattern"));
        assert!(!SectionKind::ShaderRegex.reads_as_list(b"ShaderRegexFoo.Pattern.Replace"));
    }

    #[test]
    fn shader_regex_and_profile_allow_lines_without_equals_through_different_rules() {
        assert!(SectionKind::ShaderRegex.allows_bare_lines());
        assert!(SectionKind::Profile.allows_bare_lines());
        assert!(!SectionKind::Resource.allows_bare_lines());
    }
}

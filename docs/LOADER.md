# The XXMI Loader's Grammar

**Status:** built, 2026-09-18. How the XXMI loader reads an ini, rule by rule with its source, but for its expressions ([EXPRESSIONS](EXPRESSIONS.md)) and keys ([KEYS](KEYS.md)).

Read in the XXMI build of 3DMigoto, `SpectrumQT/XXMI-Libs-Package` at `6bf6a74` (tag v1.1.7). `IH` is `DirectX11/IniHandler.cpp`, `CL` is `DirectX11/CommandList.cpp`, `CH` is `DirectX11/CommandList.h`, `OV` is `DirectX11/Override.cpp`, `RH` is `DirectX11/ResourceHash.cpp`, `UT` is `util.h`; numbers are lines at that commit, but §6.5's and §5's `run`, at `a7847ea` (tag v1.2.2). Decoding is MSVC STL's `codecvt` (`microsoft/STL`, `stl/inc/codecvt`). A rule marked *inferred* follows from the C++ runtime the loader calls rather than from its own code.

## 1. Reading a file (IH `ParseNamespacedIniFile` 659, `ParseIniStream` 567)

- The file is a text-mode `wifstream` decoded by `codecvt_utf8<wchar_t, 0x10ffff, consume_header>`; a UTF-8 BOM is consumed.
- Decoding (MSVC STL `codecvt_utf8::do_in`): a lead byte `0x80`–`0xBF`, a missing continuation byte, a truncated sequence at the end, or a code point above U+10FFFF ends the read, and nothing after it is loaded; a UTF-16 file therefore ends at its first byte. Overlong forms and surrogates decode, and a character above U+FFFF is narrowed to its low 16 bits.
- *Inferred*: text mode reads CRLF as LF and stops at CTRL+Z (`0x1A`).
- Lines split at `\n`. Each is trimmed of spaces and tabs only: `\r`, `\v`, U+3000 and every other kind of whitespace are content. A line empty after trimming is skipped.
- A line whose first character is `;` is a comment. `#` is not a comment. A `;` anywhere else is content.
- A line whose first character is `[` is a header, in the preamble too.
- **Preamble** (before the first header, IH `ParseIniPreamble` 479): a line with `=` is split at the first `=`, key right-trimmed, value left-trimmed. Key `condition` (any case) is parsed and statically evaluated; unparseable, not static, or false stops reading the file. Key `namespace` (any case) replaces the file's namespace with the value verbatim, empty included. Anything else warns "Entry outside of section" and is ignored.

## 2. Headers (IH `ParseIniSectionLine` 367)

- The name runs from the first non-blank after `[` to the last non-blank before the first `]`, or before the end of the line when there is no `]`. Text after the `]` is ignored.
- The index arithmetic has edges the grammar keeps: `[]` names the empty section; `[ ]` names a section called `]`; a line that is only `[` throws `std::out_of_range`.
- **Namespacing**: in a file with a non-empty namespace (every file but `d3dx.ini`), a name that starts with a prefix kind (§3) is stored as `Prefix\<namespace>\Rest`, the prefix in its table spelling. Any other name stays global.
- **Duplicates** compare case-insensitively. A repeated namespaced name, or any repeated name in a file with no namespace, warns "Duplicate section found": the header is cleared and every line until the next header is dropped as "Entry outside of section". A repeated global name in a namespaced file merges into the existing section.
- A name in neither list of §3 warns "Unknown section type" and is kept as a settings section.
- An empty name, whether written or cleared, drops every line under it.

## 3. Section kinds (IH 43–88, `SectionInList` 104, `SectionPrefix` 155)

| Kind | Prefixes | Exact names |
| :--- | :--- | :--- |
| Command list | `TextureOverride`, `CommandList`, `ShaderOverride`, `CustomShader`, `ShaderRegex`, `BuiltInCommandList`, `BuiltInCustomShader` | `Constants`, `Present`, `ClearRenderTargetView`, `ClearDepthStencilView`, `ClearUnorderedAccessViewUint`, `ClearUnorderedAccessViewFloat` |
| Settings | `Pool`, `Resource`, `Key`, `Include`, `Preset`, `Filter` | `Hunting`, `Logging`, `System`, `Input`, `Device`, `Rendering`, `Loader`, `Profile`, `Stereo`, `ConvergenceMap` |

- Matching ignores case. A prefix matches as "starts with", so `[KeyboardX]` is a `Key` section and `[Resourcefoo]` a `Resource`; an exact name matches the whole name. Command-list prefixes are tried first.
- Lines without `=` are allowed in command lists, `ShaderRegex*` and `[Profile]`.

## 4. Entries (IH `ParseIniKeyValLine` 511)

- Split at the first `=`: the key is the text before it with trailing spaces and tabs removed, the value the text after it with leading ones removed. A line that begins with `=` keeps the whole line as its key.
- An empty value warns "No value found" and drops the line, from command lists too.
- A line without `=` is kept with an empty key and value where §3 allows it; elsewhere it warns "Malformed line" and is dropped.
- A line with no open section warns "Entry outside of section" and is dropped.
- **Duplicate keys** in the lookup map: the first wins; in a global section read from a namespaced file, the last wins. Settings sections warn "Duplicate key found", except `key` and `back` in `[Key*]` and anything in `[Include]`. The ordered line list keeps every accepted line.

## 5. Command lists (IH `ParseCommandList` 2248, `ParseCommandListLine` 2207)

Every accepted line of a command-list section, in order:

1. Key, value and raw line are lowercased.
2. A key on the section kind's list is a setting, skipped here; a repeat warns "Duplicate non-command list key found".
   - `TextureOverride*` (IH 2964–2993): `hash`, `format`, `width`, `height`, `width_multiply`, `height_multiply`, `override_byte_stride`, `override_vertex_count`, `uav_byte_stride`, `iteration`, `filter_index`, `expand_region_copy`, `deny_cpu_read`, `match_priority`; fuzzy `match_type`, `match_usage`, `match_bind_flags`, `match_cpu_access_flags`, `match_misc_flags`, `match_byte_width`, `match_stride`, `match_mips`, `match_format`, `match_width`, `match_height`, `match_depth`, `match_array`, `match_msaa`, `match_msaa_quality`; draw-call `match_first_vertex`, `match_first_index`, `match_first_instance`, `match_vertex_count`, `match_index_count`, `match_instance_count`.
   - `ShaderOverride*` (IH 2568): `hash`, `allow_duplicate_hash`, `depth_filter`, `model`, `disable_scissor`, `filter_index`.
   - `ShaderRegex*` (IH 2693): `shader_model`, `temps`, `filter_index`.
   - `CustomShader*` (IH 4177): `vs hs ds gs ps cs`, `max_executions_per_frame`, `flags`, `blend`/`alpha`/`mask` and their `[0]`–`[7]`, `alpha_to_coverage`, `sample_mask`, `blend_factor[0]`–`[3]`, `blend_state_merge`, `depth_enable`, `depth_write_mask`, `depth_func`, `stencil_enable`, `stencil_read_mask`, `stencil_write_mask`, `stencil_front`, `stencil_back`, `stencil_ref`, `depth_stencil_state_merge`, `fill`, `cull`, `front`, `depth_bias`, `depth_bias_clamp`, `slope_scaled_depth_bias`, `depth_clip_enable`, `scissor_enable`, `multisample_enable`, `antialiased_line_enable`, `rasterizer_state_merge`, `topology`, `sampler`.
   - Every other command list: none.
3. A key beginning `post ` or `pre ` (one space) loses the prefix and names its list explicitly. A line without `=` has an empty key and never does. A CommandList `run` naming neither runs its pre and post lines in the caller's (CL 920, 3000).
4. Parsers are tried in order, and the first to accept the line takes it: variables (§6.1), flow control (§6.2, only without an explicit `pre`/`post`), general commands (§6.3), ini params (§6.4), resource copies (§6.5). A line none accepts warns "Unrecognised entry" and is skipped.

**`[Constants]`** (IH `ParseConstantsSection` 2375) is read twice. First, before any command list is parsed: the name is the key, or the raw line when there is no `=`, ASCII-lowercased; leading words separated by single spaces each match as a prefix of `global`, `persist` or `locked`, first in that order, so `g` and `glob` are `global` (UT `parse_enum_option_string_prefix` 363, `lookup_enum_val` with a length 246); the rest is the name. Words that leave no name assign a null pointer to it, and the loader crashes. A line with `global` among them is a declaration: the name must be a valid declared name (§6.1), the value, if any, an initialiser; a repeat warns "Redeclaration" and the first wins. A namespaced file stores `$\<namespace, lowercased>\name`. Declarations leave the section; what remains is then a command list.

## 6. Statements

### 6.1 Variables (CL `ParseCommandListVariableAssignment` 5894, `declare_local_variable` 631, `valid_variable_name` 5700)

- The text is the key, or the raw line when there is no `=`.
- **`local`**: the text starts with the five letters `local`. Its first word is skipped, whitespace must follow, and the name is the rest up to a comma. The name must be `$[a-z_][a-z0-9_]*`, must not be a local of any enclosing scope, and masks a global of the same name with a notice. Without a value it is a declaration; with one, the assignment below follows.
- **Assignment**: the text starts with `$`. The target is the text up to the first comma, trimmed; a target ending in `]` is a pool variable and left to §6.5. The target resolves through the local scopes, then `$\<namespace>\name`, then the literal name; a `locked` global is a syntax error. The value must parse as an expression (EXPRESSIONS).
- Any failure, `locked` included, passes the line to the next parser; `locked` also warns.

### 6.2 Flow control (CL `ParseCommandListFlowControl` 8970, `ParseIfCommand` 8840, `ParseElseIfCommand` 8859, `ParseElseCommand` 8882, `_ParseEndIfCommand` 8891, `ParseEndIfCommand` 8957)

- The whole lowercased line must begin `if `, `elif ` or `else if `, a single space included; the expression is the rest after spaces and tabs. An expression that fails to parse makes the line not flow control.
- `else` and `endif` must be the whole line.
- The loader does not nest blocks while reading; it rewrites a flat list:
  - `if` appends an If and opens a local scope.
  - `elif` appends an Else placeholder and an ElseIf, and clears the innermost scope.
  - `else` appends an Else placeholder, open `if` or not, and clears the innermost scope.
  - `endif` finds the nearest earlier If or ElseIf not yet closed. What follows it up to the first Else placeholder is the true branch; what follows that placeholder is the false branch, a second placeholder included as a no-op. An ElseIf repeats the close for the If before it. With nothing to close it warns "endif missing if", the line falls through to the next parser, and the scope stays.
  - An If never closed keeps empty branches, and the commands after it run unconditionally; the section warns "Scope unbalanced".
  - A rejected `if` or `elif` appends nothing: its body joins the enclosing branch, and the `else` and `endif` written for it act on the enclosing `if`.
  - Flow commands go into both the pre and post lists, and `endif` closes both.

### 6.3 General commands (CL `ParseCommandListGeneralCommands` 1232)

The key is compared whole; values are compared whole unless noted.

| Key | Accepted when |
| :--- | :--- |
| `checktextureoverride` | the value is a target (§6.5), a slot or pool range checking each in turn; never a whole pool |
| `run` | the value begins `customshader` or `builtincustomshader` and names a CustomShader section, or begins `commandlist` or `builtincommandlist` and names a CommandList section; own namespace first, then the literal name (CL 843, 899) |
| `preset`, `exclude_preset` | a Preset section `preset<value>` or `<value>`, namespaced then global (CL 987) |
| `handling` | `skip` or `abort` |
| `reset_per_frame_limits` | a value beginning `resource` must name a Resource section, and one beginning `customshader` or `builtincustomshader` a CustomShader section; any other value is accepted (see Code) |
| `clear` | a target, then up to four numbers and the words `int`, `depth`, `stencil`, split at single spaces (CL `ParseClearView`) |
| `analyse_options` | always |
| `dump` | the first word that is not an option is a target, which may be a range but not a whole pool; later unknown words warn |
| `special` | `upscaling_switch_bb` or `draw_3dmigoto_overlay` |
| `store` | `$var, target, expression`: an existing variable or, since v1.2, a pool variable `$PoolFoo[i]` (v1.2.2 CL 1228), a comma, a target, a comma, an expression, nothing after (CL 1199); an unbalanced bracket inside the target throws out of loading |
| a key beginning `commandlist` | the value begins `null`, or its option words (matched as prefixes, so `c` is `copy`) leave a name that, where it begins `commandlist`, names a section; the key names a CommandList section (CL 926) |
| `draw` | `from_caller`, `auto`, or 2 expressions |
| `drawauto` | always |
| `drawindexed` | `auto` or 3 expressions |
| `drawindexedinstanced` | `auto` or 5 expressions |
| `drawinstanced` | 4 expressions |
| `dispatch` | 3 expressions |
| `drawindexedinstancedindirect`, `drawinstancedindirect`, `dispatchindirect` | a target, a comma, 1 expression |

Expression arguments split at every comma, their count exact (CL `ParseDrawCommandArgs` 1045).

### 6.4 Ini params (CL `ParseCommandListIniParamOverride` 5871, UT `ParseIniParamName` 938)

The key is one character `x`, `y`, `z` or `w` (any case), then optionally an unsigned index read by `%u`, which also skips whitespace and takes a sign, so `x 1` is `x1`. The whole key must be consumed. The value is an expression.

### 6.5 Resource copies and targets (CL `ParseCommandListResourceCopyTargetDirective` 9152, `parse_resource_copy_target_source` 9096, `ResourceCopyTarget::ParseTarget` 8595)

- The key is a destination target. A pool-variable or layout destination (`vb0->elementformat(…)`) has its own parser.
- The value is read as tokens split at whitespace and commas, with quotes, `[…]`, `(…)` and backslash escapes kept whole (CL `GetTokenInternal` 4627). An option word may appear anywhere: `copy`, `ref`, `reference`, `copy_desc`, `copy_description`, `unless_null`, `mono`, `set_viewport`, `no_view_cache`, `raw`, `resolve_msaa` (CH 1129). The first token that is a target is the source. One unknown token is tolerated silently, more warn "Unknown option". A comma after an unknown token, or no source, rejects the line.
- A **target** is at least two characters:
  - an optional prefix `@` (identity), `#` (pool index) or `$pool…]` (pool variable), where custom targets are allowed;
  - an optional member for resources: `->mips`, `->size`, `->array`, `->index`, `->width`, `->offset`, `->stride`, `->format`, `->height`, `->region(a, b)`, `->bindflags`, `->lastframe`, `->hashregion(a, b)`, `->spatialhash(x, y, z, cell)`, `->sourcestride`, `->elementformat(name, i)`, `->elementoffset(name, i)` (CL 8141);
  - `resource…` (nine characters or more), which must name a Resource section, own namespace first; a missing one rejects the target rather than falling through (CL 8193);
  - `pool…`;
  - a pipeline slot, read with `swscanf` and required to consume the whole token (CL 8468): `ib`, `o0`–`o7`, `od`, `vb0`–`vb31`, `so0`–`so3`, `this`, `?s-t0`–`?s-t127`, `ps-u0`–`ps-u63` and `cs-u0`–`cs-u63`, `?s-cb0`–`?s-cb13`, where `?` is one of `v h d g p c`; and, as sources only, `null`, `bb`, `r_bb`, `f_bb`, `iniparams`, `cursor_mask`, `cursor_color`. Since v1.2 a slot's number may be an expression in brackets, `ps-t[$i]`, `vb[$i + 1]`, a `u` slot still only of `ps` or `cs`, and a `t`, `cb`, `ps-u` or `cs-u` slot a range, `ps-t[$a:$b]`, without a prefix, taken only by a copy, a check or a dump (`ParseTargetSlotExpression` 8399).
- A **shader** operand is `vs`, `hs`, `ds`, `gs`, `ps` or `cs` with an optional member (CL 8028).
- Parsing a target leaves its mode behind. The copy source is one target reused for every token, so a refused `#junk` leaves pool-index mode, and `ResourceFoo` after it is refused (CL 9117).
- `->lastframe` puts a target in pool mode and `->elementformat` / `->elementoffset` in layout mode; neither is a resource member, so `resourcefoo->lastframe` is refused (CL 8200). A `resource…` name after arguments that no member took is looked up with the arguments in it; so is a `pool…` name (CL 8282).
- **Pools** (CL `ParseTargetPool` 8242): `PoolFoo[]` and `PoolFoo` are the pool; `PoolFoo[*]` is every slot and `$PoolFoo[*]` every variable, destinations only; `PoolFoo[$a:$b]`, without a prefix, is a range, taken only where a slot range is; any other index is an expression. The pool must exist, and once found it stays found for that target.
- **By destination** (CL 9152–9259):
  - `$PoolFoo[i] = expression` assigns where the pool exists, even if its index failed to parse (`parse_pool_variable_operation` 9000).
  - `vbN->ElementFormat(NAME, i) = FORMAT` and `->ElementOffset(NAME, i) = offset` need a vertex buffer numbered without brackets, a known format or a whole `wcstof` offset, and a name of `[A-Z_0-9]` up to 256 characters (`parse_layout_operation` 8900).
  - `$PoolFoo[*] = expression` assigns every variable; `= null` resets them to the pool's default (9183).
  - A slot range takes a pool range, a resource or `null`, and fills only a pool range (`parse_slot_range_operation` 13159).
  - A pool source needs a pool destination, and takes `ref` or `copy_desc`, not `copy`; a pool variable is never a copy's source. A pool destination, whole or `[*]`, takes any other source as a copy (9209, `parse_pool_copy_operation` 8709).
  - Every other destination takes any source; a `ref` of a custom resource whose bind flags cannot join the destination's refuses (`parse_resource_copy_operation` 8811).

## 7 and 8. Expressions and keys

[EXPRESSIONS](EXPRESSIONS.md) and [KEYS](KEYS.md).

## 9. Setting values (IH `GetIniString` 883 and 940, `GetIniHash` 1295)

- Most settings copy into a buffer of 260 wide characters, truncated with a "too long" warning.
- The `std::string` reader keeps the low byte of each character.
- `hash` is read by `%16llx` and must consume the whole value; otherwise "Hash parse error". A `[TextureOverride*]` keeps its low 32 bits, so `c62d648` is `0c62d648` (IH `ParseTextureOverrideSections` 3527).
- A draw-call match (`match_first_index`, `match_index_count` and the rest) is a whole `%u` or a fuzzy expression. Text after the number, or in its place, warns, and the match still holds the draw to that number, 0 where there is none (IH `parse_fuzzy_numeric_match_expression` 3061).
- A `[TextureOverride*]` whose `hash` does not parse, or that has no `hash` and no fuzzy or draw-call match, matches nothing ("missing Hash", IH `ParseTextureOverrideSections`).
- A float setting or `[Constants]` initialiser that `wcstof` does not read whole is parsed as an expression outside any command list and evaluated at load (IH `ParseFloatValue` 1178, `ParseIniExpression` 1064).
- **Evaluated at load** (CL `CommandListOperand::static_evaluate` 3761, `CommandListOperator::static_evaluate` 5567): numbers, `dxgi_format_*` / `d3d11_bind_*` literals, `sli`, `stereo_active` and `stereo_available` (0), `hunting` and `frame_analysis` (0 with hunting off), every operator over those, `random` included. An initialiser also reads variables, `time`, `frame_time` and `frame_number`; a preamble `condition` does not.

## 10. Includes and load order (IH `ParseIncludedIniFiles` 1509, `ParseIniFilesRecursive` 784, `LoadConfigFile` 4448)

- `[Include*]` keys are compared case-sensitively: `include`, `include_recursive`, `exclude_recursive`, `user_config`; anything else warns "Unrecognised entry". The same relative path twice warns "File included multiple times".
- Paths are relative to the including file's directory. `include` loads one file with that path as its namespace. `include_recursive` walks a folder: files before folders, each set sorted by `_wcsicmp` of the whole name, so `mod - copy.ini` comes before `mod.ini`, only names ending exactly in `.ini`, each file namespaced `<folder>\<name>`. `exclude_recursive` globs, read once from the main `[Include]`, skip files and folders by name.
- Newly loaded `[Include*]` sections are processed until none appear, each round in the order of their registered names.
- The loader writes three sections itself right after `d3dx.ini`: `[BuiltInCustomShaderDisableScissorClipping]`, `[BuiltInCustomShaderEnableScissorClipping]` and `[BuiltInCommandListUnbindAllRenderTargets]` (IH `InsertBuiltInIniSections` 677).
- The TextureOverride sections of one `hash` run by `match_priority`, ties by the name each is registered under as spelled (§2: the prefix as the table spells it, the namespace and the rest as written), compared case-sensitively code unit by code unit (IH 3571, RH `TextureOverrideLess` 1802).
- A `ShaderRegex` section whose name has a `.` after its namespace (`.Pattern`, `.InsertDeclarations`, `.Pattern.Replace`) holds pattern text and is not read as a command list (IH `ParseShaderRegexSections` 2865).
- After every file is read: CustomShader, CommandList and Preset section names are registered; `[Constants]` declarations (§5); Resource sections; the `[Constants]` command list; `[Key*]`; presets; CustomShader bodies; CommandList bodies; ShaderOverride; ShaderRegex; TextureOverride; `[Present]`; the Clear lists. A name is therefore resolvable from anywhere once its section exists, while a local is visible only below its declaration.

## Approximations

Where `xxmi-syntax` does not follow the loader exactly, an expression's in [EXPRESSIONS](EXPRESSIONS.md):

- Case folding is ASCII only; the loader's `towlower` may fold more.
- `iswspace` is taken as the ASCII whitespace set.
- A character above U+FFFF whose low 16 bits land on ASCII (U+1005B on `[`) is not read as that ASCII character.
- CRLF and CTRL+Z follow the C runtime's documented text mode, not a run of the loader.
- `dump` takes the first word that parses as a target; the loader's option names are not in the table.
- A `ref` copy of a custom resource is not checked for bind flags the destination cannot share.
- A custom resource whose file does not load holds nothing, and a copy from it clears its target, as `= null` does, unless `unless_null` is among its options (CL `ResourceCopyOperation::run`).
- The pre and post lists are one structure. They differ only when an `endif` closes an `elif` that has no `if` before it: the loader then leaves the post list open, and `xxmi-syntax` closes both.
- A `CommandListA = CommandListB` copy into a non-empty list of another namespace is not refused.
- `exclude_recursive` globs support `*`, `?` and `[…]` without case; PCRE2's full glob conversion is not reproduced.
- `d3dx_user.ini` (`user_config`) is not loaded.
- A `ShaderRegex` group with a missing or failing sub-section is disabled whole by the loader; its main section is still read as a list here.

## Traps

- An inline `; comment` breaks expressions, `run`, `hash`, `handling`, a draw-call match and `endif`, and becomes part of a `namespace`. A copy still binds its source past one, its first word passed over silently and any more with "Unknown option" (§6.5), unless a comma follows it or it is written onto the source's name.
- Whether a line counts depends on what else is loaded. A mod is read beside the inis its host gives, no more.

## Versions

| Package | Local | Latest | Grammar difference |
| :--- | :--- | :--- | :--- |
| XXMI-Libs-Package | v1.0.5, inferred from the DLL date (every build reports 1.3.16) | v1.2.2 | same lexer, includes, precedence and flow control; v1.1 adds `DXGI_FORMAT_*`/`D3D11_BIND_*` literals, `->Format`/`BindFlags`/`Mips`, `color_space`; v1.2 adds pool variables, pool and slot ranges and a slot by an expression (§6.5); v1.0.5 crashes on `()` |
| WWMI-Package | 1.0.0 | 1.1.0 | 1.1.0 declares `$blend_remap_bone_count`, a map's length in its remapper's tables |
| WWMI Tools | 1.7.3 | 1.8.0 | 1.8.0 states that length, 1024 |

The grammar targets v1.2.2, a superset of v1.0.5 but where §6.5 says. The local versions were checked on 2026-09-16 and
the latest on 2026-10-13; nothing pins them.

## Code

`crates/syntax/syntax` follows these rules, one named test each in its `tests/`.

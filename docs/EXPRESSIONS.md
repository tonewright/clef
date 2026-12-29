# The XXMI Loader's Expressions

**Status:** built, 2026-12-27. How the XXMI loader reads the value of a condition, an assignment or a parameter; [LOADER](LOADER.md) says where one may stand and names the files cited.

Read in CL `tokenise` 4681, `group_parenthesis`, `transform_operators_visit`, `CommandListExpression::parse` 5371 and `CommandListSyntaxTree::finalise` 5503.

## Resource expressions

### Conditional bindings

When game state decides whether a pixel texture was saved, Clef keeps both outcomes of a later null test.
If two branches assign different textures to a numbered pixel slot, a filter or a resource that feeds a filter,
Clef reports an unknown binding where the condition cannot be resolved. Where the branches agree,
Clef retains the texture.

### Pool ranges

[Pool ranges in v1.4.6](https://github.com/SpectrumQT/XXMI-Libs-Package/blob/v1.4.6/docs/ini-language-extensions/resources/slot-indexing.md#pool-ranges) take `copy` (the default) or `ref`. Clef follows element bindings for integer bounds and locally declared sizes. Ring and static indices wrap. Ranges on keyed pools address physical elements separately from keys. Sizes must agree and overlapping moves run in the safe direction. A move onto itself or with neither direction safe does nothing. Clef leaves dynamic bounds, unknown sizes and expansions beyond a 1 MiB work budget per file unresolved. It tracks resource identity and `unless_null` per element, without simulating GPU memory.

### Fingerprint filters

Clef recognizes [RGBA v1 references and distance limits](https://github.com/myparsleycat/XXMI-Libs-Package-Forked/blob/v4.3.0/docs/ini-language-extensions/filters/fingerprints.md#acceptance).
The answer distinguishes a valid declaration, an unknown version, mixed dHash and fingerprint settings, and invalid data.
None supplies a dHash match. An independent dHash filter still runs.
The fingerprint extension adds `->FingerprintDistance(FilterName)` on a resource. It takes one argument. Its value is unknown without a sampled view.

## Tokens

The text is lowercased before it arrives. Tokens are read left to right, skipping spaces and tabs:

1. **Operators**, longest first: `===` `!==` `<<` `>>` `==` `!=` `//` `<=` `>=` `&&` `||` `**` `(` `)` `!` `~` `&` `|` `^` `*` `/` `%` `+` `-` `<` `>`.
2. **Functions** immediately followed by `(`: `countbits`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `abs`, `sign`, `ceil`, `floor`, `trunc`, `round`, `frac`, `sqrt`, `rsqrt`, `exp`, `exp2`, `log`, `log2`, `saturate`, `random`.
3. **A digit or `.`**: a number. `0b` is binary; anything else goes through `wcstof` (decimal, exponent, `0x` hex, hex float). Overflow reads as infinity; a failure is an error (CL `ParseFloatToken` 4105).
4. **`$`**: a `$pool…` token first tries the loose scan of step 6 as a pool target; otherwise the variable token is `$`, an optional namespace, then `[a-z0-9_]*`. The namespace opens with `\`, its first segment takes any character up to the next `\`, and later segments take `[a-z0-9_.]` (CL `NamespaceScanner`, `FindVariableTokenEnd` 3997). It must resolve as in LOADER §6.1.
5. **An identifier** `[a-z0-9_]+` not followed by `->` is tried as a pipeline slot, an ini param, a keyword, `inf`/`nan`, then `scissor<N>_left|top|right|bottom`. Keywords (CH 1346–1387): `rt_width`, `rt_height`, `res_width`, `res_height`, `window_width`, `window_height`, `vertex_count`, `index_count`, `instance_count`, `first_vertex`, `first_index`, `first_instance`, `thread_group_count_x|y|z`, `indirect_offset`, `draw_type`, `cursor_showing`, `cursor_screen_x|y`, `cursor_window_x|y`, `cursor_x`, `cursor_y`, `cursor_hotspot_x|y`, `time`, `scissor_left|top|right|bottom`, `hunting`, `frame_analysis`, `effective_dpi`, `sli`, `stereo_active`, `stereo_available`, `frame_number`, `draw_number`, `dispatch_number`, `frame_time`, `fps`; and `dxgi_format_*` and `d3d11_bind_*` literals.
6. **Otherwise a loose token**: an optional `@` or `#`, then everything up to whitespace or an operator character other than `-`, keeping `->`, balanced `(…)` and `[…]`, and a namespace (CL `FindResourceCopyTargetTokenEnd` 4020). It is tried as a target (LOADER §6.5), then, unprefixed, as a shader. `resourcefoo-1` is one token and fails.
7. Anything else is an error, and so are two operands in a row.

Outside a command list (a `[Key*]` `condition`, a preamble `condition`), only numbers, ini params, variables, `res_width`, `res_height`, `time`, `frame_number`, `hunting`, `effective_dpi`, `sli`, `stereo_active` and `stereo_available` are allowed (CL `operand_allowed_in_context` 5675).

Structure:

- Each `)` pairs with the nearest `(` before it; an unmatched one, or a group with nothing in it, is an error.
- Operators fold in passes, tightest first. A pass folds an operator only where its neighbours are already operands: an operand, a group, or an operator folded by an earlier pass.
  1. Unary `!`, `~`, `-`, `+` and functions, right to left, only where the left neighbour is not an operand; so `-2**2` is `(-2)**2`.
  2. `**`, right to left.
  3. `*`, `/`, `//`, `%`, then 4. `+`, `-`, then 5. `<<`, `>>`, then 6. `<`, `<=`, `>`, `>=`, then 7. `==`, `!=`, `===`, `!==`, then 8. `&`, 9. `^`, 10. `|`, 11. `&&`, 12. `||`, each left to right.
- What does not reduce to one operand is an error.
- Values: bitwise and shift operators truncate to `int32`; `===` and `!==` compare the bits of the float (CL 4980–5063).
- `ps-tN`, `ps` and the other shader operands read a `filter_index`: the tag of the `[TextureOverride*]` that matched the texture bound there, of the `[ShaderOverride*]` or `[ShaderRegex*]` that matched the shader, and 0 where none did. A texture override tags each texture its match keys describe: within its draw where it names one by `match_first_index` and `match_index_count`, else wherever it is bound. `ps-tN->format` is the DXGI format there. `xxmi-tags` reads them.

## Approximations

Where an expression is not read exactly as the loader reads it:

- A pool index is always parsed as an expression; the loader reads a static pool's index with `wcstof`.
- `dxgi_format_*` and `d3d11_bind_*` literals are accepted without checking the name.
- A target nested more than 32 brackets deep is refused, where the loader recurses until its stack overflows.
- `hunting` and `frame_analysis` are taken as evaluable at load, as they are with hunting off.
- A preamble `condition` whose value cannot be known here (`random`, a format literal) is taken to hold.
- Which namespaces a file's variables read in is taken from each line up to its first `;`, though a `;` past a line's start is content: such a line's expression fails and reads nothing, while `namespace = mine ; kept` declares `mine ; kept` (`xxmi_syntax::namespace::read_in`).
- A texture tag matched by `hash` is read only where a test names its value, as no hash of the game's textures is computed here. A shader operand reads the framework's shader tag, else 0, where no section of the ini tags one.
- A tag is read from the ini's own `[TextureOverride*]` sections and its framework's, where the loader matches every loaded ini's, so a filter another mod declares at a higher priority is not seen; a list of another ini a part's run reaches reads that part's settled registers by the part's tags.

# Notices

Clef is [GPL-3.0-or-later](LICENSE), Copyright 2026 stringwright. Its first version was taken from Overtone, a project of
the same author under the same licence.

## The loader

Clef says what the XXMI build of [3DMigoto](https://github.com/bo3b/3Dmigoto) does with an ini. Its rules were written in
Rust from what the source of [XXMI-Libs-Package](https://github.com/SpectrumQT/XXMI-Libs-Package) shows, which is under the
GNU General Public License, version 3. [LOADER](docs/LOADER.md), [EXPRESSIONS](docs/EXPRESSIONS.md) and
[KEYS](docs/KEYS.md) name the function a rule comes from, and mostly the line.

## The frameworks

[`crates/frameworks/xxmi-frameworks`](crates/frameworks/xxmi-frameworks) holds names, registers and values that mods rely
on, as these projects declare them, and none of their lists or shaders:

- [WWMI-Package](https://github.com/SpectrumQT/WWMI-Package) and
  [WWMI-Tools](https://github.com/SpectrumQT/WWMI-Tools), under the GPL, version 3.
- [ZZMI-Package](https://github.com/leotorrez/ZZMI-Package), with SlotFix, under the GPL, version 3.
- RabbitFX, ModManagerAGL and Mod10SingleLayer, libraries that mods run beside them, which are shared among modders and
  state no licence that we know of. Clef holds their names. The sections by which RabbitFX tags a shader or a texture are
  repeated as it declares them, since mods test those values.

## Dependencies

The crates Clef links are under the GPL, MIT, Apache 2.0 or Unicode licences, which `cargo deny --locked check licenses`
enforces. [Tacet](https://github.com/tonewright/tacet), [Tessitura](https://github.com/tonewright/tessitura) and
[Lexicon](https://github.com/tonewright/lexicon) are by the same author.

The games and tools named here belong to their owners, who have no part in Clef.

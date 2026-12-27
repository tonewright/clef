// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use clef::{Ini, Mod, Refused, Silent, Whole};
use xxmi_frameworks::{WWMI, ZZMI};

const HERE: &str = r"Mods\A\mod.ini";
const WHOLE: &str = r"namespace = Mine
[Constants]
global persist $hat = 1
global $mode = 0
global $n = 0
[KeyHat]
condition = $mode == 1
key = no_ctrl H
back = VK_LEFT
type = cycle
$hat = 0,1,2
run = CommandListDraw
[KeyMode]
key = J
type = toggle
$mode = 1
transition = 100
[Present]
post $n = 0
if $n < 5 && time > 0.5
    $n = $n + 1
endif
[ShaderOverrideBody]
hash = 3df800c350681ec9
filter_index = 1000.5
[TextureOverrideComponent0]
hash = 0a0b0c0d
match_first_index = 0
match_index_count = 900
match_priority = -5
vb0 = ResourceBuffer
ib = ref ResourceBuffer unless_null
if ps == 1000.5 && ps-t1->format == 98
    ps-t0 = ResourceBody
    run = CommandListDraw
else if ps-t2 === ResourceBody || !$hat
    handling = skip
    drawindexed = auto
else
    run = CustomShaderGlow
endif
[CommandListDraw]
if $hat == 1
    if $mode
        drawindexed = 300, 600, -4
    endif
elif ($hat * 2 // 3) ** 2 >= 1
    checktextureoverride = ps-t5
    drawindexedinstanced = 6, 2, 0, 0, INSTANCE_COUNT
endif
[CustomShaderGlow]
vs = glow.hlsl
blend = ADD SRC_ALPHA INV_SRC_ALPHA
alpha = ADD ONE ZERO
x12 = $hat / $n
cs-u0 = copy ResourceBuffer
dispatch = 4, 1, 1
draw = 3, 0
[ResourceBody]
filename = body.dds
[ResourceBuffer]
type = Buffer
format = R32_UINT
stride = 40
array = 9
data = 1 2 3
";

struct Random(u64);

impl Random {
    fn below(&mut self, count: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % count as u64) as usize
    }
}

fn spoilt(random: &mut Random) -> String {
    const ODD: [&str; 24] = ["", "0", "-1", "4294967295", "99999999999999999999", "1e308", "nan", "(", ")", "[", "]", "=", ";", "\\", "$", ",", "\u{0}", "\u{feff}", "é", "->", "&&", "===", "endif", "null"];
    let mut lines: Vec<String> = WHOLE.lines().map(String::from).collect();
    for _ in 0..1 + random.below(12) {
        let (at, other) = (random.below(lines.len()), random.below(lines.len()));
        match random.below(6) {
            0 => drop(lines.remove(at)),
            1 => lines.swap(at, other),
            2 => lines.insert(at, lines[other].clone()),
            kind => {
                let mut letters: Vec<char> = lines[at].chars().collect();
                let place = random.below(letters.len() + 1);
                let end = (place + random.below(6)).min(letters.len());
                let put = if kind == 3 { "" } else { ODD[random.below(ODD.len())] };
                letters.splice(place..end, put.chars());
                lines[at] = letters.into_iter().collect();
            }
        }
    }
    lines.join("\n")
}

#[test]
fn a_mod_of_any_text_is_answered_or_refused() {
    let count = std::env::var("CLEF_INIS").ok().and_then(|count| count.parse().ok()).unwrap_or(150);
    for seed in 1u64..=count {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let framework = [&WWMI, &ZZMI][random.below(2)];
        let inis = vec![Ini::own(HERE, &spoilt(&mut random)), Ini::own(r"Mods\A\b.ini", &spoilt(&mut random))];
        let texts: Vec<String> = inis.iter().map(|ini| ini.text.to_string()).collect();
        let read = std::panic::catch_unwind(|| Mod::open(framework, inis)?.ask(&Whole { inis: &[HERE, r"Mods\A\b.ini"] }, &Silent).map(drop));
        assert!(matches!(read, Ok(Ok(()) | Err(Refused::TooLarge))), "seed {seed}:\n{}\n==== and\n{}", texts[0], texts[1]);
    }
}

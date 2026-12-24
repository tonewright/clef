// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A texture file's name as WWMI-Tools and EFMI-Tools write it, `c=0-2 f=<format> t=<hash> d=<dHash>.dds` or the
//! older `Components-0-2 t=<hash>.dds`: the parts, the game's hash and its picture's dHash.

fn name_of(file: &str) -> String {
    file.rsplit(['/', '\\']).next().unwrap_or(file).to_ascii_lowercase()
}

fn opened<'a>(name: &'a str, word: &str) -> Option<&'a str> {
    name.strip_prefix(word).or_else(|| name.rsplit_once(&format!(" {word}")).map(|(_, rest)| rest))
}

fn hex_run(rest: &str) -> String {
    rest.chars().take_while(char::is_ascii_hexdigit).collect()
}

/// The parts a file's name ties it to, ascending and once each: those of a `Components-` or `Component-` opening the
/// name, or of a `c=` opening it or following a space, in any case; none where it states none.
pub fn parts_in(file: &str) -> Vec<u32> {
    let name = name_of(file);
    let numbered = ["components-", "component-"].iter().find_map(|word| name.strip_prefix(word));
    let rest = numbered.or_else(|| opened(&name, "c=")).unwrap_or("");
    let digits = rest.split_once(|c: char| !c.is_ascii_digit() && c != '-').map_or(rest, |(head, _)| head);
    let parts: std::collections::BTreeSet<u32> = digits.split('-').filter_map(|n| n.parse().ok()).collect();
    parts.into_iter().collect()
}

/// The game texture hash a file's name carries after its last `t=` in any case, its first eight hex digits, the
/// exporter's variant letter after them left off; `None` where it carries none, its folders saying nothing.
pub fn hash_in(file: &str) -> Option<String> {
    let name = name_of(file);
    let run = hex_run(&name[name.rfind("t=")? + 2..]);
    (run.len() >= 8).then(|| run[..8].to_string())
}

/// The dHash of the game texture's picture a file's name carries in a `d=` opening it or following a space, its
/// sixteen hex digits and no more; `None` where it carries none.
pub fn dhash_in(file: &str) -> Option<u64> {
    let name = name_of(file);
    let run = hex_run(opened(&name, "d=")?);
    (run.len() == 16).then(|| u64::from_str_radix(&run, 16).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_and_the_dhash_are_read_out_of_the_name_the_exporter_wrote() {
        assert_eq!(hash_in("Textures/Components-2-7 t=d256e174.dds").as_deref(), Some("d256e174"));
        assert_eq!(hash_in("Components-1 t=F47BC395A.dds").as_deref(), Some("f47bc395"));
        let named = "Textures\\c=0-2 f=BC7_UNORM_SRGB t=9128876D d=8CB4796369A42C84.dds";
        assert_eq!((hash_in(named).as_deref(), dhash_in(named)), (Some("9128876d"), Some(0x8cb4_7963_69a4_2c84)));
    }

    #[test]
    fn a_name_without_a_hash_or_a_dhash_is_refused() {
        assert_eq!(hash_in("Logo.dds"), None);
        assert_eq!(hash_in("thing t=xyz.dds"), None);
        assert_eq!(hash_in("thing t=f47bc3.dds"), None);
        assert_eq!(hash_in("t=f47bc395/Logo.dds"), None);
        let dhashes = ["c=0 t=f47bc395.dds", "c=0 t=f47bc395 d=8cb4796369a42c8.dds", "c=0 t=f47bc395 d=8cb4796369a42c84f.dds", "c=0 t=f47bc395 hd=8cb4796369a42c84.dds"];
        assert_eq!(dhashes.map(dhash_in), [None; 4]);
    }

    #[test]
    fn the_parts_are_read_where_the_name_opens_on_them_or_a_space_leads_to_a_c() {
        assert_eq!(parts_in("Textures/Components-7-2-2 t=aa.dds"), [2, 7]);
        assert_eq!(parts_in("component-3 t=aa.dds"), [3]);
        assert_eq!(parts_in("Textures\\c=0-2 f=BC7_UNORM t=aa d=bb.dds"), [0, 2]);
        assert_eq!(parts_in("Hair C=4 f=BC5_UNORM t=aa.dds"), [4]);
    }

    #[test]
    fn a_name_without_its_parts_claims_none() {
        for name in ["FX2.dds", "008eee40-a0b6-4b40-9407-aec45a689628.dds", "", "Components-.dds", "Abc=1.dds", "x_c=2.dds", "c=0/Logo.dds"] {
            assert!(parts_in(name).is_empty(), "{name}");
        }
    }
}

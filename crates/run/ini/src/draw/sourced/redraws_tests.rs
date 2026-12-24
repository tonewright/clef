// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::draw::{GameRange, Trim};
use crate::fixture::draws_of;

const KEEP: &str = "[CommandListHead]\nResourceSavedIB = ref ib\nResourceSourceIB = copy ib\nResourceSourcePosition = copy vb0\ncs-t0 = ref ResourceSourceIB\ncs-t1 = ref ResourceSourcePosition\ncs-u0 = ResourceRW\n\
                    run = CustomShaderKeep\ncs-u0 = null\nResourceHeadIB = copy ResourceRW\nib = ref ResourceHeadIB\n{drawn}ib = ref ResourceSavedIB\n\
                    [CustomShaderKeep]\ncs = keep.hlsl\ndispatch = 1, 1, 1\n[ResourceRW]\ntype = RWBuffer\nformat = R32_UINT\narray = 30\n[ResourceHeadIB]\ntype = Buffer\nformat = R32_UINT\nstride = 4\n";

fn head(claim: &str, drawn: &str) -> String {
    format!(
        "[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n\
         [TextureOverrideComponent5]\nhash = aa\nmatch_first_index = 100\n{claim}handling = skip\nrun = CommandListHead\nib = ResourceIndexBuffer\ndrawindexed = 6, 0, 0\n\
         {}[ResourceSavedIB]\n[ResourceSourceIB]\ntype = Buffer\nformat = R32_UINT\nstride = 4\n[ResourceSourcePosition]\ntype = Buffer\nformat = R32_FLOAT\nstride = 4\n\
         [ResourceIndexBuffer]\nformat = DXGI_FORMAT_R32_UINT\nfilename = Index.buf\n[ResourceOwnPosition]\nstride = 12\nfilename = Position.buf\n[ResourceTexture]\nfilename = Diffuse.dds\n\
         [CustomShaderOwn]\nps = own.hlsl\ndrawindexed = 30, 0, 0\n",
        KEEP.replace("{drawn}", drawn)
    )
}

#[test]
fn a_part_drawn_again_whole_over_the_game_s_state_on_what_a_pass_wrote_is_that_pass_s_trim_of_it() {
    let ini = head("match_index_count = 30\n", "drawindexed = 30, 0, 0\n").replace("cs-u0 = ResourceRW\n", "cs-t2 = ResourceTexture\ncs-u0 = ResourceRW\n");
    let read = &draws_of(&[&ini])[0];
    assert_eq!(read.calls.iter().map(|c| (c.first_index, c.count)).collect::<Vec<_>>(), [(0, 6)]);
    assert_eq!((read.redrawn.trims.as_slice(), read.redrawn.left.as_slice()), (&[Trim { component: 5, pass: String::from("customshaderkeep"), register: 0, count: 30 }][..], &[][..]));
    assert_eq!(read.components[0].lost, None);
    let copies: Vec<(&str, &str)> = read.components[0].computes[0].copies.iter().map(|(at, buffer)| (at.as_str(), buffer.format.as_str())).collect();
    assert_eq!(copies, [("cs-t0", "R32_UINT"), ("cs-t1", "R32_FLOAT")]);
}

#[test]
fn a_part_drawn_again_any_other_way_is_left_out_and_said_how() {
    let pass = "on a pass's indices";
    let cases = [
        ("match_index_count = 30\n", "vb0 = ResourceOwnPosition\ndrawindexed = 30, 0, 0\n", String::from("from a copy of its index buffer, through a pass Overtone does not run")),
        ("match_index_count = 30\n", "ps-t0 = ResourceTexture\ndrawindexed = 30, 0, 0\n", format!("{pass} with shaders, textures or constants of the mod's bound")),
        ("match_index_count = 30\n", "run = CustomShaderOwn\n", format!("{pass} with shaders, textures or constants of the mod's bound")),
        ("match_index_count = 30\n", "drawindexed = 30, 3, 0\n", format!("{pass} from index 3 at base vertex 0, where a trim is drawn whole at the game's")),
        ("match_index_count = 30\n", "drawindexed = 30, 0, 7\n", format!("{pass} from index 0 at base vertex 7, where a trim is drawn whole at the game's")),
        ("match_index_count = 30\n", "if $x == 1\ndrawindexed = 30, 0, 0\nendif\n", String::from("on [customshaderkeep]'s indices only under a condition, which a trim does not follow")),
        ("match_index_count = 31\n", "drawindexed = 30, 0, 0\n", String::from("on 30 of [customshaderkeep]'s indices, where its override claims 31")),
        ("", "drawindexed = 30, 0, 0\n", String::from("on [customshaderkeep]'s indices, where its override states no `match_index_count` for the kept draw")),
    ];
    for (claim, drawn, how) in cases {
        let read = &draws_of(&[&head(claim, drawn)])[0];
        assert_eq!(read.calls.iter().map(|c| (c.first_index, c.count)).collect::<Vec<_>>(), [(0, 6)], "{drawn}");
        assert_eq!((read.redrawn.trims.len(), read.redrawn.left.as_slice()), (0, &[(5, how)][..]), "{drawn}");
    }
    let at = |first: u32, base: u32| (5, format!("{pass} from index {first} at base vertex {base}, where a trim is drawn whole at the game's"));
    let twice = &draws_of(&[&head("match_index_count = 30\n", "drawindexed = 30, 3, 0\ndrawindexed = 30, 3, 0\ndrawindexed = 30, 0, 7\n")])[0];
    assert_eq!(twice.redrawn.left, [at(3, 0), at(0, 7)]);
    let own = head("match_index_count = 30\n", "").replace("ib = ResourceIndexBuffer\ndrawindexed = 6, 0, 0\n", "ib = ref ResourceHeadIB\ndrawindexed = 30, 0, 7\nib = ResourceIndexBuffer\ndrawindexed = 6, 0, 0\n");
    assert_eq!(draws_of(&[&own])[0].redrawn.left, [at(0, 7)]);
}

#[test]
fn a_part_two_passes_trim_is_left_out_by_both() {
    let second = KEEP.replace("CommandListHead]", "CommandListHead2]").replace("CustomShaderKeep", "CustomShaderKeep2").replace("ResourceRW", "ResourceRW2").replace("ResourceHeadIB", "ResourceHeadIB2");
    let ini = head("match_index_count = 30\n", "drawindexed = 30, 0, 0\n").replace("run = CommandListHead\n", "run = CommandListHead\nrun = CommandListHead2\n") + &second.replace("{drawn}", "drawindexed = 30, 0, 0\n");
    let read = &draws_of(&[&ini])[0];
    let said = |pass: &str, other: &str| (5, format!("on [{pass}]'s indices and on those of [{other}], where one trim is drawn"));
    assert_eq!((read.redrawn.trims.len(), read.redrawn.left.as_slice()), (0, &[said("customshaderkeep", "customshaderkeep2"), said("customshaderkeep2", "customshaderkeep")][..]));
}

#[test]
fn ranges_of_the_game_s_own_indices_drawn_before_the_mod_binds_its_own_are_the_part_kept_and_no_draw_of_the_mod() {
    let part = |drawn: &str| {
        format!(
            "[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n\
             [TextureOverrideComponent5]\nhash = aa\nmatch_first_index = 100\nmatch_index_count = 30\nhandling = skip\n{drawn}ib = ResourceIndexBuffer\nvb0 = ResourceOwnPosition\ndrawindexed = 12, 0, 0\n\
             [ResourceIndexBuffer]\nformat = DXGI_FORMAT_R32_UINT\nfilename = Index.buf\n[ResourceOwnPosition]\nstride = 12\nfilename = Position.buf\n[ResourceTexture]\nfilename = Diffuse.dds\n"
        )
    };
    let read = &draws_of(&[&part("drawindexed = 6, 100, 0\ndrawindexed = 9, 112, 0\n")])[0];
    assert_eq!(read.calls.iter().map(|c| (c.first_index, c.count)).collect::<Vec<_>>(), [(0, 12)]);
    assert_eq!((read.redrawn.game_ranges.as_slice(), read.redrawn.left.as_slice()), (&[GameRange { component: 5, first: 100, count: 6 }, GameRange { component: 5, first: 112, count: 9 }][..], &[][..]));
    let cases = [
        ("drawindexed = 6, 100, 4\n", "on its own indices at base vertex 4, where the game's draw is at its own"),
        ("if $x == 1\ndrawindexed = 6, 100, 0\nendif\n", "on its own indices only under a condition, which the game's draw does not follow"),
        ("drawindexed = 6, 128, 0\n", "on its own indices 128 to 134, outside the range its override claims"),
    ];
    for (drawn, how) in cases {
        let read = &draws_of(&[&part(drawn)])[0];
        assert_eq!(read.calls.iter().map(|c| (c.first_index, c.count)).collect::<Vec<_>>(), [(0, 12)], "{drawn}");
        assert_eq!((read.redrawn.game_ranges.len(), read.redrawn.left.as_slice()), (0, &[(5, String::from(how))][..]), "{drawn}");
    }
    let dressed = &draws_of(&[&part("ps-t0 = ResourceTexture\ndrawindexed = 6, 100, 0\n")])[0];
    assert_eq!((dressed.calls.len(), dressed.redrawn.game_ranges.len()), (2, 0));
    let unbound = &draws_of(&[&part("drawindexed = 6, 100, 0\n").replace("ib = ResourceIndexBuffer\n", "")])[0];
    assert_eq!((unbound.calls.len(), unbound.redrawn.game_ranges.len()), (2, 0));
}

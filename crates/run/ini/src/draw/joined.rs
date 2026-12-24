// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One call per object: an object an ini draws in several branches is one draw wherever any of them draws it.

use super::{Bound, Condition, DrawCall, Over, Shaded};

pub(super) type Joined = (Vec<DrawCall>, Vec<usize>, Vec<DrawCall>, Vec<usize>);

pub(super) fn joined(calls: Vec<DrawCall>, at: Vec<usize>) -> Joined {
    let (mut out, mut lines): (Vec<DrawCall>, Vec<usize>) = (Vec::with_capacity(calls.len()), Vec::with_capacity(at.len()));
    let mut reached: Vec<(usize, Condition)> = Vec::with_capacity(calls.len());
    for (mut call, line) in calls.into_iter().zip(at) {
        let when = call.condition.clone();
        let drawn: Vec<usize> = (0..out.len()).filter(|&at| call.handed.is_some() && out[at].handed != call.handed && apart(&out[at]) == apart(&call) && redrawn(&out[at], &call)).collect();
        if let Some(&last) = drawn.last() {
            let left = drawn.iter().fold(when.clone(), |left, &at| left.and(&out[at].condition.not()));
            if left.is_never() {
                for at in drawn {
                    out[at].shaded = sided(out[at].shaded.take(), call.shaded.clone());
                }
                out[last].ordinals.push(line);
                reached.push((last, when));
                continue;
            }
            call = only_where(call, left);
        }
        match out.iter().rposition(|c| alike(c, &call)) {
            Some(at) => {
                let same = &mut out[at];
                same.bound = either(same, &call);
                same.cut = same.cut.take().into_iter().chain(call.cut).reduce(|had, cut| had.or(&cut));
                same.lent = super::sourced::merged((same.lent.take(), &same.condition), (call.lent, &call.condition));
                same.beside = super::sourced::merged((same.beside.take(), &same.condition), (call.beside, &call.condition));
                same.condition = same.condition.or(&call.condition);
                same.ordinals.push(line);
                same.ordinals.extend(call.ordinals);
                call.slots.into_iter().for_each(|way| way.add_to(&mut same.slots));
                same.shaded = sided(same.shaded.take(), call.shaded);
                for list in call.listed {
                    if !same.listed.contains(&list) {
                        same.listed.push(list);
                    }
                }
                reached.push((at, when));
            }
            None => {
                let layer = match apart(&call) {
                    true => Some(Over::Apart),
                    false => over(&out, &call).map(|at| at.map_or(Over::Part, |at| Over::Run(out[at].first_index, out[at].count, Some(lines[at])))),
                };
                reached.push((out.len(), when));
                out.push(DrawCall { layer, ..call });
                lines.push(line);
            }
        }
    }
    reached.sort_by_key(|(at, _)| out[*at].composited);
    let parts: Vec<u32> = out.iter().map(|call| call.component).collect();
    for (place, at) in xxmi_order::ordered(&parts, &reached).into_iter().enumerate() {
        out[at].reached = place;
    }
    let (mut kept, mut layers) = ((Vec::with_capacity(out.len()), Vec::new()), (Vec::new(), Vec::new()));
    for (call, line) in out.into_iter().zip(lines) {
        let into = if call.layer.is_some() { &mut layers } else { &mut kept };
        into.0.push(call);
        into.1.push(line);
    }
    let mut kept: Vec<(DrawCall, usize)> = kept.0.into_iter().zip(kept.1).collect();
    kept.sort_by_key(|(call, _)| call.reached);
    let (calls, lines) = kept.into_iter().unzip();
    (calls, lines, layers.0, layers.1)
}

fn apart(call: &DrawCall) -> bool {
    call.shaded.as_ref().is_some_and(|shaded| shaded.apart)
}

fn over(earlier: &[DrawCall], call: &DrawCall) -> Option<Option<usize>> {
    call.shaded.as_ref().filter(|s| s.ships())?;
    let drawing = |c: &&DrawCall| c.layer.is_none() && c.shaded != call.shaded && (c.component, &c.source.vertex, &c.skeleton, &c.palettes) == (call.component, &call.source.vertex, &call.skeleton, &call.palettes);
    let inside = |c: &DrawCall| c.source.index != call.source.index || (c.first_index <= call.first_index && call.first_index + call.count <= c.first_index + c.count);
    let covers = |c: &DrawCall| call.condition.and(&c.condition.not()).is_never();
    if let Some(at) = earlier.iter().rposition(|c| drawing(&c) && inside(c) && covers(c)) {
        return Some(Some(at));
    }
    let own = |c: &&DrawCall| c.source.index != call.source.index;
    let overlays = call.shaded.as_ref().is_some_and(|s| s.overlays);
    if overlays && earlier.iter().filter(drawing).any(|c| own(&c)) && earlier.iter().filter(drawing).all(|c| own(&c)) {
        return Some(None);
    }
    let held = |covered: &dyn Fn(&DrawCall) -> bool| {
        let mut ranges: Vec<(u32, u32)> = earlier.iter().filter(drawing).filter(|c| !own(c) && covered(c)).map(|c| (c.first_index, c.first_index + c.count)).collect();
        ranges.sort_unstable();
        let mut reached = call.first_index;
        for (from, to) in ranges {
            if from > reached {
                break;
            }
            reached = reached.max(to);
        }
        reached >= call.first_index + call.count
    };
    (held(&covers) || overlays && held(&|_| true)).then_some(None)
}

fn either(a: &DrawCall, b: &DrawCall) -> Option<Vec<Bound>> {
    let spelled = |call: &DrawCall| -> Option<Vec<Bound>> {
        let bound = call.bound.clone()?;
        Some(match bound.is_empty() {
            true => vec![Bound::none(call.condition.clone())],
            false => bound,
        })
    };
    let (mut out, more) = (spelled(a)?, spelled(b)?);
    for one in more {
        match out.iter_mut().find(|had| had.binds_as(&one)) {
            Some(had) => had.condition = had.condition.or(&one.condition),
            None => out.push(one),
        }
    }
    Some(match out.iter().all(Bound::is_empty) {
        true => Vec::new(),
        false => out,
    })
}

fn alike(a: &DrawCall, b: &DrawCall) -> bool {
    redrawn(a, b)
        && (&a.source, &a.skeleton, a.opacity, &a.palettes, &a.written_by) == (&b.source, &b.skeleton, b.opacity, &b.palettes, &b.written_by)
        && (b.handed.is_some() || a.label == b.label)
        && match (&a.shaded, &b.shaded) {
            (Some(a), Some(b)) => a.draws_as(b),
            (Some(sides), None) | (None, Some(sides)) => !sides.ships(),
            (None, None) => true,
        }
}

fn redrawn(a: &DrawCall, b: &DrawCall) -> bool {
    (a.component, a.first_index, a.count, a.fade) == (b.component, b.first_index, b.count, b.fade) && cut_alike(a, b) && cut_alike(b, a)
}

fn cut_alike(a: &DrawCall, b: &DrawCall) -> bool {
    a.cut.as_ref().is_none_or(|cut| {
        let both = cut.and(&b.condition);
        b.cut.as_ref().map_or_else(|| both.clone(), |other| both.and(&other.not())).is_never()
    })
}

fn only_where(mut call: DrawCall, left: Condition) -> DrawCall {
    let within = |when: &mut Condition| {
        *when = when.and(&left);
        !when.is_never()
    };
    call.bound.iter_mut().for_each(|bound| bound.retain_mut(|way| within(&mut way.condition)));
    [&mut call.lent, &mut call.beside].into_iter().flatten().for_each(|ways| ways.retain_mut(|(_, when)| within(when)));
    call.cut = call.cut.take().and_then(|mut cut| within(&mut cut).then_some(cut));
    DrawCall { condition: left, ..call }
}

fn sided(first: Option<Shaded>, again: Option<Shaded>) -> Option<Shaded> {
    match (first, again) {
        (Some(first), Some(again)) => Some(Shaded { two_sided: first.two_sided || again.two_sided, only: first.only && again.only, ..first }),
        (first, again) => first.or(again.filter(|again| !again.ships())),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::DrawCall;
    use crate::fixture::draws;

    fn wrapped(body: &str) -> String {
        format!("[Constants]\nglobal $mod_enabled = 1\nglobal persist $top = 0\nglobal persist $nip = 0\n[TextureOverrideComponent3]\nhash = 8d8097bc\n{body}\n")
    }

    fn at(top: i32, nip: i32) -> BTreeMap<String, i32> {
        BTreeMap::from([(String::from("top"), top), (String::from("nip"), nip)])
    }

    fn drawn(calls: &[DrawCall], top: i32, nip: i32) -> Vec<u32> {
        calls.iter().filter(|c| c.condition.holds(&at(top, nip))).map(|c| c.first_index).collect()
    }

    #[test]
    fn an_object_drawn_in_several_branches_is_one_call_wherever_any_draws_it() {
        let ini = wrapped(
            "if $top == 0\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\n    ; Draw Component 3 Top\n    drawindexed = 20, 0, 0\n\
             elif $top == 1\n    ; Draw Component 3 Top\n    drawindexed = 20, 0, 0\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\n\
             else\n    if $nip == 0\n        ; Draw Component 3 Body\n        drawindexed = 100, 500, 0\n    endif\nendif",
        );
        let calls = draws(&ini).calls;
        assert_eq!(calls.iter().map(|c| (c.first_index, c.label.as_deref())).collect::<Vec<_>>(), [(500, Some("3 Body")), (0, Some("3 Top"))]);
        assert_eq!(drawn(&calls, 0, 0), [500, 0]);
        assert_eq!(drawn(&calls, 1, 0), [500, 0]);
        assert_eq!(drawn(&calls, 2, 0), [500]);
        assert_eq!(drawn(&calls, 2, 1), Vec::<u32>::new());
    }

    #[test]
    fn an_object_first_drawn_in_one_branch_draws_where_another_branch_draws_it_among_the_rest() {
        let ini = wrapped(
            "if $nip == 0\n    drawindexed = 10, 0, 0\n    drawindexed = 10, 100, 0\n\
             else\n    drawindexed = 10, 200, 0\n    drawindexed = 10, 0, 0\n    drawindexed = 10, 100, 0\nendif",
        );
        let calls = draws(&ini).calls;
        assert_eq!((drawn(&calls, 0, 0), drawn(&calls, 0, 1)), (vec![0, 100], vec![200, 0, 100]));
    }

    #[test]
    fn a_layer_taken_back_as_a_run_draws_where_the_ini_draws_it_among_the_runs() {
        let mut found = draws(&wrapped("if $nip == 0
    drawindexed = 10, 0, 0
    drawindexed = 10, 100, 0
else
    drawindexed = 10, 200, 0
    drawindexed = 10, 0, 0
    drawindexed = 10, 100, 0
endif"));
        let mut layer = found.calls.remove(1);
        layer.layer = Some(super::Over::Part);
        found.take_as_run(layer);
        assert_eq!(found.calls.iter().map(|c| (c.first_index, c.layer.is_none())).collect::<Vec<_>>(), [(200, true), (0, true), (100, true)]);
    }

    #[test]
    fn objects_two_branches_draw_in_opposite_orders_keep_the_order_first_seen_and_what_draws_after_both_still_does() {
        let ini = wrapped(
            "if $nip == 0
    drawindexed = 10, 100, 0
    drawindexed = 10, 0, 0
    drawindexed = 10, 300, 0
             else
    drawindexed = 10, 200, 0
    drawindexed = 10, 0, 0
    drawindexed = 10, 100, 0
    drawindexed = 10, 300, 0
endif",
        );
        let calls = draws(&ini).calls;
        assert_eq!(calls.iter().map(|c| c.first_index).collect::<Vec<_>>(), [200, 100, 0, 300]);
    }

    #[test]
    fn a_range_drawn_under_another_name_fade_or_cut_stays_its_own_call() {
        let ini = wrapped(
            "if $top == 0\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\n\
             else\n    ; Draw Component 3 Skin\n    drawindexed = 100, 500, 0\nendif",
        );
        let calls = draws(&ini).calls;
        assert_eq!(calls.iter().map(|c| c.label.as_deref()).collect::<Vec<_>>(), [Some("3 Body"), Some("3 Skin")]);

        let unnamed = wrapped("if $top == 0\n    drawindexed = 100, 500, 0\nelse\n    drawindexed = 100, 500, 0\nendif");
        let calls = draws(&unnamed).calls;
        assert_eq!(calls.len(), 1);
        assert!([0, 1, 5].iter().all(|&top| calls[0].condition.holds(&at(top, 0))));
    }

    #[test]
    fn a_draw_under_a_shader_of_its_own_reading_other_bones_than_its_part_s_draw_is_no_layer_of_it() {
        let ini = |layer: &str| wrapped(&format!("match_first_index = 100\nmatch_index_count = 30\nvs-cb3 = ResourceA\ndrawindexed = 30, 100, 0\n{layer}run = CustomShaderOil\n[CustomShaderOil]\nps = Oil.hlsl\ndrawindexed = 30, 100, 0\n[ResourceA]\n[ResourceB]"));
        let layered = |layer: &str| draws(&ini(layer)).layers.len();
        assert_eq!((layered(""), layered("vs-cb3 = ResourceB\n")), (1, 0));
    }

    #[test]
    fn an_object_drawn_in_several_branches_wears_what_each_branch_bound() {
        let ini = wrapped("if $top == 0\n    ps-t0 = ResourceA\n    drawindexed = 100, 500, 0\nelse\n    drawindexed = 100, 500, 0\nendif\n[ResourceA]\nfilename = a.dds");
        let calls = draws(&ini).calls;
        assert_eq!(calls.len(), 1);
        let worn = |top: i32| -> Vec<String> {
            let bound = calls[0].bound.as_ref().expect("its ways followed");
            bound.iter().filter(|b| b.condition.holds(&at(top, 0))).flat_map(|b| b.registers.iter().filter_map(|(_, r)| r.clone())).collect()
        };
        assert_eq!((worn(0), worn(1)), (vec![String::from("resourcea")], Vec::new()));
    }

    #[test]
    fn an_object_cut_where_a_run_bound_the_mask_is_one_call_cut_there() {
        let ini = wrapped(
            "if $top == 0\n    Resource\\RabbitFX\\FXMap = ref ResourceMask\n    run = CommandList\\RabbitFX\\Run\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\n\
             else\n    ; Draw Component 3 Body\n    drawindexed = 100, 500, 0\nendif",
        );
        let calls = draws(&ini).calls;
        assert_eq!(calls.len(), 1);
        let cut = calls[0].cut.as_ref().expect("cut where the run ran");
        assert!(cut.holds(&at(0, 0)) && !cut.holds(&at(1, 0)));
        assert_eq!(drawn(&calls, 1, 0), [500]);
    }

    #[test]
    fn an_object_an_ini_building_a_palette_draws_in_several_branches_draws_each_branchs_files_under_its_branch() {
        let theirs = "namespace = Theirs\n[CommandListBuild]\ncs-u0 = ResourceCurrent\nrun = CustomShaderB\n[CustomShaderB]\ncs = b.hlsl\ndispatch = 1, 1, 1\n[ResourceCurrent]\n\
             [ResourceI0]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I0.buf\n[ResourceI1]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I1.buf\n[ResourceP0]\nstride = 12\nfilename = P0.buf\n[ResourceP1]\nstride = 12\nfilename = P1.buf\n";
        let theirs_at = |n: u32| format!("    ib = Resource\\Theirs\\I{n}\n    vb0 = Resource\\Theirs\\P{n}\n    drawindexed = 3, 0, 0\n");
        let (own, bare) = (String::from("    drawindexed = 3, 0, 0\n"), String::from("    ib = null\n    drawindexed = 3, 0, 0\n"));
        let drawn = |[first, second, last]: [&String; 3]| -> [Vec<Option<String>>; 3] {
            let part = format!(
                "namespace = Mine\n[Constants]\nglobal persist $v = 0\n[KeyV]\nkey = VK_F1\ntype = cycle\n$v = 0,1,2\n[TextureOverrideComponent3]\nhash = aa\nmatch_first_index = 100\nhandling = skip\nrun = CommandList\\Theirs\\Build\nvs-cb4 = ref Resource\\Theirs\\Current\n\
                 if $v == 0\n{first}elif $v == 1\n{second}else\n{last}endif\n"
            );
            let read = crate::read_together_beside(&crate::fixture::WWMI, &[(crate::fixture::WWMI.names)()], &[(r"Mods\A\Part\part.ini", &part), (r"Mods\A\Rig\theirs.ini", theirs)], &[], &Default::default(), &Default::default());
            [0, 1, 2].map(|v| {
                let at = BTreeMap::from([(String::from(r"\mine\v"), v)]);
                read.draws[0].calls.iter().filter(|c| c.condition.holds(&at)).map(|c| c.source.index.as_ref().map(|i| i.file.clone())).collect()
            })
        };
        let (zero, one) = (theirs_at(0), theirs_at(1));
        let file = |name: &str| vec![Some(format!("../Rig/{name}.buf"))];
        assert_eq!(drawn([&zero, &one, &bare]), [file("I0"), file("I1"), vec![]]);
        assert_eq!(drawn([&zero, &one, &own]), [file("I0"), file("I1"), vec![None]]);
        assert_eq!(drawn([&own, &bare, &own]), [vec![None], vec![], vec![None]]);
    }
}

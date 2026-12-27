// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::sync::Arc;

use xxmi_frameworks::WWMI;
use xxmi_eval::load_set::Worked;
use xxmi_ini::read_together_named;
use xxmi_answer::draws::Draws;
use xxmi_answer::asked::Buffer;
use xxmi_rest::{Holds, Layer, Places};
use xxmi_syntax::link::Registry;
use xxmi_world::{Asking, Laying, Question, Reply, Replying, Silent, World};

type AtRest = Arc<dyn Fn(&str, &str, &str) -> Option<Holds> + Send + Sync>;

const AROUND: &str = "[CommandListBones]\ncs-u6 = ResourcePalette\nrun = CustomShaderBones\n[CustomShaderBones]\ncs = Bones.hlsl\ndispatch = 1, 1, 1\n\
     [CustomShaderMove]\ncs = Move.hlsl\ndispatch = 1, 1, 1\n[CustomShaderFirst]\ncs = First.hlsl\ndispatch = 1, 1, 1\n[ResourcePalette]\n[ResourceMoved]\n[ResourceFirst]\n\
     [ResourceDrawn]\nformat = DXGI_FORMAT_R32G32B32_FLOAT\nstride = 12\n[ResourceIndex]\nformat = DXGI_FORMAT_R32_UINT\nfilename = I.buf\n\
     [ResourceBase]\nformat = DXGI_FORMAT_R32G32B32A32_FLOAT\nstride = 16\nfilename = Base.buf\n[ResourceStill]\nformat = DXGI_FORMAT_R32G32B32_FLOAT\nstride = 12\nfilename = Still.buf\n";

const DRAWN_MOVED: &str = "ResourceDrawn = copy ResourceMoved\nvb0 = ResourceDrawn\n";

fn mine(lines: &str) -> String {
    format!(
        "namespace = Mine\n[Constants]\nglobal persist $x = 0\n[KeyX]\nkey = VK_F1\ntype = cycle\n$x = 0,1\n[TextureOverrideComponent0]\nhash = 0a0b0c0d\nmatch_first_index = 0\nmatch_index_count = 900\nhandling = skip\n\
         ib = ResourceIndex\nvs-cb4 = ResourcePalette\nrun = CommandListBones\n{lines}drawindexed = 3, 0, 0\n{AROUND}"
    )
}

fn holding(rest: &AtRest, question: &Question) -> Reply {
    match question {
        Question::Holds { ini, shader, output } => rest(ini, shader, output).map_or(Reply::Unknown, Reply::Holds),
        _ => Reply::Unknown,
    }
}

fn read_beside(ini: &str, beside: &[(&str, &str)], rest: Option<&AtRest>) -> Draws {
    match rest {
        Some(rest) => read_in(ini, beside, &Replying(|question: &Question| holding(rest, question))),
        None => read_in(ini, beside, &Silent),
    }
}

fn read_in(ini: &str, beside: &[(&str, &str)], world: &dyn World) -> Draws {
    let inis = [(r"Mods\M\mod.ini", ini)];
    read_together_named(&WWMI, &[&Registry::default()], (&inis, beside), (&Asking::new(world), &Default::default()), &|_, _| None, &Worked::default(), &Default::default()).draws.remove(0)
}

fn read(ini: &str, rest: Option<&AtRest>) -> Draws {
    read_beside(ini, &[], rest)
}

fn at(x: i32) -> BTreeMap<String, i32> {
    BTreeMap::from([(String::from(r"\mine\x"), x)])
}

fn shaders_writing_what_they_read() -> AtRest {
    Arc::new(|ini, shader, output| (ini == r"Mods\M\mod.ini" && ["Move.hlsl", "First.hlsl"].contains(&shader) && output == "cs-u0").then(|| Holds::Whole(String::from("cs-t1"))))
}

fn drawn_files(read: &Draws) -> Vec<&str> {
    read.calls.iter().filter_map(|call| call.source.vertex[0].as_ref().map(|buffer| buffer.file.as_str())).collect()
}

#[test]
fn a_stream_a_pass_writes_draws_the_file_a_row_says_it_equals_at_rest_in_the_shape_of_what_it_is_copied_into_on_the_way_the_pass_ran() {
    let ini = mine(&format!("cs-t1 = ResourceBase\ncs-u0 = ResourceMoved\nif $x == 1\n    run = CustomShaderMove\nendif\n{DRAWN_MOVED}"));
    let drawn = read(&ini, Some(&shaders_writing_what_they_read()));
    let [call] = &drawn.calls[..] else { panic!("{:?}", drawn.calls) };
    let vertex = call.source.vertex[0].as_ref().expect("the file the pass writes at rest");
    let described = ini.replacen("[ResourceDrawn]\nformat = DXGI_FORMAT_R32G32B32_FLOAT\nstride = 12\n", "[ResourceDrawn]\n", 1).replacen(DRAWN_MOVED, &format!("ResourceDrawn = copy_desc ResourceStill\n{DRAWN_MOVED}"), 1);
    assert_eq!(read(&described, Some(&shaders_writing_what_they_read())).calls[0].source, call.source, "a shape a copy_desc gives it");
    assert_eq!((vertex.file.as_str(), vertex.format.as_str(), vertex.stride), ("Base.buf", "DXGI_FORMAT_R32G32B32_FLOAT", 12));
    assert_eq!((call.condition.holds(&at(1)), call.condition.holds(&at(0))), (true, false));
}

#[test]
fn a_way_waiting_on_a_pass_no_row_answers_is_left_out_and_the_draw_s_other_ways_stay() {
    let lines = format!("cs-t1 = ResourceBase\ncs-u0 = ResourceMoved\nrun = CustomShaderMove\nif $x == 1\n    vb0 = ResourceStill\nelse\n    {DRAWN_MOVED}endif\n");
    let no_row: AtRest = Arc::new(|_, _, _| None);
    for rest in [None, Some(&no_row)] {
        let read = read(&mine(&lines), rest);
        assert_eq!(drawn_files(&read), ["Still.buf"]);
        assert_eq!((read.calls[0].condition.holds(&at(1)), read.calls[0].condition.holds(&at(0))), (true, false));
        assert_eq!(read.remaps.undrawn, 0);
        assert_eq!(read.remaps.waiting.iter().map(String::as_str).collect::<Vec<_>>(), ["Move.hlsl"]);
    }
}

#[test]
fn a_stream_beside_a_file_position_waiting_on_a_pass_no_row_answers_keeps_the_draw() {
    let no_row: AtRest = Arc::new(|_, _, _| None);
    let lines = "cs-t1 = ResourceBase
cs-u0 = ResourceMoved
run = CustomShaderMove
vb0 = ResourceStill
ResourceDrawn = copy ResourceMoved
vb1 = ResourceDrawn
";
    assert_eq!(drawn_files(&read(&mine(lines), Some(&no_row))), ["Still.buf"]);
}

const FROM_PRESENT: &str = "[Present]\ncs-t1 = ResourceBase\ncs-u0 = ResourceMoved\nif $x == 1\n    run = CustomShaderMove\nendif\nResourceDrawn = copy ResourceMoved\n";

#[test]
fn a_stream_a_pass_of_present_writes_draws_the_file_it_equals_at_rest_where_no_pass_of_the_part_s_own_writes_it() {
    let ini = format!("{}{FROM_PRESENT}", mine("vb0 = ResourceDrawn\n"));
    let resting = read(&ini, Some(&shaders_writing_what_they_read()));
    assert_eq!(drawn_files(&resting), ["Base.buf"]);
    assert!(resting.remaps.waiting.is_empty());
    let no_row = read(&ini, Some(&(Arc::new(|_: &str, _: &str, _: &str| None) as AtRest)));
    assert_eq!((drawn_files(&no_row).len(), no_row.remaps.waiting.iter().map(String::as_str).collect::<Vec<_>>()), (0, vec!["Move.hlsl"]));
    let over = "cs-t1 = ResourceStill\ncs-u0 = ResourceMoved\nrun = CustomShaderMove\nResourceDrawn = copy ResourceMoved\nvb0 = ResourceDrawn\n";
    assert_eq!(drawn_files(&read(&format!("{}{FROM_PRESENT}", mine(over)), Some(&shaders_writing_what_they_read()))), ["Still.buf"]);
}

#[test]
fn of_the_passes_present_runs_into_one_stream_the_last_to_write_it_answers_and_one_no_row_answers_leaves_its_ways_out() {
    let present = |later: &str| format!("[Present]\ncs-t1 = ResourceBase\ncs-u0 = ResourceMoved\nrun = CustomShaderMove\nif $x == 1\n    cs-t1 = ResourceStill\n    run = {later}\nendif\nResourceDrawn = copy ResourceMoved\n");
    let drawn = |ini: &str| {
        let read = read(ini, Some(&shaders_writing_what_they_read()));
        [0, 1].map(|x| read.calls.iter().filter(|call| call.condition.holds(&at(x))).filter_map(|call| call.source.vertex[0].as_ref().map(|buffer| buffer.file.clone())).collect::<Vec<_>>())
    };
    let one = |file: &str| vec![file.to_string()];
    assert_eq!(drawn(&format!("{}{}", mine("vb0 = ResourceDrawn\n"), present("CustomShaderFirst"))), [one("Base.buf"), one("Still.buf")]);
    let unproven = format!("{}[CustomShaderOther]\ncs = Other.hlsl\ndispatch = 1, 1, 1\n", present("CustomShaderOther"));
    assert_eq!(drawn(&format!("{}{unproven}", mine("vb0 = ResourceDrawn\n"))), [one("Base.buf"), Vec::new()]);
    let listed = "[Present]\nrun = CommandListDeform\ncs-t1 = ResourceBase\ncs-u0 = ResourceMoved\nrun = CustomShaderMove\nResourceDrawn = copy ResourceMoved\n[CommandListDeform]\ncs-t1 = ResourceStill\ncs-u0 = ResourceMoved\nrun = CustomShaderFirst\n";
    assert_eq!(drawn(&format!("{}{listed}", mine("vb0 = ResourceDrawn\n"))), [one("Base.buf"), one("Base.buf")]);
    let in_place = "[Present]\ncs-t1 = ResourceBase\ncs-u0 = ResourceMoved\nrun = CustomShaderMove\ncs-t1 = ResourceMoved\nrun = CustomShaderFirst\nResourceDrawn = copy ResourceMoved\n";
    assert_eq!(drawn(&format!("{}{in_place}", mine("vb0 = ResourceDrawn\n"))), [one("Base.buf"), one("Base.buf")]);
    let own = "if $x == 1\n    cs-t1 = ResourceStill\n    cs-u0 = ResourceMoved\n    run = CustomShaderMove\nendif\nResourceDrawn = copy ResourceMoved\nvb0 = ResourceDrawn\n";
    assert_eq!(drawn(&format!("{}{unproven}", mine(own))), [one("Base.buf"), one("Still.buf")]);
}

#[test]
fn a_pass_reading_another_pass_s_output_is_followed_to_the_file_the_first_reads() {
    let lines = format!("cs-t1 = ResourceBase\ncs-u0 = ResourceFirst\nrun = CustomShaderFirst\ncs-t1 = ResourceFirst\ncs-u0 = ResourceMoved\nrun = CustomShaderMove\n{DRAWN_MOVED}");
    assert_eq!(drawn_files(&read(&mine(&lines), Some(&shaders_writing_what_they_read()))), ["Base.buf"]);
}

#[test]
fn passes_reading_each_other_s_outputs_leave_the_way_out() {
    let lines = format!("cs-t1 = ResourceFirst\ncs-u0 = ResourceMoved\nrun = CustomShaderMove\ncs-t1 = ResourceMoved\ncs-u0 = ResourceFirst\nrun = CustomShaderFirst\n{DRAWN_MOVED}");
    assert!(read(&mine(&lines), Some(&shaders_writing_what_they_read())).calls.is_empty());
}

#[test]
fn a_stream_a_test_partly_of_game_state_leaves_unread_on_a_built_palette_is_read_again_as_what_the_way_writing_it_gave() {
    let lines = "vb0 = ResourceStill\nif $x == 1 && ps-t1 == 7.5\n    vb0 = ResourceBase\nendif\n";
    let read = read(&mine(lines), None);
    let file = |x: i32| read.calls.iter().filter(|call| call.condition.holds(&at(x))).filter_map(|call| call.source.vertex[0].as_ref()).map(|buffer| buffer.file.as_str()).collect::<Vec<_>>();
    assert_eq!((file(1), file(0)), (vec!["Base.buf"], vec!["Still.buf"]));
    assert_eq!(read.remaps.undrawn, 0);
}

#[test]
fn a_second_read_that_answers_a_way_keeps_the_draw_a_list_beside_the_mod_holds() {
    let part = "[TextureOverrideComponent1]\nhash = 0a0b0c0d\nmatch_first_index = 900\nmatch_index_count = 30\nhandling = skip\nib = ResourceIndex\nvs-cb4 = ResourcePalette\nrun = CommandListBones\nvb0 = ResourceLast\nrun = CommandList\\lib\\Draw\n[ResourceLast]\nformat = DXGI_FORMAT_R32G32B32_FLOAT\nstride = 12\nfilename = Last.buf\n";
    let ini = format!("{}{part}", mine("vb0 = ResourceStill\nif $x == 1 && ps-t1 == 7.5\n    vb0 = ResourceBase\nendif\n"));
    let read = read_beside(&ini, &[(r"Mods\M\lists.ini", "namespace = lib\n[CommandListDraw]\ndrawindexed = 30, 900, 0\n")], None);
    assert_eq!(read.remaps.undrawn, 0);
    assert_eq!(drawn_files(&read).iter().filter(|file| **file == "Last.buf").count(), 1, "{:?}", drawn_files(&read));
}

#[test]
fn a_draw_again_over_a_run_reads_the_file_the_run_beneath_it_reads_at_rest() {
    let again = "drawindexed = 3, 0, 0\nrun = CustomShaderOver\n";
    let shader = "[CustomShaderOver]\nps = Over.hlsl\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\nhandling = skip\ndrawindexed = 3, 0, 0\n";
    let lines = format!("cs-t1 = ResourceBase\ncs-u0 = ResourceMoved\nrun = CustomShaderMove\n{DRAWN_MOVED}{again}");
    let read = read(&format!("{}{shader}", mine(&lines).replacen("drawindexed = 3, 0, 0\n[CommandListBones]", "[CommandListBones]", 1)), Some(&shaders_writing_what_they_read()));
    let files = |calls: &[xxmi_answer::call::DrawCall]| calls.iter().map(|call| call.source.vertex[0].as_ref().map(|buffer| buffer.file.clone())).collect::<Vec<_>>();
    assert_eq!((files(&read.calls), files(&read.layers)), (vec![Some(String::from("Base.buf"))], vec![Some(String::from("Base.buf"))]));
}

const LAID: &str = "[Present]\ncs-u0 = ResourceMoved\ncs-t1 = ResourceStill\nrun = CustomShaderMove\nif $x == 1\n    cs-t1 = ResourceBase\n    run = CustomShaderFirst\nendif\nrun = CustomShaderNudge\nResourceDrawn = copy ResourceMoved\n[CustomShaderNudge]\ncs = Nudge.hlsl\ndispatch = 1, 1, 1\n";

fn laying(spelled: &Laying) -> Option<Buffer> {
    let laid: Vec<String> = spelled.stream.laid.iter().map(|(places, table)| format!("{places:?} of {}", table.file)).collect();
    let whole: Vec<&str> = spelled.whole.iter().map(|own| own.file.as_str()).collect();
    let (index, drawn) = (spelled.index.file.as_str(), spelled.drawn);
    Some(Buffer { file: format!("{:?} under {}, beside {whole:?}, {index} {drawn:?}", spelled.stream.whole, laid.join(" under ")), ..spelled.shape.clone() })
}

#[test]
fn a_stream_passes_lay_in_turn_is_asked_for_with_each_table_in_the_order_they_ran_and_the_draw_reading_it() {
    let spans = |at: u32| Places::Spans(vec![[at, 1]]);
    let holds: AtRest = Arc::new(move |_, shader, _| match shader {
        "Move.hlsl" => Some(Holds::Laid(vec![Layer { table: String::from("cs-t1"), places: spans(1) }])),
        "First.hlsl" => Some(Holds::Laid(vec![Layer { table: String::from("cs-t1"), places: spans(2) }, Layer { table: String::from("cs-t1"), places: spans(3) }])),
        "Nudge.hlsl" => Some(Holds::Whole(String::from("cs-u0"))),
        _ => None,
    });
    let ini = format!("{}{LAID}", mine("vb0 = ResourceDrawn\n"));
    let drawn = |lays: fn(&Laying) -> Option<Buffer>| {
        let world = Replying(|question: &Question| match question {
            Question::Laid { laying, .. } => lays(laying).map_or(Reply::Unknown, Reply::Buffer),
            _ => holding(&holds, question),
        });
        let read = read_in(&ini, &[], &world);
        [0, 1].map(|x| read.calls.iter().filter(|call| call.condition.holds(&at(x))).filter_map(|call| call.source.vertex[0].clone()).map(|buffer| buffer.file).collect::<Vec<_>>())
    };
    let beside = r#"beside ["Still.buf"], I.buf (0, 3, 0)"#;
    assert_eq!(drawn(laying), [
        vec![format!("None under Spans([[1, 1]]) of Still.buf, {beside}")],
        vec![format!("None under Spans([[1, 1]]) of Still.buf under Spans([[2, 1]]) of Base.buf under Spans([[3, 1]]) of Base.buf, {beside}")],
    ]);
    assert_eq!(drawn(|_| None), [Vec::<String>::new(), Vec::new()], "a stream that cannot be laid leaves its draw out");
}

#[test]
fn a_list_run_from_present_and_by_a_switch_from_the_part_again_draws_what_it_writes_at_each_value() {
    let ini = format!("{}[Present]\nrun = CommandListSkin\n[CommandListSkin]\ncs-t1 = ResourceBase\ncs-u0 = ResourceMoved\nrun = CustomShaderMove\nResourceDrawn = copy ResourceMoved\n", mine("if $x == 1\n    run = CommandListSkin\nendif\nvb0 = ResourceDrawn\n"));
    let read = read(&ini, Some(&shaders_writing_what_they_read()));
    let drawn = |x: i32| read.calls.iter().filter(|call| call.condition.holds(&at(x))).filter_map(|call| call.source.vertex[0].as_ref()).map(|buffer| buffer.file.as_str()).collect::<Vec<_>>();
    assert_eq!([drawn(0), drawn(1)], [["Base.buf"], ["Base.buf"]]);
}

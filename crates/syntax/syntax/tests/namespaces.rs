// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::namespace::{bare, foreign, key, of_source, of_variable, own_resource, read_in, variables, word};

#[test]
fn a_variable_s_word_is_its_bare_name_without_its_dollar_or_the_exporter_s_swapvar() {
    assert_eq!(["$\\ns\\SwapVar_neiku", "$swapvar_neiku", "neiku", "$swapvar"].map(word), ["neiku", "neiku", "neiku", "swapvar"]);
}

#[test]
fn an_empty_namespace_is_no_key() {
    assert_eq!(key(""), None);
}

#[test]
fn a_variable_reads_in_the_namespace_before_its_last_backslash() {
    assert_eq!(of_variable(r"$\fll\master\swapvar"), Some((r"fll\master", "swapvar")));
    assert_eq!(of_variable(r"\wwmiv1\active"), Some(("wwmiv1", "active")));
    assert_eq!(of_variable("$swapvar"), None);
    assert!(!foreign(r"\fll\master\swapvar", [r"fll\master"].into_iter()));
    assert!(foreign(r"\fll\swapvar", [r"fll\master"].into_iter()));
    assert!(!foreign("swapvar", std::iter::empty()));
}

#[test]
fn a_name_is_bare_after_the_last_backslash_of_whatever_it_is_spelled_in() {
    let spelled = [r"$\fll\master\swapvar", r"mods/a/mod.ini\swapvar", r"resource\fll\swapvar", "swapvar"];
    assert_eq!(spelled.map(bare), ["swapvar"; 4]);
}

#[test]
fn a_namespace_keeps_its_outer_backslashes_as_the_loader_stores_them() {
    let own = of_source(b"namespace = \\Foo\n[Constants]\n").expect("declared");
    assert_eq!(own, r"\foo");
    assert!(foreign(r"$\foo\x", [own.as_str()].into_iter()));
    assert!(!foreign(r"$\\foo\x", [own.as_str()].into_iter()));
}

#[test]
fn a_variable_ends_where_the_loaders_lexer_ends_it() {
    let code = r"if $\ShaderFixes\help.ini\notification_timeout > 0 && $\fll-x\master\v == $Swap-1";
    let read: Vec<&str> = variables(code).collect();
    assert_eq!(read, [r"$\ShaderFixes\help.ini\notification_timeout", r"$\fll-x\master\v", "$Swap"]);
}

#[test]
fn a_file_reads_in_the_namespaces_its_lines_name_before_a_semicolon() {
    let read: Vec<(&str, &str)> = read_in("if $\\a\\b == $c ; $\\c\\d\n; $\\e\\f = 1\n$g = $\\h\\i\n").collect();
    assert_eq!(read, [("a", "b"), ("h", "i")]);
}

#[test]
fn a_run_in_its_own_namespace_names_its_files_own_section_of_any_kind_a_run_names() {
    use xxmi_syntax::link::run_target;
    assert_eq!(run_target(r"CommandList\Mine\Draw", Some("mine")), "commandlistdraw");
    assert_eq!(run_target(r"BuiltInCustomShader\Mine\Draw", Some("mine")), "builtincustomshaderdraw");
    assert_eq!(run_target(r"CommandList\Theirs\Draw", Some("mine")), r"commandlist\theirs\draw");
    assert_eq!(run_target(r"Resource\Mine\Draw", Some("mine")), r"resource\mine\draw");
}

#[test]
fn a_resource_spelled_in_its_own_namespace_is_the_section_it_declares_and_any_other_spelling_none() {
    assert_eq!(own_resource(Some("mine"), r"resource\mine\bones").as_deref(), Some("resourcebones"));
    assert_eq!(own_resource(Some("other"), r"resource\mine\bones"), None);
    assert_eq!(own_resource(None, r"resource\mine\bones"), None);
    assert_eq!(own_resource(Some("mine"), "resourcebones"), None);
}

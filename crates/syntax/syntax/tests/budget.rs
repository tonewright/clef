// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use xxmi_syntax::statement;
use xxmi_syntax::{Document, Fate, Optimistic, Origin};

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

fn count() {
    let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
}

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn component(index: usize) -> String {
    format!(
        "[TextureOverrideComponent{index}]\nhash = 1234abcd\nmatch_first_index = {first}\nmatch_index_count = 900\n\
         $\\WWMIv1\\ActiveComponent = {index}\nib = ResourceIndexBuffer\nif $state == 1\n\
         ps-t0 = ref ResourceTexture{index}\ndrawindexed = 900, {first}, 0\nelse if $state == 2 && $flag\n\
         run = CommandListOther\nelse\nhandling = skip\nendif\n\n[ResourceTexture{index}]\nfilename = t{index}.dds\n\n",
        first = index * 900
    )
}

fn library(components: usize) -> String {
    let mut text = String::from("; WWMI BETA-8 INI\n[Constants]\nglobal persist $state = 0\nglobal $flag = 1\n\n");
    for index in 0..components {
        text.push_str(&component(index));
    }
    text
}

fn allocations(work: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.with(Cell::get);
    work();
    ALLOCATIONS.with(Cell::get) - before
}

#[test]
fn reading_a_file_allocates_a_count_that_grows_with_the_log_of_its_size() {
    let small = library(10);
    let large = library(1000);
    let few = allocations(|| drop(Document::parse(small.as_bytes(), Origin::Included)));
    let many = allocations(|| drop(Document::parse(large.as_bytes(), Origin::Included)));
    println!("{few} allocations for 10 components, {many} for 1000");
    assert!(few <= 12, "{few}");
    assert!(many <= few + 24, "{many}");
}

#[test]
fn reading_a_command_list_allocates_a_bounded_count_per_block() {
    let text = library(200);
    let document = Document::parse(text.as_bytes(), Origin::Included);
    let sections: Vec<u32> = (0..document.sections().len() as u32)
        .filter(|&s| document.sections()[s as usize].fate == Fate::Kept && document.sections()[s as usize].kind.is_command_list())
        .collect();
    let count = allocations(|| {
        for &section in &sections {
            drop(statement::read(&document, section, &Optimistic));
        }
    });
    println!("{count} allocations for {} lists", sections.len());
    assert!(count <= sections.len() * 5, "{count} for {} lists", sections.len());
}

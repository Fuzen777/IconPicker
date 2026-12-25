//! Reading the icons inside executables, ported from the WinUI app's ExeIconExtractorTests.

mod common;

use std::fs;
use std::path::Path;

use common::icon_exe;
use icon_picker_core::icons::{count_icons, extract_icon_file, list_icons, read_ico_image_sizes};

#[test]
fn first_icon_is_a_valid_ico_file() {
    assert!(count_icons(&icon_exe()) > 0);
    let icon = extract_icon_file(&icon_exe(), 0).unwrap();
    assert!(!read_ico_image_sizes(&icon).unwrap().is_empty());
}

#[test]
fn index_past_the_last_icon_gives_none() {
    assert_eq!(extract_icon_file(&icon_exe(), 9999), None);
}

#[test]
fn negative_index_is_the_resource_id() {
    // imageres.dll numbers its groups; 3 is the standard folder icon, the app's own use of a negative index.
    let library =
        Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\imageres.dll");
    let by_id = extract_icon_file(&library, -3).unwrap();

    let position =
        (0..10).find(|index| extract_icon_file(&library, *index).as_ref() == Some(&by_id));

    assert!(position.is_some());
    assert_eq!(extract_icon_file(&library, -65000), None);
}

#[test]
fn list_reports_index_and_largest_size() {
    let icons = list_icons(&icon_exe(), usize::MAX);

    assert_eq!(icons[0].index, 0);
    assert!(icons[0].largest_size >= 16);
}

#[test]
fn file_that_isnt_an_executable_has_no_icons() {
    let folder = tempfile::tempdir().unwrap();
    let fake = folder.path().join("fake.exe");
    fs::write(&fake, "not an executable").unwrap();

    assert_eq!(count_icons(&fake), 0);
    assert_eq!(extract_icon_file(&fake, 0), None);
    assert!(list_icons(&fake, usize::MAX).is_empty());
}

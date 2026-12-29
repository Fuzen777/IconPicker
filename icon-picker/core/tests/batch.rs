//! Batch's rows: their starting ticks, the filters, Select All, and what Apply and Remove Icons act on.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{copy_icon_exe, create_folder, create_shortcut, icon_file, write_file, write_picture};
use icon_picker_core::applying::{ApplyJob, ChangeOutcome, IconChange, IconTarget, apply_changes};
use icon_picker_core::batch::{
    Batch, BatchView, FilterCounts, PlannedChange, RowFilters, RowSearch, RowView, TickedRows,
};
use icon_picker_core::folders::FolderIconState;
use icon_picker_core::icons::IconSource;
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::search::{direct_rows, find_candidates, inspect_file};

const ALL: RowFilters = RowFilters {
    already_set: true,
    only_pictures: true,
    no_match: true,
};

/// Folders in every state: `App` with an exe, `Broken` whose icon file is gone, `Empty`, `Picture` with only a picture, and
/// `Set` which has an icon.
fn library() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let library = create_folder(root.path(), "Library");
    copy_icon_exe(&library, r"App\App.exe");
    copy_icon_exe(&library, r"Broken\Broken.exe");
    create_folder(&library, "Empty");
    write_picture(&library, r"Picture\cover.png", 64, 64);
    copy_icon_exe(&library, r"Set\Set.exe");
    let icon = write_file(root.path(), "custom.ico", icon_file([0, 0, 255]));
    let icon = icon_source(&icon);
    for name in ["Set", "Broken"] {
        set_icon(&library.join(name), icon.clone());
    }
    fs::remove_file(library.join(r"Broken\folder-icon.ico")).unwrap();
    (root, library)
}

fn icon_source(path: &Path) -> IconSource {
    let icons = inspect_file(path, path.parent().unwrap());
    icons.into_iter().next().unwrap().source
}

fn set_icon(folder: &Path, source: IconSource) {
    let change = IconChange::SetFolderIcon {
        folder: folder.to_path_buf(),
        source,
        shortcut: None,
    };
    assert_eq!(run(vec![change]), [ChangeOutcome::Applied]);
}

fn run(changes: Vec<IconChange>) -> Vec<ChangeOutcome> {
    let target = IconTarget::Copy;
    apply_changes(&ApplyJob { target, changes }, &TaskProgress::default())
}

fn opened(folders: &[&Path]) -> Batch {
    let mut batch = Batch::default();
    let rows = folders
        .iter()
        .map(|folder| (folder.to_path_buf(), direct_rows(folder)));
    batch.set_rows(rows.collect(), true);
    batch
}

/// Runs the next row's search to its end. Gives whether there was one.
fn search_next(batch: &mut Batch) -> bool {
    let Some(search) = batch.start_next_search() else {
        return false;
    };
    batch.set_icon(
        search.id,
        FolderIconState::read(&search.row.folder).unwrap(),
    );
    let row = &search.row;
    let found = find_candidates(&row.folder, &row.search_names, &search.progress);
    batch.finish_search(search.id, found);
    true
}

fn searched(folder: &Path) -> Batch {
    let mut batch = opened(&[folder]);
    while search_next(&mut batch) {}
    batch.finish_searches();
    batch
}

fn view(batch: &mut Batch) -> BatchView {
    batch.view(IconTarget::Copy)
}

fn row(batch: &mut Batch, name: &str) -> RowView {
    let mut rows = view(batch).rows.into_iter();
    rows.find(|row| row.name == name).unwrap()
}

fn shown(batch: &mut Batch) -> Vec<String> {
    let rows = view(batch).rows.into_iter();
    rows.map(|row| row.name).collect()
}

fn ticked(batch: &mut Batch) -> Vec<String> {
    let rows = view(batch).rows.into_iter();
    rows.filter(|row| row.is_ticked)
        .map(|row| row.name)
        .collect()
}

/// Makes the changes and tells the batch, as the app does.
fn make(batch: &mut Batch, planned: &[PlannedChange]) {
    let outcomes = run(planned
        .iter()
        .map(|planned| planned.change.clone())
        .collect());
    for (planned, outcome) in planned.iter().zip(outcomes) {
        let (folder, _) = planned.change.folder();
        batch.finish_change(planned, &outcome, FolderIconState::read(folder).unwrap());
    }
    batch.finish_changes();
}

/// Adds a file by hand to a row's picker.
fn add(batch: &mut Batch, name: &str, file: &Path) {
    let row = row(batch, name);
    let files = vec![(file.to_path_buf(), inspect_file(file, &row.folder))];
    batch.change_picker(row.id, |picker| picker.add_files(files));
}

#[test]
fn folders_without_a_working_icon_start_ticked() {
    let (_root, library) = library();
    let mut batch = searched(&library);

    assert_eq!(
        shown(&mut batch),
        ["App", "Broken", "Empty", "Picture", "Set"]
    );
    assert_eq!(ticked(&mut batch), ["App", "Broken", "Picture"]);
    let own = row(&mut batch, "Set");
    assert!(own.has_working_icon && own.can_tick && own.new_icon.is_some());
    assert!(
        !row(&mut batch, "Empty").can_tick,
        "nothing to set or remove"
    );
    let view = view(&mut batch);
    assert_eq!(
        (view.apply_count, view.remove_count, view.with_icon_count),
        (3, 1, 2)
    );
    assert_eq!(view.ticked_rows, TickedRows::Some);
    assert!(!batch.has_unapplied_changes(), "a prediction is no loss");
}

#[test]
fn filters_hide_rows_and_keep_their_ticks() {
    let (_root, library) = library();
    let mut batch = searched(&library);
    let picture = row(&mut batch, "Picture").id;
    batch.select(Some(picture));

    batch.set_filters(RowFilters {
        already_set: false,
        ..ALL
    });
    assert_eq!(shown(&mut batch), ["App", "Broken", "Empty", "Picture"]);
    batch.set_filters(RowFilters {
        no_match: false,
        ..ALL
    });
    assert_eq!(shown(&mut batch), ["App", "Broken", "Picture", "Set"]);
    assert!(view(&mut batch).selected.is_some());
    batch.set_filters(RowFilters {
        only_pictures: false,
        ..ALL
    });
    assert_eq!(shown(&mut batch), ["App", "Broken", "Empty", "Set"]);
    let hidden = view(&mut batch);
    assert!(hidden.selected.is_none(), "the selected row is hidden");
    assert_eq!((hidden.apply_count, hidden.count), (2, 5));
    assert_eq!(batch.changes_to_apply().len(), 2);
    // Neither Select All nor what it unticks reaches the hidden row.
    batch.toggle_all();
    assert_eq!(view(&mut batch).ticked_rows, TickedRows::None);
    batch.set_filters(ALL);
    assert_eq!(ticked(&mut batch), ["Picture"]);
}

#[test]
fn filters_count_their_rows_whether_they_are_shown_or_not() {
    let (_root, library) = library();
    let mut batch = searched(&library);
    let expected = FilterCounts {
        already_set: 1,
        only_pictures: 1,
        no_match: 1,
    };
    assert_eq!(view(&mut batch).filter_counts, expected);

    batch.set_filters(RowFilters {
        already_set: false,
        only_pictures: false,
        no_match: false,
    });
    assert_eq!(view(&mut batch).filter_counts, expected);
}

#[test]
fn hidden_rows_can_be_shown_until_a_filter_changes() {
    let (_root, library) = library();
    let filters = RowFilters {
        no_match: false,
        ..ALL
    };
    let mut batch = searched(&library);
    batch.set_filters(filters);
    let hidden = shown(&mut batch);

    batch.show_hidden();
    assert_eq!(shown(&mut batch).len(), 5);
    assert_eq!(view(&mut batch).filters, filters, "the choice is kept");
    batch.finish_changes();
    assert_eq!(shown(&mut batch).len(), 5, "a change doesn't hide them");

    batch.set_filters(filters);
    assert_eq!(shown(&mut batch), hidden);
}

#[test]
fn row_picked_by_hand_is_not_hidden_as_one_with_only_pictures_or_no_match() {
    let (root, library) = library();
    let outside = write_picture(root.path(), "outside.png", 32, 32);
    let mut batch = searched(&library);
    add(&mut batch, "Picture", &outside);
    add(&mut batch, "Empty", &outside);

    batch.set_filters(RowFilters {
        only_pictures: false,
        no_match: false,
        ..ALL
    });

    assert_eq!(
        shown(&mut batch),
        ["App", "Broken", "Empty", "Picture", "Set"]
    );
}

#[test]
fn select_all_unticks_when_any_is_ticked_and_ticks_what_can_be() {
    let (_root, library) = library();
    let mut batch = searched(&library);

    batch.toggle_all();
    assert!(ticked(&mut batch).is_empty());
    assert!(!batch.has_unapplied_changes(), "unticking loses nothing");
    batch.toggle_all();
    assert_eq!(ticked(&mut batch), ["App", "Broken", "Picture", "Set"]);
    assert_eq!(view(&mut batch).ticked_rows, TickedRows::All);
    assert!(batch.has_unapplied_changes());
}

#[test]
fn picking_ticks_the_row_and_stops_only_its_search() {
    let (root, library) = library();
    let outside = write_picture(root.path(), "outside.png", 32, 32);
    let mut batch = opened(&[&library]);
    add(&mut batch, "Set", &outside);
    // A file without an icon changes nothing.
    add(
        &mut batch,
        "Empty",
        &write_file(root.path(), "text.ico", "text"),
    );
    assert_eq!(ticked(&mut batch), ["Set"]);

    while search_next(&mut batch) {}
    batch.finish_searches();

    assert_eq!(ticked(&mut batch), ["App", "Broken", "Picture", "Set"]);
    let picked = row(&mut batch, "Set");
    assert_eq!(picked.new_icon.unwrap().origin, outside.to_string_lossy());
    batch.select(Some(picked.id));
    let picker = view(&mut batch).selected.unwrap();
    assert!(picker.is_search_stopped && picker.count == 1);
    let planned = batch.changes_to_apply();
    let by_hand: Vec<_> = planned
        .iter()
        .map(|planned| planned.joins_recent_icons)
        .collect();
    assert_eq!(by_hand, [false, false, false, true]);
}

#[test]
fn cancelling_keeps_what_was_found() {
    let (_root, library) = library();
    let mut batch = opened(&[&library]);
    search_next(&mut batch);
    let running = batch.start_next_search().unwrap();
    batch.cancel();

    // The running search can still end just then.
    let found = find_candidates(
        &running.row.folder,
        &running.row.search_names,
        &TaskProgress::default(),
    );
    batch.finish_search(running.id, found);
    batch.finish_searches();

    // Its search was told to stop.
    let row = &running.row;
    assert!(find_candidates(&row.folder, &row.search_names, &running.progress).is_err());
    assert!(batch.start_next_search().is_none());
    let view = view(&mut batch);
    assert!(view.is_cancelled && !view.is_searching);
    assert_eq!(view.searched_count, 1);
    let searches: Vec<_> = view.rows.iter().map(|row| row.search).collect();
    assert_eq!(searches[0], RowSearch::Searched);
    assert!(
        searches[1..]
            .iter()
            .all(|search| *search == RowSearch::NotSearched)
    );
    assert_eq!(ticked(&mut batch), ["App"]);
    batch.select(Some(running.id));
    assert!(
        batch
            .view(IconTarget::Copy)
            .selected
            .unwrap()
            .is_search_cancelled
    );
}

#[test]
fn cancelling_before_the_rows_are_found_leaves_none() {
    let (_root, library) = library();
    let mut batch = Batch::default();
    batch.cancel();
    batch.set_rows(vec![(library.clone(), direct_rows(&library))], true);

    let view = view(&mut batch);
    assert!(view.rows.is_empty() && view.is_cancelled && !view.is_finding_rows);
}

#[test]
fn applying_works_during_the_search_and_leaves_the_rest() {
    let (_root, library) = library();
    let mut batch = opened(&[&library]);
    search_next(&mut batch);
    let planned = batch.changes_to_apply();
    assert_eq!(planned.len(), 1);
    // The next row is searched while the first one's icon is set.
    search_next(&mut batch);
    make(&mut batch, &planned);

    assert!(library.join(r"App\folder-icon.ico").is_file());
    let applied = row(&mut batch, "App");
    assert!(applied.has_working_icon && !applied.is_ticked);
    assert_eq!(applied.outcome.unwrap().outcome, ChangeOutcome::Applied);
    assert_eq!(ticked(&mut batch), ["Broken"]);
    while search_next(&mut batch) {}
    batch.finish_searches();
    assert_eq!(ticked(&mut batch), ["Broken", "Picture"]);
}

#[test]
fn applied_rows_follow_the_filters_and_keep_their_tick() {
    let (_root, library) = library();
    let mut batch = searched(&library);
    batch.set_filters(RowFilters {
        already_set: false,
        ..ALL
    });
    let planned = batch.changes_to_apply();
    make(&mut batch, &planned);

    assert_eq!(shown(&mut batch), ["Empty"]);
    batch.set_filters(ALL);
    batch.include_shortcuts(false);
    assert!(
        ticked(&mut batch).is_empty(),
        "an applied row isn't ticked again"
    );
}

#[test]
fn icon_picked_while_another_is_set_still_has_to_be_applied() {
    let (root, library) = library();
    let outside = write_picture(root.path(), "outside.png", 32, 32);
    let mut batch = searched(&library);
    let planned = batch.changes_to_apply();
    add(&mut batch, "App", &outside);
    make(&mut batch, &planned);

    assert_eq!(ticked(&mut batch), ["App"]);
    assert!(batch.has_unapplied_changes());
    assert!(row(&mut batch, "App").outcome.is_none());
}

#[test]
fn only_confirmed_rows_lose_their_icon() {
    let (_root, library) = library();
    let mut batch = searched(&library);
    let (broken, set) = (row(&mut batch, "Broken").id, row(&mut batch, "Set").id);
    batch.tick(set, true);
    assert_eq!(view(&mut batch).remove_count, 2);

    // Broken was ticked by a search after the question was asked.
    let planned = batch.changes_to_remove(&[set]);
    assert_eq!(planned.len(), 1);
    make(&mut batch, &planned);
    assert!(!library.join(r"Set\folder-icon.ico").exists());
    let removed = row(&mut batch, "Set");
    assert!(removed.outcome.unwrap().is_removal && !removed.is_ticked);
    batch.tick(broken, false);
    assert!(
        batch.changes_to_remove(&[broken]).is_empty(),
        "no longer ticked"
    );
}

#[test]
fn refused_row_stays_ticked() {
    let (_root, library) = library();
    let mut batch = searched(&library);
    let planned = batch.changes_to_apply();
    batch.finish_change(
        &planned[0],
        &ChangeOutcome::Refused,
        FolderIconState::NO_ICON,
    );
    batch.finish_changes();

    let refused = row(&mut batch, "App");
    assert!(refused.is_ticked);
    assert_eq!(refused.outcome.unwrap().outcome, ChangeOutcome::Refused);
}

#[test]
fn hiding_shortcuts_ticks_and_predicts_again() {
    let (root, library) = library();
    let app = copy_icon_exe(root.path(), r"Elsewhere\Other.exe");
    let folder = create_folder(&library, "Links");
    create_shortcut(&folder, "Links.lnk", &app, None);
    let mut batch = searched(&library);
    assert!(row(&mut batch, "Links").is_ticked);

    batch.set_filters(RowFilters {
        no_match: false,
        ..ALL
    });
    batch.include_shortcuts(false);
    assert!(!shown(&mut batch).contains(&"Links".to_owned()));
    batch.set_filters(ALL);
    let hidden = row(&mut batch, "Links");
    assert!(!hidden.is_ticked && !hidden.can_tick && hidden.new_icon.is_none());
    batch.include_shortcuts(true);
    assert!(row(&mut batch, "Links").is_ticked);
    // Unticked by hand, it stays so.
    let links = row(&mut batch, "Links").id;
    batch.tick(links, false);
    batch.include_shortcuts(false);
    batch.include_shortcuts(true);
    assert!(!row(&mut batch, "Links").is_ticked);
}

#[test]
fn several_libraries_share_a_list() {
    let (root, library) = library();
    let other = create_folder(root.path(), "Other");
    copy_icon_exe(&other, r"App\App.exe");
    create_shortcut(&other, "Linked.lnk", &library.join("App"), None);
    let mut batch = opened(&[&library, &other]);
    while search_next(&mut batch) {}

    let rows = view(&mut batch).rows;
    let places: Vec<_> = rows
        .iter()
        .map(|row| (row.library, row.name.as_str()))
        .collect();
    assert_eq!(places[5..], [(1, "App"), (1, "Linked")]);
    assert!(rows[6].is_shortcut && rows[6].folder == library.join("App"));
}

#[test]
fn link_into_a_version_folder_is_marked() {
    let root = tempfile::tempdir().unwrap();
    copy_icon_exe(root.path(), r"Updater\app-1.2.3\updater.exe");
    let mut batch = searched(root.path());

    assert!(!row(&mut batch, "Updater").breaks_at_update);
    assert!(batch.view(IconTarget::Link).rows[0].breaks_at_update);
    assert!(!row(&mut batch, "Updater").breaks_at_update);
}

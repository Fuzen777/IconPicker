//! Draws, extracts, searches and keeps data with this crate, for the comparison in `README.md`. The current app's side is
//! `comparison/current-app`; both take the same arguments and write the same files.

use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

use icon_picker_core::applying::{
    ApplyJob, IconChange, IconTarget, apply_changes, apply_changes_elevated,
};
use icon_picker_core::batch::Batch;
use icon_picker_core::builder::{
    BuiltIcon, BuiltInIconStyle, BuiltInLibrary, GlyphSource, IconShape, IconStyle, MyIconsStore,
    build_icon, compose_icon, shows_own_folder_icon,
};
use icon_picker_core::folders::{FolderIconKind, FolderIconState};
use icon_picker_core::icons::{
    ICON_SIZES, IconSource, IconSourceKind, SvgColors, SvgFile, SvgRendering, analyze_colors,
    count_icons, create_icon_file, extract_icon_file, render_svg,
};
use icon_picker_core::patching::{
    ExeIconOperation, ExeIconOutcome, PatchedAppStore, patch_exe, reapply_icon, restore_exe,
};
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::search::{
    BatchRow, FolderMode, IconCandidate, deep_rows, detect_mode, direct_rows, find_candidates,
};
use icon_picker_core::storage::{AppTheme, RecentIconStore, SettingsStore, move_data};
use sha2::{Digest, Sha256};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["svg", list, size, output] => draw_svgs(list, size.parse()?, output),
        ["modules", list, output] => hash_icons(list, output),
        ["folders", list, output] => search_folders(list, output),
        ["rows", list, output] => describe_rows(list, output),
        ["icons", list, output] => create_icons(list, output),
        ["recipes", list, output] => draw_recipes(list, output),
        ["data", folder, output] => describe_data(Path::new(folder), output),
        ["move", from, to] => Ok(move_data(Path::new(from), Path::new(to))?),
        ["change", folder, zip, exe] => change_data(Path::new(folder), zip, Path::new(exe)),
        ["exe", "patch", folder, exe, icon, keeps_copy] => {
            let store = PatchedAppStore::new(Path::new(folder));
            let icon = fs::read(icon)?;
            let outcome = patch_exe(&store, Path::new(exe), &icon, keeps_copy == "copy", refuse);
            println!("{outcome:?}");
            Ok(())
        }
        ["exe", change @ ("restore" | "reapply"), folder, exe] => {
            let store = PatchedAppStore::new(Path::new(folder));
            let app = store.find(Path::new(exe)).ok_or("Not patched.")?;
            let outcome = if change == "restore" {
                restore_exe(&store, &app, refuse)
            } else {
                reapply_icon(&store, &app, refuse)
            };
            println!("{outcome:?}");
            Ok(())
        }
        ["apply", folder, target, source] => {
            let job = folder_job(target, Some(source), &[folder])?;
            println!("{:?}", apply_changes(&job, &TaskProgress::default()));
            Ok(())
        }
        ["remove", folder] => {
            let job = folder_job("copy", None, &[folder])?;
            println!("{:?}", apply_changes(&job, &TaskProgress::default()));
            Ok(())
        }
        ["elevate", program, jobs_folder, source, ref folders @ ..] => {
            let job = folder_job("copy", Some(source), folders)?;
            println!("{:?}", apply_changes(&job, &TaskProgress::default()));
            let outcomes = apply_changes_elevated(Path::new(program), Path::new(jobs_folder), &job)?;
            println!("{outcomes:?}");
            Ok(())
        }
        _ => Err("Usage: svg <list> <size> <output> | modules <list> <output> | folders <list> <output> | rows <list> <output> | icons <list> <output> | recipes <list> <output> | data <folder> <output> | change <folder> <zip> <exe> | move <folder> <new folder> | exe patch <data folder> <exe> <ico> <copy or icon> | exe <restore or reapply> <data folder> <exe> | apply <folder> <copy or link> <file> | remove <folder> | elevate <app> <jobs folder> <file> <folder>...".into()),
    }
}

fn refuse(_: &ExeIconOperation) -> ExeIconOutcome {
    ExeIconOutcome::Refused
}

/// Gives every folder a file's icon, or removes their icons without one.
fn folder_job(
    target: &str,
    source: Option<&str>,
    folders: &[&str],
) -> Result<ApplyJob, Box<dyn Error>> {
    let source = source.map(|path| {
        let kind = IconSourceKind::of_file(Path::new(path)).ok_or("That file has no icon.")?;
        Ok::<_, Box<dyn Error>>(IconSource::new(path.into(), kind))
    });
    let source = source.transpose()?;
    let changes = folders.iter().map(|folder| match &source {
        Some(source) => IconChange::SetFolderIcon {
            folder: folder.into(),
            source: source.clone(),
            shortcut: None,
        },
        None => IconChange::RemoveFolderIcon {
            folder: folder.into(),
            shortcut: None,
        },
    });
    Ok(ApplyJob {
        target: match target {
            "link" => IconTarget::Link,
            _ => IconTarget::Copy,
        },
        changes: changes.collect(),
    })
}

fn draw_svgs(list: &str, size: u32, output: &str) -> Result<(), Box<dyn Error>> {
    let mut pixel_file = BufWriter::new(File::create(format!("{output}.rgba"))?);
    let mut result_file = BufWriter::new(File::create(format!("{output}.tsv"))?);
    let nothing = vec![0; (size * size * 4) as usize];
    for path in fs::read_to_string(list)?.lines() {
        let start = Instant::now();
        let svg = SvgFile::load(Path::new(path));
        let rendering = svg.as_ref().map(|svg| render_svg(svg, size));
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let colors = svg.as_ref().map_or(SvgColors::Unreadable, analyze_colors);
        let status = match &rendering {
            None => "Refused",
            Some(SvgRendering::Drawn(_)) => "Drawn",
            Some(SvgRendering::Empty) => "Empty",
            Some(SvgRendering::Unreadable) => "Unreadable",
        };
        pixel_file.write_all(match &rendering {
            Some(SvgRendering::Drawn(pixmap)) => pixmap.data(),
            _ => &nothing,
        })?;
        writeln!(result_file, "{status}\t{colors:?}\t{elapsed:.3}")?;
    }
    Ok(())
}

fn hash_icons(list: &str, output: &str) -> Result<(), Box<dyn Error>> {
    let mut hash_file = BufWriter::new(File::create(output)?);
    for path in fs::read_to_string(list)?.lines() {
        let count = count_icons(Path::new(path));
        writeln!(hash_file, "{path}\t{count}")?;
        for index in 0..count {
            match extract_icon_file(Path::new(path), i32::try_from(index)?) {
                Some(icon) => writeln!(hash_file, "{:x}", Sha256::digest(&icon))?,
                None => writeln!(hash_file, "none")?,
            }
        }
    }
    Ok(())
}

/// Writes each folder's mode, rows and ranked candidates to `<output>.txt`, and how long each took to `<output>.tsv`. A
/// folder after `deep:` gets the deep search.
fn search_folders(list: &str, output: &str) -> Result<(), Box<dyn Error>> {
    let mut found_file = BufWriter::new(File::create(format!("{output}.txt"))?);
    let mut time_file = BufWriter::new(File::create(format!("{output}.tsv"))?);
    let progress = TaskProgress::default();
    for line in fs::read_to_string(list)?.lines() {
        let deep_folder = line.strip_prefix("deep:");
        let folder = Path::new(deep_folder.unwrap_or(line));
        let start = Instant::now();
        let mode = detect_mode(folder);
        let mode_time = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let is_deep = deep_folder.is_some() || mode == FolderMode::Batch { is_deep: true };
        let rows = if is_deep {
            deep_rows(folder, &progress)?
        } else if mode == FolderMode::Single {
            vec![BatchRow {
                folder: folder.to_path_buf(),
                search_names: folder
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .into_iter()
                    .collect(),
                shortcut: None,
            }]
        } else {
            direct_rows(folder)
        };
        let row_time = start.elapsed().as_secs_f64() * 1000.0;
        let mode = match mode {
            FolderMode::Single => "Single",
            FolderMode::Batch { is_deep: true } => "Batch deep",
            FolderMode::Batch { is_deep: false } => "Batch",
        };
        writeln!(found_file, "# {line}\t{mode}")?;
        let start = Instant::now();
        let mut found = Vec::new();
        for row in &rows {
            found.push(find_candidates(&row.folder, &row.search_names, &progress)?);
        }
        let search_time = start.elapsed().as_secs_f64() * 1000.0;
        for (row, candidates) in rows.iter().zip(&found) {
            let names = row.search_names.join("|");
            let shortcut = row.shortcut.as_deref().unwrap_or(Path::new("")).display();
            writeln!(
                found_file,
                "## {}\t{}\t{names}\t{shortcut}",
                row.name(),
                row.folder.display()
            )?;
            for candidate in candidates {
                write_candidate(&mut found_file, candidate)?;
            }
        }
        writeln!(
            time_file,
            "{line}\t{}\t{mode_time:.1}\t{row_time:.1}\t{search_time:.1}",
            rows.len()
        )?;
    }
    Ok(())
}

/// Writes how Batch starts each row of the listed folders: the folder's own icon, whether it needs one, the icon predicted, the
/// tick, and whether a link to that icon would break. A folder after `deep:` gets the deep search.
fn describe_rows(list: &str, output: &str) -> Result<(), Box<dyn Error>> {
    let mut file = BufWriter::new(File::create(output)?);
    let progress = TaskProgress::default();
    for line in fs::read_to_string(list)?.lines() {
        let deep_folder = line.strip_prefix("deep:");
        let folder = Path::new(deep_folder.unwrap_or(line));
        let rows = match deep_folder {
            Some(_) => deep_rows(folder, &progress)?,
            None => direct_rows(folder),
        };
        let mut batch = Batch::default();
        batch.set_rows(vec![(folder.to_path_buf(), rows)], true);
        while let Some(search) = batch.start_next_search() {
            let row = &search.row;
            let state = match &row.shortcut {
                Some(shortcut) => FolderIconState::read_through_shortcut(&row.folder, shortcut),
                None => FolderIconState::read(&row.folder),
            };
            batch.set_icon(search.id, state.unwrap_or(FolderIconState::NO_ICON));
            let found = find_candidates(&row.folder, &row.search_names, &search.progress);
            batch.finish_search(search.id, found);
        }
        batch.finish_searches();
        writeln!(file, "# {line}")?;
        for row in batch.view(IconTarget::Link).rows {
            let kind = row
                .icon
                .map_or(FolderIconKind::None, |icon| icon.state.kind);
            writeln!(
                file,
                "{}\t{}\t{kind:?}\t{}\t{}\t{}\t{}",
                row.name,
                row.folder.display(),
                !row.has_working_icon,
                row.new_icon.map_or(String::new(), |icon| icon.origin),
                row.is_ticked,
                row.breaks_at_update,
            )?;
        }
    }
    Ok(())
}

fn write_candidate(file: &mut impl Write, candidate: &IconCandidate) -> std::io::Result<()> {
    let source = &candidate.source;
    let shortcut = candidate.shortcut.as_deref().unwrap_or(Path::new(""));
    writeln!(
        file,
        "{:?}\t{}#{}\t{}\t{}\t{}\t{}x{}\t{}\t{}",
        source.kind,
        source.path.display(),
        source.icon_index,
        candidate.relative_path.display(),
        candidate.depth,
        candidate.file_size,
        candidate.width,
        candidate.height,
        candidate.product_name.as_deref().unwrap_or(""),
        shortcut.display(),
    )
}

/// Writes the .ico each listed picture, .ico or executable gives a folder to `<output>/<line number>.ico`.
fn create_icons(list: &str, output: &str) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(output)?;
    for (index, path) in fs::read_to_string(list)?.lines().enumerate() {
        let path = Path::new(path);
        let kind =
            IconSourceKind::of_file(path).ok_or("The list holds a file that has no icon.")?;
        if let Ok(icon) = create_icon_file(&IconSource::new(path.to_path_buf(), kind)) {
            fs::write(Path::new(output).join(format!("{index}.ico")), icon)?;
        }
    }
    Ok(())
}

/// Draws each line's style (as in `recipe.json`) on its file, at every icon size, one after the other in `<output>.rgba`.
/// `<output>.tsv` holds how long each line took, or that its glyph can't be drawn.
fn draw_recipes(list: &str, output: &str) -> Result<(), Box<dyn Error>> {
    let mut pixel_file = BufWriter::new(File::create(format!("{output}.rgba"))?);
    let mut result_file = BufWriter::new(File::create(format!("{output}.tsv"))?);
    for line in fs::read_to_string(list)?.lines() {
        let (path, style) = line.split_once('\t').ok_or("A line has no style.")?;
        let path = Path::new(path);
        let kind = IconSourceKind::of_file(path).ok_or("A file has no icon.")?;
        let style: IconStyle = serde_json::from_str(style)?;
        let source = GlyphSource::from_file(&IconSource::new(path.to_path_buf(), kind))
            .ok_or("A file can't be read.")?;
        let start = Instant::now();
        let icons = ICON_SIZES.map(|size| compose_icon(&source.glyph, &style, size, None));
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let mut status = "Drawn";
        for (icon, size) in icons.iter().zip(ICON_SIZES) {
            match icon {
                Some(icon) => pixel_file.write_all(icon.data())?,
                None => {
                    status = "None";
                    pixel_file.write_all(&vec![0; (size * size * 4) as usize])?;
                }
            }
        }
        writeln!(result_file, "{status}\t{elapsed:.3}")?;
    }
    Ok(())
}

/// Writes everything a data folder holds, as JSON lines.
fn describe_data(folder: &Path, output: &str) -> Result<(), Box<dyn Error>> {
    let mut file = BufWriter::new(File::create(output)?);
    let hash = |path: &Path| fs::read(path).map(|bytes| format!("{:x}", Sha256::digest(bytes)));
    let settings = SettingsStore::load(folder)?;
    writeln!(file, "{}", serde_json::to_string(settings.current())?)?;
    let (icons, skipped) = MyIconsStore::new(folder).list();
    writeln!(file, "{}", skipped.len())?;
    for icon in icons {
        let source = icon
            .load_glyph_source()
            .ok_or("A saved icon has no source.")?;
        let facts = (
            icon.id.as_str(),
            &icon.recipe,
            hash(&icon.icon_path())?,
            hash(&icon.preview_path())?,
            hash(&icon.source_path())?,
            source.glyph.can_recolor(),
            shows_own_folder_icon(&icon.folder),
        );
        writeln!(file, "{}", serde_json::to_string(&facts)?)?;
    }
    let recent_icons = RecentIconStore::new(folder);
    for icon in recent_icons.list() {
        let facts = (&icon, hash(&recent_icons.icon_path(&icon.id))?);
        writeln!(file, "{}", serde_json::to_string(&facts)?)?;
    }
    let patched_apps = PatchedAppStore::new(folder);
    for app in patched_apps.list() {
        let facts = (
            &app,
            format!("{:?}", app.state()),
            hash(&patched_apps.backup_path(&app))?,
            hash(&patched_apps.original_icon_path(&app))?,
            hash(&patched_apps.icon_path(&app))?,
            hash(&patched_apps.full_copy_path(&app)).unwrap_or_default(),
        );
        writeln!(file, "{}", serde_json::to_string(&facts)?)?;
    }
    Ok(())
}

/// Changes a data folder in every way the app does: settings, saved, recent and patched icons.
fn change_data(folder: &Path, zip: &str, exe: &Path) -> Result<(), Box<dyn Error>> {
    let mut settings = SettingsStore::load(folder)?;
    settings.update(|settings| {
        settings.theme = AppTheme::Dark;
        settings.my_icons_list_width += 60.5;
        settings.recent_colors.insert(0, "#12AB34".to_owned());
    })?;
    settings.add_library(&folder.join(r"Büch er\"))?;

    let style = IconStyle {
        icon_color: Some("#12AB34".to_owned()),
        shape: IconShape::Circle,
        fill_shape: true,
        fill_zoom: 1.5,
        fill_offset_x: 0.125,
        outline_thickness: 0.05,
        ..IconStyle::default()
    };
    let library = BuiltInLibrary::new(fs::read(zip)?);
    let folder_icon = library.find("folder").ok_or("The set has no folder.")?;
    let filled = BuiltInIconStyle::Filled;
    let svg = library.read_svg(&folder_icon.id, filled).ok_or("No SVG.")?;
    let source = GlyphSource::from_built_in(folder_icon, filled, &svg).ok_or("No glyph.")?;
    let build = |source: &GlyphSource| -> Result<BuiltIcon, Box<dyn Error>> {
        let icon = build_icon(&source.glyph, &style, None, &TaskProgress::default())?;
        Ok(icon.ok_or("The glyph can't be drawn.")?)
    };
    let mut icons = MyIconsStore::new(folder);
    if let Some(first) = icons.list().0.into_iter().next() {
        let own_source = first.load_glyph_source().ok_or("No source.")?;
        icons.update(
            &first,
            &own_source,
            &style,
            "Mis à jour",
            &build(&own_source)?,
        )?;
    }
    let built = build(&source)?;
    let saved = icons.save(&source, &style, "Saved", &built)?;
    let copy = icons.duplicate(&saved, "Copy")?;
    icons.rename(&copy, "Renamed")?;
    icons.mark_used(&saved)?;

    let source_path = saved.icon_path();
    RecentIconStore::new(folder).add(&built.icon_file, "Récent", Some(&source_path))?;

    let patched_apps = PatchedAppStore::new(folder);
    let outcome = patch_exe(&patched_apps, exe, &built.icon_file, true, refuse);
    if outcome != ExeIconOutcome::Applied {
        return Err(format!("{outcome:?}").into());
    }
    Ok(())
}

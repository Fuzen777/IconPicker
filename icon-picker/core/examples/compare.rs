//! Draws, extracts and searches with this crate, for the comparison in `README.md`. The current app's side is
//! `comparison/current-app`; both take the same arguments and write the same files.

use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

use icon_picker_core::icons::{
    IconSource, IconSourceKind, SvgColors, SvgFile, SvgRendering, analyze_colors, count_icons,
    create_icon_file, extract_icon_file, render_svg,
};
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::search::{
    BatchRow, FolderMode, IconCandidate, deep_rows, detect_mode, direct_rows, find_candidates,
};
use sha2::{Digest, Sha256};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["svg", list, size, output] => draw_svgs(list, size.parse()?, output),
        ["modules", list, output] => hash_icons(list, output),
        ["folders", list, output] => search_folders(list, output),
        ["icons", list, output] => create_icons(list, output),
        _ => Err("Usage: svg <list> <size> <output> | modules <list> <output> | folders <list> <output> | icons <list> <output>".into()),
    }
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

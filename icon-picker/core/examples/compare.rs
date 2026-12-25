//! Draws and extracts with this crate, for the comparison in `README.md`. The current app's side is
//! `comparison/current-app`; both take the same arguments and write the same files.

use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

use icon_picker_core::icons::{
    SvgColors, SvgFile, SvgRendering, analyze_colors, count_icons, extract_icon_file, render_svg,
};
use sha2::{Digest, Sha256};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["svg", list, size, output] => draw_svgs(list, size.parse()?, output),
        ["modules", list, output] => hash_icons(list, output),
        _ => Err("Usage: svg <list> <size> <output> | modules <list> <output>".into()),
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

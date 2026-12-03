//! `harness map`: vector map sources (`maps-src/*.map.json`) → `content/maps/*.json`.
//!
//! read → `map_source::compile` (every check, the simulation's validator included) →
//! write, or compare with the file on disk (`--check`). Warnings are printed and don't stop
//! a build; with any error nothing is written for that file.

mod describe;
mod new;
mod preview;
mod schema;

use std::path::{Path, PathBuf};

use clap::Subcommand;
use map_source::source::MapSource;
use map_source::style::MapStyle;
use sim::map::{DestructibleDef, Map, MapDef};

/// The source file suffix; `river-town.map.json` builds `content/maps/river-town.json`.
const SUFFIX: &str = ".map.json";

#[derive(Subcommand)]
pub enum MapCommand {
    /// Build map sources into content/maps/<name>.json.
    Build {
        /// A .map.json file, or a directory: every .map.json directly inside it.
        #[arg(default_value = "maps-src")]
        path: PathBuf,
        /// Where to write the map (a single file only). Default: content/maps/<name>.json.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Don't write; fail if the file on disk differs from a fresh build.
        #[arg(long)]
        check: bool,
        /// The map style: kinds, widths, defaults.
        #[arg(long, default_value = "content/map-style.json")]
        style: PathBuf,
    },
    /// Print every problem with a map source; fail if there's an error.
    Check {
        /// A .map.json file.
        path: PathBuf,
        #[arg(long, default_value = "content/map-style.json")]
        style: PathBuf,
    },
    /// Draw a map source as a picture: as the game shows it, as the simulation sees it, or
    /// with its sectors and points.
    Preview(preview::PreviewArgs),
    /// Write a new map source that already builds: one sector, an entry, a rally point.
    New(new::NewArgs),
    /// Describe a map source in words: features, sector terrain and borders, roads, water
    /// crossings, walking distances from each entry.
    Describe(describe::DescribeArgs),
    /// Grow or crop a map source at its edges (meters, whole cells; negative crops), moving
    /// every feature with the map. Writes the file in place and lists what was cut or removed.
    Resize {
        /// A .map.json file.
        path: PathBuf,
        #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
        left: f64,
        #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
        top: f64,
        #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
        right: f64,
        #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
        bottom: f64,
    },
    /// Write the source format's JSON Schema (also written by `build` on a directory).
    Schema {
        #[arg(long, default_value = "maps-src/map.schema.json")]
        out: PathBuf,
        /// Don't write; fail if the file differs.
        #[arg(long)]
        check: bool,
    },
}

/// Runs a `map` subcommand. Returns whether it succeeded.
pub fn run(command: &MapCommand) -> bool {
    match command {
        MapCommand::Build {
            path,
            out,
            check,
            style,
        } => build(path, out.as_deref(), *check, style),
        MapCommand::Check { path, style } => check(path, style),
        MapCommand::Preview(args) => preview::run(args),
        MapCommand::New(args) => new::run(args),
        MapCommand::Describe(args) => describe::run(args),
        MapCommand::Schema { out, check } => schema::write(out, *check),
        MapCommand::Resize {
            path,
            left,
            top,
            right,
            bottom,
        } => resize(
            path,
            map_source::edit::Edges {
                left: *left,
                top: *top,
                right: *right,
                bottom: *bottom,
            },
        ),
    }
}

fn build(input: &Path, out: Option<&Path>, check: bool, style: &Path) -> bool {
    let Some(style) = load_style(style) else {
        return false;
    };
    let files = match source_files(input) {
        Ok(files) => files,
        Err(e) => {
            eprintln!("{}: {e}", display(input));
            return false;
        }
    };
    if out.is_some() && files.len() != 1 {
        eprintln!("--out needs a single {SUFFIX} file, not a directory");
        return false;
    }
    // A directory of sources also holds their schema; checked, nothing may be built from a
    // source that's gone (a map renamed or deleted).
    let mut ok = !input.is_dir() || schema::write(&input.join(schema::FILE), check);
    if input.is_dir() && check && out.is_none() {
        ok &= no_orphans(input, Path::new("content/maps"));
    }
    for file in files {
        let target = out.map_or_else(
            || PathBuf::from("content/maps").join(format!("{}.json", stem(&file))),
            Path::to_path_buf,
        );
        ok &= build_one(&file, &target, check, &style);
    }
    ok
}

/// Builds one source into `target` (the map) and, beside it, `<name>.drawing.json` (its
/// look) and `<name>.svg` (its picture).
fn build_one(file: &Path, target: &Path, check: bool, style: &MapStyle) -> bool {
    let Some((_, compiled)) = compile(file, style) else {
        return false;
    };
    if !compiled.problems.is_empty() {
        eprint!("{}", map_source::report(&display(file), &compiled.problems));
    }
    if compiled.errors() > 0 {
        return false;
    }
    let outputs = [
        (target.to_path_buf(), map_source::to_json(&compiled.def)),
        (
            sibling(target, "drawing.json"),
            map_source::drawing_json(&compiled.drawing),
        ),
        (
            sibling(target, "svg"),
            map_source::svg::map_svg(&compiled.drawing),
        ),
    ];
    let name = stem(file);
    if check {
        let outdated: Vec<String> = outputs
            .iter()
            .filter(|(path, text)| std::fs::read(path).unwrap_or_default() != text.as_bytes())
            .map(|(path, _)| display(path))
            .collect();
        if !outdated.is_empty() {
            eprintln!(
                "{} out of date; run npm run build:maps",
                outdated.join(", ")
            );
            return false;
        }
        println!("{name}: up to date");
        return true;
    }
    for (path, text) in &outputs {
        if let Err(e) = std::fs::write(path, text) {
            eprintln!("{}: {e}", display(path));
            return false;
        }
    }
    println!("{name}: {}", summary(&compiled.def));
    true
}

/// Fails, naming them, if `built` holds maps whose source isn't in `sources`.
fn no_orphans(sources: &Path, built: &Path) -> bool {
    let orphans = orphans(sources, built);
    for name in &orphans {
        eprintln!(
            "{}/{name}.json has no source {}/{name}{SUFFIX}; remove content/maps/{name}.* or restore the source",
            display(built),
            display(sources)
        );
    }
    orphans.is_empty()
}

/// The names of the maps built into `built` (`<name>.json`, `.drawing.json` or `.svg`)
/// whose source isn't in `sources`, sorted.
fn orphans(sources: &Path, built: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(built) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            [".drawing.json", ".json", ".svg"]
                .iter()
                .find_map(|ext| file.strip_suffix(ext).map(str::to_owned))
        })
        .filter(|name| !sources.join(format!("{name}{SUFFIX}")).exists())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// `content/maps/x.svg` beside `content/maps/x.json`.
fn sibling(target: &Path, extension: &str) -> PathBuf {
    let stem = target
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    target.with_file_name(format!("{stem}.{extension}"))
}

fn resize(file: &Path, edges: map_source::edit::Edges) -> bool {
    let name = display(file);
    let source = std::fs::read_to_string(file)
        .map_err(|e| format!("can't read the file: {e}"))
        .and_then(|text| map_source::parse(&text).map_err(|p| p.to_string()));
    let resized = source.and_then(|s| map_source::edit::resize(&s, edges));
    let (source, report) = match resized {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{name}: {e}");
            return false;
        }
    };
    if let Err(e) = std::fs::write(file, map_source::source_json(&source)) {
        eprintln!("{name}: {e}");
        return false;
    }
    println!(
        "{name}: now {} × {} m",
        source.size.width, source.size.height
    );
    for r in &report.clipped {
        println!("  cut at the edge: {r}");
    }
    for r in &report.removed {
        println!("  removed: {r}");
    }
    println!(
        "its missions didn't move (the editor moves them); check them: harness mission check --all"
    );
    true
}

fn check(file: &Path, style: &Path) -> bool {
    let Some(style) = load_style(style) else {
        return false;
    };
    let Some((_, compiled)) = compile(file, &style) else {
        return false;
    };
    print!("{}", map_source::report(&display(file), &compiled.problems));
    compiled.errors() == 0
}

/// Reads and compiles a source, printing why when it can't be.
fn compile(file: &Path, style: &MapStyle) -> Option<(MapSource, map_source::Compiled)> {
    let name = display(file);
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("{name}: can't read the file: {e}");
            return None;
        }
    };
    let compiled = map_source::parse(&text)
        .map_err(|p| vec![p])
        .and_then(|source| map_source::compile(&source, style).map(|c| (source, c)));
    match compiled {
        Ok(compiled) => Some(compiled),
        Err(problems) => {
            eprint!("{}", map_source::report(&name, &problems));
            None
        }
    }
}

/// The style, with the movement classes from `movement.json` beside it (for the lint's
/// vehicle check; left out when there's none).
fn load_style(path: &Path) -> Option<MapStyle> {
    let style = std::fs::read_to_string(path)
        .map_err(|e| format!("can't read the file: {e}"))
        .and_then(|text| map_source::parse_style(&text));
    let style = style
        .map_err(|e| eprintln!("{}: {e}", display(path)))
        .ok()?;
    let movement = path.with_file_name("movement.json");
    match std::fs::read_to_string(&movement) {
        Ok(text) => style
            .with_movement(&text)
            .map_err(|e| eprintln!("{}: {e}", display(&movement)))
            .ok(),
        Err(_) => Some(style),
    }
}

/// `320 × 200 cells (640 × 400 m), 8 sectors, 12 borders, 3 bridges, 9 buildings, 3 entries`
/// for a valid map.
fn summary(def: &MapDef) -> String {
    let map = Map::load(def).expect("only valid maps are summarized");
    let bounds = map.bounds();
    let bridges = def
        .destructibles
        .iter()
        .filter(|d| matches!(d, DestructibleDef::Bridge { .. }))
        .count();
    format!(
        "{} × {} cells ({} × {} m), {} sectors, {} borders, {bridges} bridges, {} buildings, {} entries",
        def.width,
        def.height,
        bounds.width,
        bounds.height,
        map.sectors.len(),
        map.sectors.borders().len(),
        def.destructibles.len() - bridges,
        def.entries.len()
    )
}

/// `river-town` for `maps-src/river-town.map.json`.
fn stem(file: &Path) -> String {
    let name = file
        .file_name()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    name.strip_suffix(SUFFIX).unwrap_or(&name).to_owned()
}

/// A path with forward slashes, so messages look the same on every OS.
fn display(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// `input` itself, or the source files directly inside it, sorted by name.
fn source_files(input: &Path) -> std::io::Result<Vec<PathBuf>> {
    if !input.is_dir() {
        return Ok(vec![input.to_path_buf()]);
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(input)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(SUFFIX))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(std::io::Error::other(format!(
            "no {SUFFIX} files in this directory"
        )));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../map-source/tests/maps")
            .join(name)
    }

    fn style() -> MapStyle {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/map-style.json");
        load_style(&path).unwrap()
    }

    #[test]
    fn the_stem_drops_the_whole_suffix() {
        assert_eq!(
            stem(Path::new("maps-src/river-town.map.json")),
            "river-town"
        );
    }

    #[test]
    fn building_writes_the_map_and_check_finds_it_up_to_date() {
        let dir = std::env::temp_dir().join(format!("zeroline-maps-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("small.json");
        let style = style();
        assert!(build_one(
            &fixture("small.map.json"),
            &target,
            false,
            &style
        ));
        let written = std::fs::read_to_string(&target).unwrap();
        let golden = std::fs::read_to_string(fixture("small.json")).unwrap();
        assert_eq!(written, golden);
        let drawing = std::fs::read_to_string(dir.join("small.drawing.json")).unwrap();
        assert!(
            drawing.starts_with(r#"{"width":80.0,"height":48.0,"#),
            "{drawing}"
        );
        let svg = std::fs::read_to_string(dir.join("small.svg")).unwrap();
        assert!(svg.starts_with("<svg") && svg.contains("Main road".to_uppercase().as_str()));
        assert!(build_one(&fixture("small.map.json"), &target, true, &style));
        std::fs::write(&target, "{}").unwrap();
        assert!(!build_one(
            &fixture("small.map.json"),
            &target,
            true,
            &style
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_source_with_errors_writes_nothing() {
        let target =
            std::env::temp_dir().join(format!("zeroline-broken-{}.json", std::process::id()));
        assert!(!build_one(
            &fixture("broken.map.json"),
            &target,
            false,
            &style()
        ));
        assert!(!target.exists());
    }

    #[test]
    fn built_maps_without_a_source_are_found() {
        let dir = std::env::temp_dir().join(format!("zeroline-orphans-{}", std::process::id()));
        let (sources, built) = (dir.join("src"), dir.join("maps"));
        std::fs::create_dir_all(&sources).unwrap();
        std::fs::create_dir_all(&built).unwrap();
        std::fs::write(sources.join("kept.map.json"), "{}").unwrap();
        for file in [
            "kept.json",
            "kept.svg",
            "gone.json",
            "gone.drawing.json",
            "gone.svg",
        ] {
            std::fs::write(built.join(file), "x").unwrap();
        }
        assert_eq!(orphans(&sources, &built), ["gone"]);
        assert!(!no_orphans(&sources, &built));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_summary_names_what_the_map_has() {
        let (_, c) = compile(&fixture("small.map.json"), &style()).unwrap();
        assert_eq!(
            summary(&c.def),
            "40 × 24 cells (80 × 48 m), 2 sectors, 1 borders, 1 bridges, 2 buildings, 1 entries"
        );
    }
}

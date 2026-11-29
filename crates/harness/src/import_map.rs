//! `harness import-map`: Tiled maps (`.tmj`) → `content/maps/*.json`.
//!
//! read → convert (Tiled-level checks) → `sim::map::validate` (everything else) → write,
//! or compare with the file on disk (`--check`). Every problem is reported in one run,
//! located in Tiled terms, and nothing is written if there is any.

mod convert;
mod raster;
mod report;
#[cfg(test)]
mod tests;
mod tiled;

use std::path::{Path, PathBuf};

use sim::map::{Map, MapDef, MapSubject};

use crate::import_map::report::ImportProblem;

pub use report::format as format_report;

/// A map that imported cleanly.
pub struct Imported {
    /// The file contents to write: pretty JSON with a trailing newline.
    pub json: String,
    /// `320 × 200 cells (640 × 400 m), 8 sectors, 12 borders, 3 bridges, 9 buildings, 3 entries`
    pub summary: String,
}

/// Imports a `.tmj` file. Its tileset is read relative to the file.
pub fn import_file(path: &Path) -> Result<Imported, Vec<ImportProblem>> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        vec![ImportProblem::at(
            report::Place::Map,
            format!("can't read the file: {e}"),
        )]
    })?;
    import_json(&text, path.parent().unwrap_or(Path::new(".")))
}

/// Imports a Tiled map from its JSON text; `dir` is where its tileset path starts from.
pub fn import_json(text: &str, dir: &Path) -> Result<Imported, Vec<ImportProblem>> {
    let map: tiled::TiledMap = serde_json::from_str(text).map_err(|e| {
        vec![ImportProblem::at(
            report::Place::Map,
            format!("isn't a Tiled JSON map ({e}); save it as .tmj"),
        )]
    })?;
    let load_tileset = |source: &str| -> Result<tiled::Tileset, String> {
        let text = std::fs::read_to_string(dir.join(source)).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    };
    import_tiled(&map, &load_tileset)
}

/// Converts and validates a parsed Tiled map. `load_tileset` reads the tileset it names.
fn import_tiled(
    map: &tiled::TiledMap,
    load_tileset: &dyn Fn(&str) -> Result<tiled::Tileset, String>,
) -> Result<Imported, Vec<ImportProblem>> {
    let conversion = convert::convert(map, load_tileset);
    let mut problems = conversion.problems;
    if let Some(def) = &conversion.def
        && let Err(found) = sim::map::validate(def)
    {
        problems.extend(
            found
                .iter()
                .filter(|p| relevant(&p.subject, &p.problem, conversion.sectors_ok))
                .map(|p| conversion.index.locate(p)),
        );
    }
    match conversion.def {
        Some(def) if problems.is_empty() => Ok(finish(&def)),
        _ => {
            if problems.is_empty() {
                problems.push(ImportProblem::at(report::Place::Map, "couldn't be read"));
            }
            report::sort(&mut problems);
            Err(problems)
        }
    }
}

/// Whether a simulation problem adds something the importer hasn't reported itself.
/// Duplicate names are reported by the importer with every object involved; when the
/// sector layer is broken, its grid has stand-ins, so sector checks would only repeat it.
fn relevant(subject: &MapSubject, problem: &str, sectors_ok: bool) -> bool {
    if problem == "name is used twice" {
        return false;
    }
    sectors_ok || !matches!(subject, MapSubject::Sector(_) | MapSubject::Cell(_))
}

fn finish(def: &MapDef) -> Imported {
    let mut json = serde_json::to_string_pretty(def).expect("a MapDef always serializes");
    json.push('\n');
    let map = Map::load(def).expect("validated above");
    let bounds = map.bounds();
    let bridges = def
        .destructibles
        .iter()
        .filter(|d| matches!(d, sim::map::DestructibleDef::Bridge { .. }))
        .count();
    let summary = format!(
        "{} × {} cells ({} × {} m), {} sectors, {} borders, {bridges} bridges, {} buildings, {} entries",
        def.width,
        def.height,
        bounds.width,
        bounds.height,
        map.sectors.len(),
        map.sectors.borders().len(),
        def.destructibles.len() - bridges,
        def.entries.len()
    );
    Imported { json, summary }
}

/// The CLI: imports `input` (a `.tmj` file, or every `.tmj` in a directory) and writes each
/// to `out` or `content/maps/<stem>.json`, or with `check` compares with what's there.
/// Returns whether everything succeeded.
pub fn run(input: &Path, out: Option<&Path>, check: bool) -> bool {
    let files = match tmj_files(input) {
        Ok(files) => files,
        Err(e) => {
            eprintln!("{}: {e}", input.display());
            return false;
        }
    };
    if out.is_some() && files.len() != 1 {
        eprintln!("--out needs a single .tmj file, not a directory");
        return false;
    }
    let mut ok = true;
    for file in files {
        let stem = file
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let target = out.map_or_else(
            || PathBuf::from("content/maps").join(format!("{stem}.json")),
            Path::to_path_buf,
        );
        ok &= import_one(&file, &stem, &target, check);
    }
    ok
}

fn import_one(file: &Path, stem: &str, target: &Path, check: bool) -> bool {
    let imported = match import_file(file) {
        Ok(imported) => imported,
        Err(problems) => {
            eprint!("{}", format_report(&display(file), &problems));
            return false;
        }
    };
    if check {
        let current = std::fs::read(target).unwrap_or_default();
        if current != imported.json.as_bytes() {
            eprintln!(
                "{} is out of date; run npm run import:maps",
                display(target)
            );
            return false;
        }
        println!("{stem}: up to date");
        return true;
    }
    if let Err(e) = std::fs::write(target, &imported.json) {
        eprintln!("{}: {e}", display(target));
        return false;
    }
    println!("{stem}: {}", imported.summary);
    true
}

/// A path with forward slashes, so messages look the same on every OS.
fn display(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// `input` itself, or the `.tmj` files directly inside it, sorted by name.
fn tmj_files(input: &Path) -> std::io::Result<Vec<PathBuf>> {
    if !input.is_dir() {
        return Ok(vec![input.to_path_buf()]);
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(input)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "tmj"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(std::io::Error::other("no .tmj files in this directory"));
    }
    Ok(files)
}

//! `harness map new`: a fresh source that already builds: the map as one sector, an entry
//! on its east edge and a rally point in its middle. Drawing starts from there.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Args;
use map_source::source::{FORMAT, MapPoint, MapSource, PointKind, Sector, Size};
use map_source::style::MapStyle;

use super::{SUFFIX, display, load_style};

/// Meters per cell of a new map.
const CELL: f64 = 2.0;

#[derive(Args)]
pub struct NewArgs {
    /// The file's name without .map.json, in kebab-case: `my-map`.
    name: String,
    /// Width and height in meters, each a multiple of 2 m: `640x400`.
    #[arg(long, value_parser = parse_size)]
    size: Size,
    /// The height of open ground in meters, for contour labels.
    #[arg(long, default_value_t = 100.0)]
    elevation: f64,
    /// The map's name in the game. Default: from the file's name (`my-map` → `My map`).
    #[arg(long)]
    title: Option<String>,
    /// Where to write it. Default: maps-src/<name>.map.json.
    #[arg(long)]
    out: Option<PathBuf>,
    #[arg(long, default_value = "content/map-style.json")]
    style: PathBuf,
}

fn parse_size(text: &str) -> Result<Size, String> {
    let parse = |v: &str| v.trim().parse::<f64>().map_err(|e| format!("{v}: {e}"));
    match text.split_once(['x', 'X', '×']) {
        Some((w, h)) => Ok(Size {
            width: parse(w)?,
            height: parse(h)?,
        }),
        None => Err("expected width x height in meters: 640x400".into()),
    }
}

/// Writes the new source. Refuses a name that isn't kebab-case, a size the compiler
/// rejects, and a file that already exists.
pub fn run(args: &NewArgs) -> bool {
    if !kebab_case(&args.name) {
        eprintln!(
            "\"{}\": a map's file name is lowercase words joined by '-': my-map",
            args.name
        );
        return false;
    }
    let Some(style) = load_style(&args.style) else {
        return false;
    };
    let title = args.title.clone().unwrap_or_else(|| title(&args.name));
    let source = fresh(&title, args.size, args.elevation);
    let out = args
        .out
        .clone()
        .unwrap_or_else(|| Path::new("maps-src").join(format!("{}{SUFFIX}", args.name)));
    if let Err(report) = check(&source, &style, &display(&out)) {
        eprint!("{report}");
        return false;
    }
    match write_new(&out, &map_source::source_json(&source)) {
        Ok(()) => {
            println!("{}", display(&out));
            true
        }
        Err(e) => {
            eprintln!("{}: {e}", display(&out));
            false
        }
    }
}

/// `my-map` and `map2`, not `My map` or `-map`.
fn kebab_case(name: &str) -> bool {
    !name.is_empty()
        && name.split('-').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// `my-map` → `My map`.
fn title(name: &str) -> String {
    let words = name.replace('-', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The new map: one sector over all of it, an entry in the middle of its east edge, and the
/// sector's rally point in its middle.
fn fresh(title: &str, size: Size, elevation: f64) -> MapSource {
    // The centre of the cell in the middle of a side, so a point never sits on a cell edge.
    let middle = |meters: f64| ((meters / CELL / 2.0).floor() + 0.5) * CELL;
    let (w, h) = (size.width, size.height);
    MapSource {
        format: FORMAT,
        name: title.to_owned(),
        cell_size: CELL,
        size,
        elevation,
        areas: Vec::new(),
        hills: Vec::new(),
        lines: Vec::new(),
        roads: Vec::new(),
        buildings: Vec::new(),
        bridges: Vec::new(),
        sectors: vec![Sector {
            id: "s1".into(),
            name: "Whole map".into(),
            points: vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
            smooth: false,
            corners: Vec::new(),
        }],
        points: vec![
            MapPoint {
                id: "p1".into(),
                kind: PointKind::Entry,
                name: "East edge".into(),
                at: [w - CELL / 2.0, middle(h)],
            },
            MapPoint {
                id: "p2".into(),
                kind: PointKind::Rally,
                name: "Centre".into(),
                at: [middle(w), middle(h)],
            },
        ],
        approaches: Vec::new(),
        labels: Vec::new(),
    }
}

/// The compiler's report when the new source has an error (a size it can't build).
fn check(source: &MapSource, style: &MapStyle, file: &str) -> Result<(), String> {
    let problems = match map_source::compile(source, style) {
        Ok(compiled) if compiled.errors() == 0 => return Ok(()),
        Ok(compiled) => compiled.problems,
        Err(problems) => problems,
    };
    Err(map_source::report(file, &problems))
}

/// Writes `text` to a file that doesn't exist yet.
fn write_new(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                std::io::Error::other("already exists; pick another name or delete it")
            }
            _ => e,
        })?;
    file.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> MapStyle {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/map-style.json");
        load_style(&path).unwrap()
    }

    #[test]
    fn a_new_map_builds_without_errors() {
        for (w, h) in [(640.0, 400.0), (200.0, 120.0), (2048.0, 64.0)] {
            let source = fresh(
                "Test",
                Size {
                    width: w,
                    height: h,
                },
                100.0,
            );
            let compiled = map_source::compile(&source, &style()).unwrap();
            // A bare map's only problems are gameplay warnings (no cover yet).
            assert_eq!(compiled.errors(), 0, "{w}x{h}: {:?}", compiled.problems);
            assert_eq!(compiled.def.entries[0].name, "East edge");
        }
    }

    #[test]
    fn a_size_off_the_grid_is_refused_with_the_compilers_reason() {
        let source = fresh(
            "Test",
            Size {
                width: 201.0,
                height: 120.0,
            },
            0.0,
        );
        let report = check(&source, &style(), "x.map.json").unwrap_err();
        assert!(report.contains("size.width is 201 m"), "{report}");
        let huge = fresh(
            "Test",
            Size {
                width: 4096.0,
                height: 120.0,
            },
            0.0,
        );
        assert!(check(&huge, &style(), "x").is_err());
    }

    #[test]
    fn names_titles_and_sizes() {
        assert!(kebab_case("river-town") && kebab_case("map2"));
        assert!(!kebab_case("River town") && !kebab_case("-a") && !kebab_case("a--b"));
        assert_eq!(title("my-new-map"), "My new map");
        assert_eq!(
            parse_size("640x400"),
            Ok(Size {
                width: 640.0,
                height: 400.0
            })
        );
        assert!(parse_size("640").is_err());
    }

    #[test]
    fn an_existing_file_is_left_alone() {
        let path = std::env::temp_dir().join(format!("zeroline-new-{}.json", std::process::id()));
        std::fs::write(&path, "keep").unwrap();
        assert!(write_new(&path, "new").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "keep");
        std::fs::remove_file(&path).unwrap();
    }
}

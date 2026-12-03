//! `harness map preview`: a map source as a picture to look at, as the game draws it
//! (`game`), as the simulation sees it (`grid`), or with its sectors and points (`sectors`),
//! optionally with every feature's id on a 50 m grid (`--ids`). PNG by resvg with the bundled
//! font, or SVG when `--out` ends in `.svg`.

use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use map_source::drawing::Figure;
use map_source::overlay;
use map_source::svg::{View, svg};

use super::{compile, display, load_style};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum PreviewView {
    /// The map as the game draws it.
    Game,
    /// Each cell in the colour of its terrain: what the simulation sees.
    Grid,
    /// The game's look with sector borders and names, entries, rally and staging points.
    Sectors,
}

#[derive(Args)]
pub struct PreviewArgs {
    /// A .map.json file.
    path: PathBuf,
    /// The picture to write: .png, or .svg.
    #[arg(long)]
    out: PathBuf,
    #[arg(long, value_enum, default_value = "game")]
    view: PreviewView,
    /// Add every feature's id and a coordinate grid every 50 m.
    #[arg(long)]
    ids: bool,
    /// Only this part of the map: x,y,width,height in meters.
    #[arg(long, value_parser = parse_crop)]
    crop: Option<[f64; 4]>,
    /// Pixels per meter.
    #[arg(long, default_value_t = 2.0)]
    scale: f64,
    #[arg(long, default_value = "content/map-style.json")]
    style: PathBuf,
    /// The font labels are set in.
    #[arg(long, default_value = "content/fonts/NotoSans-Regular.ttf")]
    font: PathBuf,
}

fn parse_crop(text: &str) -> Result<[f64; 4], String> {
    let values: Vec<f64> = text
        .split(',')
        .map(|v| v.trim().parse::<f64>().map_err(|e| format!("{v}: {e}")))
        .collect::<Result<_, _>>()?;
    match values[..] {
        [x, y, w, h] if w > 0.0 && h > 0.0 => Ok([x, y, w, h]),
        _ => Err("expected x,y,width,height in meters, width and height above 0".into()),
    }
}

/// Writes the preview. Problems with the source are printed but don't stop it: a picture
/// of a broken map shows where it's broken.
pub fn run(args: &PreviewArgs) -> bool {
    let Some(style) = load_style(&args.style) else {
        return false;
    };
    let Some((source, compiled)) = compile(&args.path, &style) else {
        return false;
    };
    if !compiled.problems.is_empty() {
        eprint!(
            "{}",
            map_source::report(&display(&args.path), &compiled.problems)
        );
    }
    let d = &compiled.drawing;
    let grid;
    let sectors;
    let ids;
    let mut layers: Vec<&[Figure]> = match args.view {
        PreviewView::Game => vec![&d.ground, &d.structures, &d.labels],
        PreviewView::Grid => {
            grid = overlay::grid(&compiled.def, &style);
            vec![&grid, &d.structures]
        }
        PreviewView::Sectors => {
            sectors = overlay::sectors(&compiled.def);
            vec![&d.ground, &d.structures, &d.labels, &sectors]
        }
    };
    if args.ids {
        ids = overlay::ids(&source, [d.width, d.height]);
        layers.push(&ids);
    }
    let [x, y, width, height] = args.crop.unwrap_or([0.0, 0.0, d.width, d.height]);
    let view = View {
        x,
        y,
        width,
        height,
        scale: args.scale,
    };
    let picture = svg(&layers, &d.background, &view);
    let written = if args.out.extension().is_some_and(|e| e == "svg") {
        std::fs::write(&args.out, picture).map_err(|e| e.to_string())
    } else {
        png(&picture, &args.font, &args.out)
    };
    match written {
        Ok(()) => {
            println!("{}", display(&args.out));
            true
        }
        Err(e) => {
            eprintln!("{}: {e}", display(&args.out));
            false
        }
    }
}

/// Renders `svg` to a PNG at `out`, with `font` as the only font.
fn png(svg: &str, font: &Path, out: &Path) -> Result<(), String> {
    use resvg::{tiny_skia, usvg};
    let mut options = usvg::Options::default();
    let data =
        std::fs::read(font).map_err(|e| format!("can't read the font {}: {e}", display(font)))?;
    options.fontdb_mut().load_font_data(data);
    let tree = usvg::Tree::from_str(svg, &options).map_err(|e| e.to_string())?;
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| format!("can't make a {} × {} picture", size.width(), size.height()))?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap.save_png(out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path)
    }

    fn args(view: PreviewView, out: PathBuf) -> PreviewArgs {
        PreviewArgs {
            path: root("crates/map-source/tests/maps/small.map.json"),
            out,
            view,
            ids: true,
            crop: None,
            scale: 3.0,
            style: root("content/map-style.json"),
            font: root("content/fonts/NotoSans-Regular.ttf"),
        }
    }

    #[test]
    fn every_view_renders_a_png_of_the_maps_size() {
        let dir = std::env::temp_dir().join(format!("zeroline-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for view in [PreviewView::Game, PreviewView::Grid, PreviewView::Sectors] {
            let out = dir.join(format!("{view:?}.png"));
            assert!(run(&args(view, out.clone())));
            let bytes = std::fs::read(&out).unwrap();
            assert_eq!(&bytes[1..4], b"PNG");
            // The IHDR chunk: width and height, big-endian, at bytes 16 and 20.
            let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
            assert_eq!((width, height), (240, 144), "80 × 48 m at 3 px/m");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn crops_are_four_positive_numbers() {
        assert_eq!(parse_crop("10, 20,30,40"), Ok([10.0, 20.0, 30.0, 40.0]));
        assert!(parse_crop("1,2,3").is_err());
        assert!(parse_crop("1,2,0,4").is_err());
    }
}

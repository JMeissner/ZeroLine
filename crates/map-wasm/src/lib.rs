//! The map editor's WASM boundary: `map-source` for the browser. Conversions only; no logic.
//!
//! A crate of its own, so the game's `sim.wasm` doesn't carry the map compiler.

use map_source::drawing::Drawing;
use map_source::problem::Problem;
use map_source::source::{MapSource, Point};
use serde::{Deserialize, Serialize};
use sim::MapDef;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::*;

/// A map source compiled for the editor: the simulation's map, its look and every problem,
/// or only the problems when there's no grid to build (the format or size is wrong).
// Made once per compile and serialized at once: its size doesn't matter.
#[allow(clippy::large_enum_variant)]
#[derive(Serialize, Tsify)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CompiledMap {
    #[serde(rename_all = "camelCase")]
    Built {
        map: MapDef,
        drawing: Drawing,
        problems: Vec<Problem>,
        /// The problems as the CLI prints them, in the same order.
        report: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    Unbuilt {
        problems: Vec<Problem>,
        report: Vec<String>,
    },
}

/// The points of a path: a plain array of `[x, y]` on the JS side.
#[derive(Serialize, Deserialize, Tsify)]
#[serde(transparent)]
pub struct PathPoints(pub Vec<Point>);

/// Indices of points that stay sharp.
#[derive(Deserialize, Tsify)]
#[serde(transparent)]
pub struct Corners(pub Vec<usize>);

/// Compiles map sources with one style (`content/map-style.json`), read once.
#[wasm_bindgen]
pub struct MapCompiler(map_source::style::MapStyle);

#[wasm_bindgen]
impl MapCompiler {
    /// Fails with why the style can't be read.
    #[wasm_bindgen(constructor)]
    pub fn new(style: &str) -> Result<MapCompiler, JsError> {
        map_source::parse_style(style)
            .map(MapCompiler)
            .map_err(|e| JsError::new(&e))
    }

    pub fn compile(&self, source: &Ts<MapSource>) -> Result<Ts<CompiledMap>, JsError> {
        let source = source.to_rust()?;
        Ok(compiled(&source, &self.0).into_ts()?)
    }
}

fn compiled(source: &MapSource, style: &map_source::style::MapStyle) -> CompiledMap {
    let lines = |problems: &[Problem]| problems.iter().map(ToString::to_string).collect();
    match map_source::compile(source, style) {
        Ok(c) => CompiledMap::Built {
            report: lines(&c.problems),
            map: c.def,
            drawing: c.drawing,
            problems: c.problems,
        },
        Err(problems) => CompiledMap::Unbuilt {
            report: lines(&problems),
            problems,
        },
    }
}

/// A path as the compiler draws it: a curve through `points` (sharp at `corners`) when
/// `smooth`, flattened to short segments; the points themselves when not.
#[wasm_bindgen(js_name = flattenPath)]
pub fn flatten_path(
    points: &Ts<PathPoints>,
    smooth: bool,
    closed: bool,
    corners: &Ts<Corners>,
) -> Result<Ts<PathPoints>, JsError> {
    let PathPoints(points) = points.to_rust()?;
    let Corners(corners) = corners.to_rust()?;
    let path = map_source::source::Path {
        points: &points,
        smooth,
        corners: &corners,
    };
    Ok(PathPoints(map_source::curve::flatten(path, closed)).into_ts()?)
}

/// The text of a `.map.json` file for `source`, laid out as `harness map` writes it.
#[wasm_bindgen(js_name = formatSource)]
pub fn format_source(source: &Ts<MapSource>) -> Result<String, JsError> {
    Ok(map_source::source_json(&source.to_rust()?))
}

//! The map editor's WASM boundary: `map-source` for the browser. Conversions only; no logic.
//!
//! A crate of its own, so the game's `sim.wasm` doesn't carry the map compiler.

use map_source::crossings::DerivedBridge;
use map_source::drawing::Drawing;
use map_source::problem::Problem;
use map_source::source::{MapSource, Point, Rect};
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
        /// The bridges built where roads cross water.
        bridges: Vec<DerivedBridge>,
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
    /// The style and the content's movement classes (`movement.json`, for the lint's
    /// vehicle check). Fails with why either can't be read.
    #[wasm_bindgen(constructor)]
    pub fn new(style: &str, movement: &str) -> Result<MapCompiler, JsError> {
        map_source::parse_style(style)
            .and_then(|s| s.with_movement(movement))
            .map(MapCompiler)
            .map_err(|e| JsError::new(&e))
    }

    pub fn compile(&self, source: &Ts<MapSource>) -> Result<Ts<CompiledMap>, JsError> {
        let source = source.to_rust()?;
        Ok(compiled(&source, &self.0).into_ts()?)
    }

    /// The bridge to draw by hand where a road crosses water nearest `at`, as the compiler
    /// would build it there, or why there's none.
    #[wasm_bindgen(js_name = proposeBridge)]
    pub fn propose_bridge(
        &self,
        source: &Ts<MapSource>,
        x: f64,
        y: f64,
    ) -> Result<Ts<Proposal>, JsError> {
        let source = source.to_rust()?;
        let proposal = match map_source::propose_bridge(&source, &self.0, [x, y]) {
            Ok(rect) => Proposal::Bridge { rect },
            Err(why) => Proposal::Refused { why },
        };
        Ok(proposal.into_ts()?)
    }

    /// Every problem with a mission on a built map, as `harness mission check` lists them.
    #[wasm_bindgen(js_name = checkMission)]
    pub fn check_mission(
        &self,
        content: &Ts<sim::ContentDef>,
        map: &Ts<MapDef>,
        setup: &Ts<sim::MissionSetup>,
    ) -> Result<Ts<MissionProblems>, JsError> {
        let problems = map_source::mission::check(
            &content.to_rust()?,
            &map.to_rust()?,
            &setup.to_rust()?,
            &self.0.lint,
        );
        Ok(MissionProblems(problems).into_ts()?)
    }
}

/// The editor's gameplay views of a built map: what one eye sees, the walks from each entry,
/// and where a movement class can't go. Built once per compile.
#[wasm_bindgen]
pub struct GroundViews {
    content: sim::content::Content,
    map: sim::map::Map,
    sight: sim::vision::SightGrid,
    classes: Vec<sim::content::MovementClassDef>,
}

#[wasm_bindgen]
impl GroundViews {
    /// Fails when the content or the map doesn't load.
    #[wasm_bindgen(constructor)]
    pub fn new(content: &Ts<sim::ContentDef>, map: &Ts<MapDef>) -> Result<GroundViews, JsError> {
        let def = content.to_rust()?;
        let classes = def.movement.classes.clone();
        let content = sim::content::Content::load(&def)
            .map_err(|_| JsError::new("the content has errors"))?;
        let map =
            sim::map::Map::load(&map.to_rust()?).map_err(|_| JsError::new("the map has errors"))?;
        let sight = sim::vision::SightGrid::new(map.ground(), content.combat());
        Ok(GroundViews {
            content,
            map,
            sight,
            classes,
        })
    }

    /// The sight cells an eye at `(x, y)` sees out to `range` m, as `[x, y, x, y, …]`, and
    /// the cell size first.
    #[wasm_bindgen(js_name = sightFrom)]
    pub fn sight_from(&self, x: f32, y: f32, range: f32) -> Vec<f32> {
        let cells = sim::vision::seen_from(
            &self.sight,
            &self.map,
            &self.content,
            sim::core::math::vec2(x, y),
            range,
        );
        let mut out = Vec::with_capacity(1 + 2 * cells.len());
        out.push(self.sight.cell_size());
        #[allow(clippy::cast_precision_loss)] // cell indices are small
        out.extend(cells.iter().flat_map(|c| [c.x as f32, c.y as f32]));
        out
    }

    /// From each entry, the walk on foot to each sector's rally point.
    pub fn routes(&self) -> Result<Ts<Routes>, JsError> {
        Ok(Routes(map_source::analysis::routes::routes(&self.map)).into_ts()?)
    }

    /// The cells the movement class `class` can't enter, as `[x, y, length]` runs per row.
    pub fn blocked(&self, class: &str) -> Vec<u32> {
        self.classes
            .iter()
            .find(|c| c.id == class)
            .map_or_else(Vec::new, |c| {
                map_source::analysis::routes::blocked(&self.map, c)
                    .into_iter()
                    .flatten()
                    .collect()
            })
    }
}

/// The routes: a plain array on the JS side.
#[derive(Serialize, Tsify)]
#[serde(transparent)]
pub struct Routes(pub Vec<map_source::analysis::routes::Route>);

/// A bridge proposed for a crossing, or why there's none.
#[derive(Serialize, Tsify)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Proposal {
    Bridge { rect: Rect },
    Refused { why: String },
}

fn compiled(source: &MapSource, style: &map_source::style::MapStyle) -> CompiledMap {
    let lines = |problems: &[Problem]| problems.iter().map(ToString::to_string).collect();
    match map_source::compile(source, style) {
        Ok(c) => CompiledMap::Built {
            report: lines(&c.problems),
            map: c.def,
            drawing: c.drawing,
            bridges: c.bridges,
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

/// A mission's problems: a plain array on the JS side.
#[derive(Serialize, Tsify)]
#[serde(transparent)]
pub struct MissionProblems(pub Vec<map_source::mission::MissionProblem>);

/// The starter mission for a map (`content/missions/starter.json`), as `harness mission new`
/// writes it. Fails when the map doesn't load.
#[wasm_bindgen(js_name = starterMission)]
pub fn starter_mission(
    map: &Ts<MapDef>,
    template: &Ts<sim::setup::StarterTemplate>,
) -> Result<Ts<sim::MissionSetup>, JsError> {
    let map =
        sim::map::Map::load(&map.to_rust()?).map_err(|_| JsError::new("the map has errors"))?;
    Ok(sim::setup::starter(&map, &template.to_rust()?).into_ts()?)
}

/// A source grown or cropped at its edges, and what that removed or cut; or why it can't be.
#[wasm_bindgen(js_name = resizeSource)]
pub fn resize_source(
    source: &Ts<MapSource>,
    edges: &Ts<map_source::edit::Edges>,
) -> Result<Ts<Resized>, JsError> {
    let resized = match map_source::edit::resize(&source.to_rust()?, edges.to_rust()?) {
        Ok((source, report)) => Resized::Resized { source, report },
        Err(why) => Resized::Refused { why },
    };
    Ok(resized.into_ts()?)
}

/// A resize's outcome.
#[allow(clippy::large_enum_variant)] // made once per resize
#[derive(Serialize, Tsify)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Resized {
    Resized {
        source: MapSource,
        report: map_source::edit::ResizeReport,
    },
    Refused {
        why: String,
    },
}

/// The text of a `.map.json` file for `source`, laid out as `harness map` writes it.
#[wasm_bindgen(js_name = formatSource)]
pub fn format_source(source: &Ts<MapSource>) -> Result<String, JsError> {
    Ok(map_source::source_json(&source.to_rust()?))
}

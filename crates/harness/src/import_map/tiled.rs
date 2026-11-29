//! The subset of Tiled's JSON map (`.tmj`) and tileset (`.tsj`) formats the importer reads.
//!
//! These types are lenient on purpose: Tiled adds fields over time, and the importer
//! checks what matters itself (in `convert.rs`), with errors that say which Tiled setting
//! to change. Fields that signal an unsupported variant (base64 data, templates, tile or
//! text objects) are read so they can be reported, not silently ignored.

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
pub struct TiledMap {
    #[serde(default)]
    pub orientation: String,
    #[serde(default)]
    pub infinite: bool,
    pub width: u32,
    pub height: u32,
    pub tilewidth: f64,
    pub tileheight: f64,
    #[serde(default)]
    pub properties: Vec<Property>,
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub tilesets: Vec<TilesetRef>,
}

#[derive(Debug, Deserialize)]
pub struct Property {
    pub name: String,
    /// `string`, `int`, `float`, `bool`, … (`string` when Tiled leaves it out).
    #[serde(rename = "type", default)]
    pub kind: String,
    pub value: Value,
}

#[derive(Debug, Deserialize)]
pub struct Layer {
    #[serde(default)]
    pub name: String,
    /// `tilelayer`, `objectgroup`, `imagelayer` or `group`.
    #[serde(rename = "type")]
    pub kind: String,
    /// A tile layer's tiles: an array of gids when the layer format is CSV, a string when
    /// it's base64.
    pub data: Option<Value>,
    pub encoding: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    #[serde(default)]
    pub objects: Vec<Object>,
}

#[derive(Debug, Deserialize)]
pub struct Object {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    /// The object's class. Tiled 1.9 wrote it as `class`; earlier and later versions as `type`.
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default)]
    pub point: bool,
    #[serde(default)]
    pub ellipse: bool,
    pub polygon: Option<Vec<Point>>,
    pub polyline: Option<Vec<Point>>,
    pub gid: Option<u32>,
    pub text: Option<Value>,
    pub template: Option<String>,
    #[serde(default)]
    pub properties: Vec<Property>,
}

impl Object {
    /// The object's class, whichever field Tiled wrote it to.
    pub fn class(&self) -> &str {
        if self.kind.is_empty() {
            &self.class
        } else {
            &self.kind
        }
    }

    /// What kind of shape this is, for messages and for deciding how to read it.
    pub fn shape(&self) -> Shape<'_> {
        if self.point {
            Shape::Point
        } else if self.ellipse {
            Shape::Other("an ellipse")
        } else if let Some(points) = &self.polygon {
            Shape::Polygon(points)
        } else if self.polyline.is_some() {
            Shape::Other("a polyline")
        } else if self.gid.is_some() {
            Shape::Other("a tile object")
        } else if self.text.is_some() {
            Shape::Other("a text object")
        } else {
            Shape::Rectangle
        }
    }
}

pub enum Shape<'a> {
    Rectangle,
    Polygon(&'a [Point]),
    Point,
    Other(&'static str),
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Deserialize)]
pub struct TilesetRef {
    pub firstgid: u32,
    /// Set for an external tileset; an embedded one has its tiles inline instead.
    pub source: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Tileset {
    #[serde(default)]
    pub tilecount: u32,
    #[serde(default)]
    pub tiles: Vec<Tile>,
}

#[derive(Debug, Deserialize)]
pub struct Tile {
    pub id: u32,
    #[serde(default)]
    pub properties: Vec<Property>,
}

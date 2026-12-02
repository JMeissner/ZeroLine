//! Import problems, located in Tiled terms (layer, object name and ID, tile), and their report.

use std::collections::BTreeMap;
use std::fmt;

use sim::map::{MapProblem, MapSubject};

/// Where in the Tiled map a problem is. The order is the report's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Map,
    Tileset,
    Terrain,
    Sectors,
    Destructibles,
    Spawns,
    Roads,
}

impl Place {
    fn label(self) -> &'static str {
        match self {
            Place::Map => "map",
            Place::Tileset => "tileset",
            Place::Terrain => "terrain",
            Place::Sectors => "sectors",
            Place::Destructibles => "destructibles",
            Place::Spawns => "spawns",
            Place::Roads => "roads",
        }
    }
}

/// A Tiled object, as named in a report: `"North bridge" (#14)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectRef {
    pub id: u32,
    pub name: String,
}

impl fmt::Display for ObjectRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.name.is_empty() {
            write!(f, "(#{})", self.id)
        } else {
            write!(f, "\"{}\" (#{})", self.name, self.id)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportProblem {
    pub place: Place,
    /// The objects the problem is about; empty for a problem with the layer or map itself.
    pub objects: Vec<ObjectRef>,
    pub message: String,
}

impl ImportProblem {
    pub fn at(place: Place, message: impl Into<String>) -> ImportProblem {
        ImportProblem {
            place,
            objects: Vec::new(),
            message: message.into(),
        }
    }

    pub fn object(place: Place, object: ObjectRef, message: impl Into<String>) -> ImportProblem {
        ImportProblem {
            place,
            objects: vec![object],
            message: message.into(),
        }
    }

    /// The report order: by place, then object ID, then message.
    fn sort_key(&self) -> (Place, u32, &str) {
        let id = self.objects.first().map_or(0, |o| o.id);
        (self.place, id, &self.message)
    }
}

impl fmt::Display for ImportProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.place.label())?;
        for (i, object) in self.objects.iter().enumerate() {
            f.write_str(if i == 0 { " › " } else { " and " })?;
            write!(f, "{object}")?;
        }
        write!(f, ": {}", self.message)
    }
}

/// Which Tiled object each sector, destructible and entry came from, by name.
#[derive(Debug, Default)]
pub struct ObjectIndex {
    by_name: BTreeMap<(Place, String), u32>,
}

impl ObjectIndex {
    /// Remembers the first object with each name in a layer.
    pub fn add(&mut self, place: Place, object: &ObjectRef) {
        self.by_name
            .entry((place, object.name.clone()))
            .or_insert(object.id);
    }

    fn find(&self, place: Place, name: &str) -> Vec<ObjectRef> {
        self.by_name
            .get(&(place, name.to_owned()))
            .map(|&id| ObjectRef {
                id,
                name: name.to_owned(),
            })
            .into_iter()
            .collect()
    }

    /// A problem the simulation's validator found, located in Tiled terms.
    pub fn locate(&self, p: &MapProblem) -> ImportProblem {
        let (place, name) = match &p.subject {
            MapSubject::Map => return ImportProblem::at(Place::Map, p.problem.clone()),
            MapSubject::Cell(c) => {
                return ImportProblem::at(
                    Place::Terrain,
                    format!("tile ({}, {}): {}", c.x, c.y, p.problem),
                );
            }
            MapSubject::Sector(name) => (Place::Sectors, name),
            MapSubject::Destructible(name) => (Place::Destructibles, name),
            MapSubject::Entry(name)
            | MapSubject::RallyPoint(name)
            | MapSubject::StagingPoint(name) => (Place::Spawns, name),
            MapSubject::Road(name) => (Place::Roads, name),
        };
        let objects = self.find(place, name);
        let message = if objects.is_empty() {
            format!("\"{name}\": {}", p.problem)
        } else {
            p.problem.clone()
        };
        ImportProblem {
            place,
            objects,
            message,
        }
    }
}

/// Sorts problems into report order.
pub fn sort(problems: &mut [ImportProblem]) {
    problems.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
}

/// `maps-src/broken.tmj: 5 problems` and one indented line per problem.
pub fn format(file: &str, problems: &[ImportProblem]) -> String {
    let count = match problems.len() {
        1 => "1 problem".to_owned(),
        n => format!("{n} problems"),
    };
    let mut out = format!("{file}: {count}\n");
    for p in problems {
        out.push_str("  ");
        out.push_str(&p.to_string());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(id: u32, name: &str) -> ObjectRef {
        ObjectRef {
            id,
            name: name.into(),
        }
    }

    #[test]
    fn formats_places_and_objects() {
        let pair = ImportProblem {
            place: Place::Sectors,
            objects: vec![obj(7, "Old town"), obj(9, "Mill quarter")],
            message: "overlap in 42 cells, first at tile (151, 88)".into(),
        };
        assert_eq!(
            pair.to_string(),
            "sectors › \"Old town\" (#7) and \"Mill quarter\" (#9): overlap in 42 cells, first at tile (151, 88)"
        );
        let unnamed = ImportProblem::object(Place::Spawns, obj(3, ""), "has no name");
        assert_eq!(unnamed.to_string(), "spawns › (#3): has no name");
        assert_eq!(
            ImportProblem::at(Place::Map, "is infinite").to_string(),
            "map: is infinite"
        );
    }

    #[test]
    fn sorts_by_place_then_object_then_message() {
        let mut problems = vec![
            ImportProblem::object(Place::Spawns, obj(2, "b"), "x"),
            ImportProblem::object(Place::Destructibles, obj(9, "a"), "y"),
            ImportProblem::object(Place::Destructibles, obj(4, "a"), "z"),
            ImportProblem::at(Place::Map, "m"),
        ];
        sort(&mut problems);
        let order: Vec<String> = problems.iter().map(|p| p.message.clone()).collect();
        assert_eq!(order, ["m", "z", "y", "x"]);
    }

    #[test]
    fn locates_simulation_problems_by_object_name() {
        let mut index = ObjectIndex::default();
        index.add(Place::Destructibles, &obj(14, "North bridge"));
        let p = MapProblem {
            subject: MapSubject::Destructible("North bridge".into()),
            problem: "doesn't reach land on its east end".into(),
        };
        assert_eq!(
            index.locate(&p).to_string(),
            "destructibles › \"North bridge\" (#14): doesn't reach land on its east end"
        );
    }

    #[test]
    fn report_header_counts_problems() {
        let one = [ImportProblem::at(Place::Map, "is infinite")];
        assert_eq!(
            format("a.tmj", &one),
            "a.tmj: 1 problem\n  map: is infinite\n"
        );
    }
}

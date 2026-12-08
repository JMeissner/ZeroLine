//! Problems with a map source, located by list and feature (`buildings › "Inn" (b3)`), and
//! their report. Errors keep a map from being built; warnings don't.

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

use sim::core::grid::Cell;
use sim::map::{MapProblem, MapSubject};

use crate::source::Point;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Error,
    Warning,
}

/// Which part of the source a problem is in. The order is the report's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Map,
    Areas,
    Hills,
    Lines,
    Roads,
    Buildings,
    Bridges,
    Sectors,
    Points,
    Approaches,
    Labels,
}

impl Place {
    pub fn label(self) -> &'static str {
        match self {
            Place::Map => "map",
            Place::Areas => "areas",
            Place::Hills => "hills",
            Place::Lines => "lines",
            Place::Roads => "roads",
            Place::Buildings => "buildings",
            Place::Bridges => "bridges",
            Place::Sectors => "sectors",
            Place::Points => "points",
            Place::Approaches => "approaches",
            Place::Labels => "labels",
        }
    }
}

/// A feature as named in a report: `"Inn" (b3)`, or `(b3)` without a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct FeatureRef {
    pub id: String,
    pub name: String,
}

impl FeatureRef {
    pub fn new(id: &str, name: &str) -> FeatureRef {
        FeatureRef {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }
}

impl fmt::Display for FeatureRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.name.is_empty() {
            write!(f, "({})", self.id)
        } else {
            write!(f, "\"{}\" ({})", self.name, self.id)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Problem {
    pub severity: Severity,
    /// (In TypeScript a plain union: the simulation's mission types have a `Place` too.)
    #[cfg_attr(
        feature = "ts",
        tsify(
            type = "\"map\" | \"areas\" | \"hills\" | \"lines\" | \"roads\" | \"buildings\" | \"bridges\" | \"sectors\" | \"points\" | \"approaches\" | \"labels\""
        )
    )]
    pub place: Place,
    /// The features it's about; empty for a problem with a whole list or the map.
    pub features: Vec<FeatureRef>,
    /// Where on the map, in meters, if it's about one spot.
    pub at: Option<Point>,
    pub message: String,
}

impl Problem {
    pub fn error(place: Place, message: impl Into<String>) -> Problem {
        Problem {
            severity: Severity::Error,
            place,
            features: Vec::new(),
            at: None,
            message: message.into(),
        }
    }

    pub fn warning(place: Place, message: impl Into<String>) -> Problem {
        Problem {
            severity: Severity::Warning,
            ..Problem::error(place, message)
        }
    }

    /// The same problem, about `feature`.
    #[must_use]
    pub fn about(mut self, feature: FeatureRef) -> Problem {
        self.features.push(feature);
        self
    }

    /// The same problem, at `at` (m).
    #[must_use]
    pub fn at(mut self, at: Point) -> Problem {
        self.at = Some(at);
        self
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.severity {
            Severity::Error => "error: ",
            Severity::Warning => "warning: ",
        })?;
        f.write_str(self.place.label())?;
        for (i, feature) in self.features.iter().enumerate() {
            f.write_str(if i == 0 { " › " } else { " and " })?;
            write!(f, "{feature}")?;
        }
        write!(f, ": {}", self.message)
    }
}

/// The center of `cell`, in meters.
pub fn center(cell: Cell, cell_size: f64) -> Point {
    [
        (f64::from(cell.x) + 0.5) * cell_size,
        (f64::from(cell.y) + 0.5) * cell_size,
    ]
}

/// `(12, 7)` in meters, without trailing zeros.
pub fn meters(p: Point) -> String {
    format!("({}, {}) m", p[0], p[1])
}

/// Which feature each sector, destructible, point and road came from, by name.
#[derive(Debug, Default)]
pub struct FeatureIndex {
    by_name: BTreeMap<(Place, String), FeatureRef>,
    /// The road each bridge built over a crossing belongs to, by the bridge's name.
    derived: BTreeMap<String, FeatureRef>,
}

impl FeatureIndex {
    /// Remembers the first feature with each name in a list.
    pub fn add(&mut self, place: Place, feature: FeatureRef) {
        self.by_name
            .entry((place, feature.name.clone()))
            .or_insert(feature);
    }

    /// Remembers that the bridge `name` was built where `road` crosses water.
    pub fn add_derived(&mut self, name: &str, road: FeatureRef) {
        self.derived.entry(name.to_owned()).or_insert(road);
    }

    fn find(&self, places: &[Place], name: &str) -> Option<(Place, FeatureRef)> {
        places.iter().find_map(|&place| {
            self.by_name
                .get(&(place, name.to_owned()))
                .map(|f| (place, f.clone()))
        })
    }

    /// A problem the simulation's validator found, located in the source.
    pub fn locate(&self, p: &MapProblem, cell_size: f64) -> Problem {
        let (places, name): (&[Place], &String) = match &p.subject {
            MapSubject::Map => return Problem::error(Place::Map, p.problem.clone()),
            MapSubject::Cell(c) => {
                let at = center(*c, cell_size);
                return Problem::error(Place::Map, format!("at {}: {}", meters(at), p.problem))
                    .at(at);
            }
            MapSubject::Sector(name) => (&[Place::Sectors], name),
            MapSubject::Destructible(name) => {
                if let Some(road) = self.derived.get(name) {
                    return Problem::error(
                        Place::Roads,
                        format!("bridge \"{name}\": {}", p.problem),
                    )
                    .about(road.clone());
                }
                (&[Place::Buildings, Place::Bridges], name)
            }
            MapSubject::Entry(name)
            | MapSubject::AirEntry(name)
            | MapSubject::RallyPoint(name)
            | MapSubject::StagingPoint(name) => (&[Place::Points], name),
        };
        match self.find(places, name) {
            Some((place, feature)) => Problem::error(place, p.problem.clone()).about(feature),
            None => Problem::error(places[0], format!("\"{name}\": {}", p.problem)),
        }
    }
}

/// Sorts problems into report order: by place, keeping the order they were found in.
pub fn sort(problems: &mut [Problem]) {
    problems.sort_by_key(|p| p.place);
}

/// `maps-src/broken.map.json: 3 errors, 1 warning` and one indented line per problem.
pub fn report(file: &str, problems: &[Problem]) -> String {
    let count = |n: usize, what: &str| match n {
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    };
    let errors = problems.iter().filter(|p| p.is_error()).count();
    let warnings = problems.len() - errors;
    let summary = match (errors, warnings) {
        (0, 0) => "no problems".to_owned(),
        (e, 0) => count(e, "error"),
        (0, w) => count(w, "warning"),
        (e, w) => format!("{}, {}", count(e, "error"), count(w, "warning")),
    };
    let mut out = format!("{file}: {summary}\n");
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

    #[test]
    fn formats_severity_place_and_features() {
        let pair = Problem::error(Place::Sectors, "overlap in 4 cells")
            .about(FeatureRef::new("s1", "Old town"))
            .about(FeatureRef::new("s2", "Mill"));
        assert_eq!(
            pair.to_string(),
            "error: sectors › \"Old town\" (s1) and \"Mill\" (s2): overlap in 4 cells"
        );
        let unnamed = Problem::warning(Place::Areas, "is thin").about(FeatureRef::new("a1", ""));
        assert_eq!(unnamed.to_string(), "warning: areas › (a1): is thin");
    }

    #[test]
    fn locates_simulation_problems_by_name() {
        let mut index = FeatureIndex::default();
        index.add(Place::Bridges, FeatureRef::new("x1", "North bridge"));
        let p = MapProblem {
            subject: MapSubject::Destructible("North bridge".into()),
            problem: "doesn't reach land on its east end".into(),
        };
        assert_eq!(
            index.locate(&p, 2.0).to_string(),
            "error: bridges › \"North bridge\" (x1): doesn't reach land on its east end"
        );
        let cell = MapProblem {
            subject: MapSubject::Cell(Cell { x: 3, y: 1 }),
            problem: "is cut off".into(),
        };
        let located = index.locate(&cell, 2.0);
        assert_eq!(located.at, Some([7.0, 3.0]));
        assert_eq!(located.to_string(), "error: map: at (7, 3) m: is cut off");
    }

    #[test]
    fn the_report_counts_errors_and_warnings() {
        let problems = [
            Problem::error(Place::Map, "a"),
            Problem::warning(Place::Areas, "b"),
            Problem::warning(Place::Areas, "c"),
        ];
        assert_eq!(
            report("x.map.json", &problems),
            "x.map.json: 1 error, 2 warnings\n  error: map: a\n  warning: areas: b\n  warning: areas: c\n"
        );
        assert_eq!(report("x", &[]), "x: no problems\n");
    }
}

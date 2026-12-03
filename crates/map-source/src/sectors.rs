//! Sectors: polygons rasterized to a grid of sector keys. Together they must cover every
//! cell exactly once; gaps and overlaps are reported with a count and their first cell.

use std::collections::BTreeMap;

use sim::core::grid::Cell;
use sim::map::SectorDef;

use crate::Frame;
use crate::ground::{ring_cells, thin};
use crate::problem::{FeatureIndex, FeatureRef, Place, Problem, center, meters};
use crate::source::MapSource;
use crate::style::MapStyle;
use crate::thin::cells_wide;

/// Sector keys, assigned in list order.
const SECTOR_KEYS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// The key and name of the stand-in sector that fills gaps, so the other checks can run.
const NO_SECTOR: (char, &str) = ('?', "(no sector)");

pub struct SectorGrid {
    pub defs: Vec<SectorDef>,
    pub rows: Vec<String>,
    /// Whether the sectors came out without problems. If not, the grid has stand-ins, and
    /// the simulation's sector checks would only repeat what's already reported.
    pub ok: bool,
}

/// (first owner, later sector) → (cells claimed twice, the first of them).
type Overlaps = BTreeMap<(usize, usize), (u32, Cell)>;

pub fn sectors(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    index: &mut FeatureIndex,
    problems: &mut Vec<Problem>,
) -> SectorGrid {
    let errors = |problems: &Vec<Problem>| problems.iter().filter(|p| p.is_error()).count();
    let before = errors(problems);
    let list = &source.sectors;
    if list.is_empty() {
        problems.push(Problem::error(
            Place::Sectors,
            "there are none; a map needs at least one",
        ));
    }
    if list.len() > SECTOR_KEYS.len() {
        problems.push(Problem::error(
            Place::Sectors,
            format!(
                "there are {}; a map can have at most {}",
                list.len(),
                SECTOR_KEYS.len()
            ),
        ));
    }

    let k = cells_wide(style.min_width.sector, frame.cell);
    let mut owner: Vec<Option<usize>> = vec![None; frame.width as usize * frame.height as usize];
    let mut overlaps: Overlaps = BTreeMap::new();
    let mut defs = Vec::new();
    for (i, s) in list.iter().enumerate().take(SECTOR_KEYS.len()) {
        let me = FeatureRef::new(&s.id, &s.name);
        index.add(Place::Sectors, me.clone());
        defs.push(SectorDef {
            key: char::from(SECTOR_KEYS[i]).to_string(),
            name: if s.name.trim().is_empty() {
                s.id.clone()
            } else {
                s.name.clone()
            },
        });
        let cells = ring_cells(s.path(), frame, Place::Sectors, &me, problems).unwrap_or_default();
        thin(
            &cells,
            k,
            style.min_width.sector,
            frame,
            Place::Sectors,
            &me,
            problems,
        );
        for cell in cells {
            let at = cell.y as usize * frame.width as usize + cell.x as usize;
            match owner[at] {
                Some(first) => {
                    overlaps
                        .entry((first, i))
                        .and_modify(|(n, _)| *n += 1)
                        .or_insert((1, cell));
                }
                None => owner[at] = Some(i),
            }
        }
    }

    if report_coverage(&owner, &overlaps, source, frame, problems) {
        let (key, name) = NO_SECTOR;
        defs.push(SectorDef {
            key: key.to_string(),
            name: name.into(),
        });
    }

    let rows = owner
        .chunks(frame.width as usize)
        .map(|row| {
            row.iter()
                .map(|o| o.map_or(NO_SECTOR.0, |i| char::from(SECTOR_KEYS[i])))
                .collect()
        })
        .collect();
    SectorGrid {
        defs,
        rows,
        ok: !list.is_empty() && errors(problems) == before,
    }
}

/// Reports overlaps (per pair of sectors) and gaps. Returns whether there are gaps.
fn report_coverage(
    owner: &[Option<usize>],
    overlaps: &Overlaps,
    source: &MapSource,
    frame: &Frame,
    problems: &mut Vec<Problem>,
) -> bool {
    let list = &source.sectors;
    for (&(a, b), &(count, first)) in overlaps {
        let at = center(first, frame.cell);
        let cells = if count == 1 {
            "1 cell".to_owned()
        } else {
            format!("{count} cells")
        };
        problems.push(
            Problem::error(
                Place::Sectors,
                format!("overlap in {cells}, first at {}", meters(at)),
            )
            .about(FeatureRef::new(&list[a].id, &list[a].name))
            .about(FeatureRef::new(&list[b].id, &list[b].name))
            .at(at),
        );
    }
    if let Some(first) = owner.iter().position(Option::is_none) {
        let gaps = owner.iter().filter(|o| o.is_none()).count();
        #[allow(clippy::cast_possible_truncation)] // map sides are at most 1,024 cells
        let cell = sim::core::grid::Cell {
            x: (first % frame.width as usize) as u32,
            y: (first / frame.width as usize) as u32,
        };
        let at = center(cell, frame.cell);
        let message = if gaps == 1 {
            format!("the cell at {} is in no sector", meters(at))
        } else {
            format!("{gaps} cells are in no sector, first at {}", meters(at))
        };
        problems.push(Problem::error(Place::Sectors, message).at(at));
        return true;
    }
    false
}

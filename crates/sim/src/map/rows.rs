//! Grids stored as rows of one-character symbols: `["..~~..", "..~~.."]`.

use std::collections::BTreeMap;

use crate::core::grid::{Cell, Grid};
use crate::core::math::Scalar;
use crate::map::validate::{MapProblem, MapSubject};

/// Whether `symbol` can stand for something in a grid: one printable ASCII character.
/// Keeping symbols to one byte keeps row lengths the same in Rust and in JavaScript.
pub fn symbol_char(symbol: &str) -> Option<char> {
    let mut chars = symbol.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_graphic() => Some(c),
        _ => None,
    }
}

/// How a grid's symbols are read, and what an unknown one is called in a problem.
pub struct RowFormat<'a, T> {
    /// The grid's name in the map file (`terrain`, `sectorGrid`).
    pub grid: &'a str,
    pub width: u32,
    pub height: u32,
    pub cell_size: Scalar,
    pub lookup: &'a dyn Fn(char) -> Option<T>,
    /// Completes `"x" is not …`: `in the legend`, `a sector key`.
    pub unknown: &'a str,
}

/// Parses `rows`. Reports a wrong row count or row length, and each unknown symbol once
/// (at its first tile, with how many tiles use it). `None` if there was any problem.
pub fn parse<T: Copy>(
    rows: &[String],
    format: &RowFormat<'_, T>,
    problems: &mut Vec<MapProblem>,
) -> Option<Grid<T>> {
    let before = problems.len();
    if rows.len() != format.height as usize {
        problems.push(MapProblem::map(format!(
            "{} has {} rows, expected {}",
            format.grid,
            rows.len(),
            format.height
        )));
    }

    let mut cells = Vec::with_capacity(format.width as usize * format.height as usize);
    // Unknown symbol → (first tile, count). A BTreeMap keeps the report order fixed.
    let mut unknown: BTreeMap<char, (Cell, u32)> = BTreeMap::new();
    for (y, row) in (0u32..).zip(rows) {
        let length = row.chars().count();
        if length != format.width as usize {
            problems.push(MapProblem::map(format!(
                "{} row {y} has {length} cells, expected {}",
                format.grid, format.width
            )));
            continue;
        }
        for (x, symbol) in (0u32..).zip(row.chars()) {
            match (format.lookup)(symbol) {
                Some(value) => cells.push(value),
                None => {
                    unknown
                        .entry(symbol)
                        .and_modify(|(_, count)| *count += 1)
                        .or_insert((Cell { x, y }, 1));
                }
            }
        }
    }
    for (symbol, (first, count)) in unknown {
        let more = if count > 1 {
            format!(" ({count} tiles use it)")
        } else {
            String::new()
        };
        problems.push(MapProblem {
            subject: MapSubject::Cell(first),
            problem: format!("\"{symbol}\" is not {}{more}", format.unknown),
        });
    }

    (problems.len() == before)
        .then(|| Grid::from_cells(format.width, format.height, format.cell_size, cells))
}

/// Writes `grid` as rows, using `symbol` for each cell.
pub fn write_rows<T>(grid: &Grid<T>, symbol: impl Fn(&T) -> char) -> Vec<String> {
    grid.as_slice()
        .chunks(grid.width() as usize)
        .map(|row| row.iter().map(&symbol).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(c: char) -> Option<u8> {
        match c {
            '.' => Some(0),
            '~' => Some(1),
            _ => None,
        }
    }

    fn format(width: u32, height: u32) -> RowFormat<'static, u8> {
        RowFormat {
            grid: "terrain",
            width,
            height,
            cell_size: 2.0,
            lookup: &lookup,
            unknown: "in the legend",
        }
    }

    fn rows(r: &[&str]) -> Vec<String> {
        r.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn rows_round_trip() {
        let input = rows(&[".~~.", "..~."]);
        let mut problems = Vec::new();
        let grid = parse(&input, &format(4, 2), &mut problems).unwrap();
        assert_eq!(problems, []);
        assert_eq!(*grid.get(Cell { x: 2, y: 1 }), 1);
        let back = write_rows(&grid, |&v| if v == 0 { '.' } else { '~' });
        assert_eq!(back, input);
    }

    #[test]
    fn reports_row_count_and_length() {
        let mut problems = Vec::new();
        assert!(parse(&rows(&["...", ".."]), &format(3, 3), &mut problems).is_none());
        let text: Vec<String> = problems.iter().map(ToString::to_string).collect();
        assert_eq!(
            text,
            [
                "map: terrain has 2 rows, expected 3",
                "map: terrain row 1 has 2 cells, expected 3"
            ]
        );
    }

    #[test]
    fn reports_each_unknown_symbol_once_at_its_first_tile() {
        let mut problems = Vec::new();
        assert!(parse(&rows(&[".x.", "xxy"]), &format(3, 2), &mut problems).is_none());
        let text: Vec<String> = problems.iter().map(ToString::to_string).collect();
        assert_eq!(
            text,
            [
                "tile (1, 0): \"x\" is not in the legend (3 tiles use it)",
                "tile (2, 1): \"y\" is not in the legend"
            ]
        );
    }

    #[test]
    fn symbols_are_single_printable_ascii_characters() {
        assert_eq!(symbol_char("~"), Some('~'));
        assert_eq!(symbol_char("ab"), None);
        assert_eq!(symbol_char(""), None);
        assert_eq!(symbol_char(" "), None);
        assert_eq!(symbol_char("ä"), None);
    }
}

//! A validated structure: its footprint (a fixed size, or a line as long as it's dragged),
//! its price, the ground it may stand on and what it does.

use super::{BlastDef, LineLength};
use crate::core::grid::{Cell, CellRect};
use crate::core::math::Scalar;
use crate::map::GroundKind;

/// A validated structure definition.
#[derive(Clone, Debug, PartialEq)]
pub struct StructureKind {
    pub id: String,
    pub name: String,
    /// Per piece for a fixed shape, per cell of length for a line.
    pub cost: u32,
    pub shape: StructureShape,
    /// Per kind of ground: whether its cells may stand on it.
    pub(super) on: [bool; GroundKind::COUNT],
    pub effect: StructureEffect,
    /// The prep card's sentence.
    pub role: String,
}

/// A structure's footprint in cells, unturned, validated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureShape {
    Fixed {
        width: u32,
        height: u32,
    },
    /// Along x unturned; stands as pieces of `length.default` cells.
    Line {
        thickness: u32,
        length: LineLength,
    },
}

/// What a structure does, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StructureEffect {
    /// Its cells become this ground (`Sandbags`, `Roadblock`). Blasts wear down its `hp`.
    Ground {
        ground: GroundKind,
        hp: Scalar,
    },
    Mines(Mines),
}

/// A minefield's mines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mines {
    pub charges: u32,
    /// Chance per tick that one enemy soldier standing in the field sets one off.
    pub chance: Scalar,
    pub blast: BlastDef,
}

impl StructureKind {
    /// Whether its cells may stand on `kind`.
    pub fn allows(&self, kind: GroundKind) -> bool {
        self.on[kind.index()]
    }

    /// The kinds of ground it may stand on, in `GroundKind` order.
    pub fn allowed(&self) -> impl Iterator<Item = GroundKind> + '_ {
        GroundKind::ALL.into_iter().filter(|k| self.allows(*k))
    }

    /// Its footprint in cells, `(width, height)`, turned 90° or not, at its default length.
    pub fn size(&self, turned: bool) -> (u32, u32) {
        let (width, height) = match self.shape {
            StructureShape::Fixed { width, height } => (width, height),
            StructureShape::Line { thickness, length } => (length.default, thickness),
        };
        if turned {
            (height, width)
        } else {
            (width, height)
        }
    }

    /// Its footprint in cells, `(width, height)`, turned 90° or not, `length` cells long
    /// (a line's default without one). A fixed shape takes no length; a line's must be
    /// within its bounds.
    pub fn footprint(&self, turned: bool, length: Option<u32>) -> Result<(u32, u32), String> {
        let (width, height) = match (self.shape, length) {
            (StructureShape::Fixed { width, height }, None) => (width, height),
            (StructureShape::Fixed { .. }, Some(_)) => {
                return Err(format!("{} has a fixed size", self.name));
            }
            (
                StructureShape::Line {
                    thickness,
                    length: bounds,
                },
                length,
            ) => {
                let l = length.unwrap_or(bounds.default);
                if !(bounds.min..=bounds.max).contains(&l) {
                    return Err(format!(
                        "{}: {} to {} cells long",
                        self.name, bounds.min, bounds.max
                    ));
                }
                (l, thickness)
            }
        };
        Ok(if turned {
            (height, width)
        } else {
            (width, height)
        })
    }

    /// What `area` of it costs: the price of a piece, or of a line that long (its longer
    /// side).
    pub fn cost_of(&self, area: CellRect) -> u32 {
        match self.shape {
            StructureShape::Fixed { .. } => self.cost,
            StructureShape::Line { .. } => {
                let long = (area.max.x - area.min.x + 1).max(area.max.y - area.min.y + 1);
                self.cost.saturating_mul(long)
            }
        }
    }

    /// The pieces `area` stands as: itself for a fixed shape; for a line, pieces of the
    /// default length along its longer side, the last one shorter (a rest under the
    /// shortest length joins the piece before it).
    pub fn pieces(&self, area: CellRect) -> Vec<CellRect> {
        let StructureShape::Line { length, .. } = self.shape else {
            return vec![area];
        };
        let step = length.default.max(1);
        let rest = |p: &CellRect| (p.max.x - p.min.x).max(p.max.y - p.min.y) + 1;
        let along_x = area.max.x - area.min.x >= area.max.y - area.min.y;
        let (start, end) = if along_x {
            (area.min.x, area.max.x)
        } else {
            (area.min.y, area.max.y)
        };
        let mut pieces = Vec::new();
        let mut from = start;
        while from <= end {
            let to = (from + step - 1).min(end);
            pieces.push(if along_x {
                CellRect {
                    min: Cell {
                        x: from,
                        y: area.min.y,
                    },
                    max: Cell {
                        x: to,
                        y: area.max.y,
                    },
                }
            } else {
                CellRect {
                    min: Cell {
                        x: area.min.x,
                        y: from,
                    },
                    max: Cell {
                        x: area.max.x,
                        y: to,
                    },
                }
            });
            from = to + 1;
        }
        if pieces.len() > 1 && pieces.last().is_some_and(|p| rest(p) < length.min) {
            let last = pieces.pop().expect("more than one");
            if let Some(before) = pieces.last_mut() {
                before.max = last.max;
            }
        }
        pieces
    }

    /// The ground it makes, if it changes the ground.
    pub fn ground(&self) -> Option<GroundKind> {
        match self.effect {
            StructureEffect::Ground { ground, .. } => Some(ground),
            StructureEffect::Mines(_) => None,
        }
    }

    /// Its mines, if it's a minefield.
    pub fn mines(&self) -> Option<&Mines> {
        match &self.effect {
            StructureEffect::Mines(m) => Some(m),
            StructureEffect::Ground { .. } => None,
        }
    }
}

//! A validated structure: its footprint (a fixed size, or a line drawn between two cells),
//! its price, the ground it may stand on and what it does.

use super::{BaseDef, BlastDef, LineLength};
use crate::core::clock::Duration;
use crate::core::grid::{Cell, CellRect};
use crate::core::ids::MovementClassId;
use crate::core::line::{line_cells, line_length};
use crate::core::math::Scalar;
use crate::map::Footprint;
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
    /// Soldier-ticks of work per cell to build it during the assault; none if it can't be.
    pub work: Option<Duration>,
    /// How far it sees for its side once it stands, m (an observation post); none if it
    /// doesn't.
    pub sight: Option<Scalar>,
    /// How far its air search radar tracks enemy aircraft and cues its side's AA, m (plan
    /// M19); none if it has none.
    pub radar: Option<Scalar>,
    /// What kind of base it is, if its side's reinforcements come from it (plan M24).
    pub base: Option<BaseDef>,
}

/// A structure's footprint in cells, unturned, validated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureShape {
    Fixed {
        width: u32,
        height: u32,
    },
    /// One cell thick, drawn between two cells at any angle; stands as pieces of
    /// `length.default` cells.
    Line {
        length: LineLength,
    },
}

/// What a structure does, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StructureEffect {
    /// Its cells become this ground (`Sandbags`, `Roadblock`, `Trench`, `Post`, …). Blasts
    /// wear down its `hp`; with a `channel`, a blast landing on it runs along it; a soldier of
    /// a class in `crushed_by` standing on a piece flattens it (barbed wire under a vehicle).
    Ground {
        ground: GroundKind,
        hp: Scalar,
        channel: Option<Channel>,
        stand: Stand,
        crushed_by: ClassSet,
    },
    Mines(Mines),
}

/// Where a soldier taking cover in a structure stands, validated.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stand {
    /// In the middle of its cell (a trench).
    #[default]
    In,
    /// Behind its line, on his own home's side, `distance` m from the line's middle.
    Behind { distance: Scalar },
}

/// How a blast runs along a line structure, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Channel {
    /// m.
    pub reach: Scalar,
    pub carry: Scalar,
    /// The sharpest turn it runs on through, degrees.
    pub turn: Scalar,
    /// Its cosine: a joint whose directions' dot product is at least this passes the blast.
    pub min_cos: Scalar,
}

/// A minefield's mines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mines {
    pub charges: u32,
    /// Chance per tick that one enemy soldier standing in the field sets one off.
    pub chance: Scalar,
    /// The movement classes whose soldiers set them off.
    pub triggered_by: ClassSet,
    pub blast: BlastDef,
}

/// A set of movement classes (at most 256, as `MovementClassId` is a byte).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClassSet([u64; 4]);

impl ClassSet {
    pub fn insert(&mut self, class: MovementClassId) {
        let i = usize::from(class.0);
        self.0[i / 64] |= 1 << (i % 64);
    }

    pub fn contains(&self, class: MovementClassId) -> bool {
        let i = usize::from(class.0);
        self.0[i / 64] & (1 << (i % 64)) != 0
    }

    /// Its classes, in id order.
    pub fn iter(&self) -> impl Iterator<Item = MovementClassId> + '_ {
        (0..=u8::MAX)
            .map(MovementClassId)
            .filter(|&c| self.contains(c))
    }
}

impl Mines {
    /// Whether a soldier of this movement class sets them off.
    pub fn triggered_by(&self, class: MovementClassId) -> bool {
        self.triggered_by.contains(class)
    }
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

    /// Its footprint in cells, `(width, height)`, turned 90° or not: a fixed shape's size, a
    /// line's default length (one cell thick).
    pub fn size(&self, turned: bool) -> (u32, u32) {
        let (width, height) = match self.shape {
            StructureShape::Fixed { width, height } => (width, height),
            StructureShape::Line { length } => (length.default, 1),
        };
        if turned {
            (height, width)
        } else {
            (width, height)
        }
    }

    /// A fixed shape placed with its top-left cell at `at`, turned 90° or not.
    pub fn piece_at(&self, at: Cell, turned: bool) -> Result<Footprint, String> {
        let StructureShape::Fixed { .. } = self.shape else {
            return Err(format!("{} is drawn as a line", self.name));
        };
        let (width, height) = self.size(turned);
        Ok(Footprint::Rect(CellRect {
            min: at,
            max: Cell {
                x: at.x + width - 1,
                y: at.y + height - 1,
            },
        }))
    }

    /// A line drawn from the cell `from` to the cell `to`, within its bounds of length.
    pub fn line(&self, from: Cell, to: Cell) -> Result<Footprint, String> {
        let StructureShape::Line { length: bounds } = self.shape else {
            return Err(format!("{} has a fixed size", self.name));
        };
        if !(bounds.min..=bounds.max).contains(&line_length(from, to)) {
            return Err(format!(
                "{}: {} to {} cells long",
                self.name, bounds.min, bounds.max
            ));
        }
        Ok(Footprint::line(from, to))
    }

    /// What it costs to stand on `footprint`: the price of a piece, or of a line as long as
    /// that piece of it.
    pub fn cost_of(&self, footprint: &Footprint) -> u32 {
        match self.shape {
            StructureShape::Fixed { .. } => self.cost,
            StructureShape::Line { .. } => self.cost.saturating_mul(self.length_of(footprint)),
        }
    }

    /// How long a piece is, in cells of length (a slanted line has more cells than length).
    fn length_of(&self, footprint: &Footprint) -> u32 {
        let &Footprint::Line { from, to, .. } = footprint else {
            return 1;
        };
        if *footprint == Footprint::line(from, to) {
            return line_length(from, to);
        }
        self.pieces(Footprint::line(from, to))
            .into_iter()
            .find(|(p, _)| p == footprint)
            .map_or(1, |(_, length)| length)
    }

    /// The pieces a whole line stands as, each with its length: pieces of the default length,
    /// the last one shorter (a rest under the shortest length joins the piece before it). A
    /// fixed shape is its own one piece.
    pub fn pieces(&self, whole: Footprint) -> Vec<(Footprint, u32)> {
        let (StructureShape::Line { length }, Footprint::Line { from, to, .. }) =
            (self.shape, whole)
        else {
            return vec![(whole, 1)];
        };
        let total = line_length(from, to);
        let step = length.default.max(1);
        // Runs of length, as (first, last) in cells of length from `from`.
        let mut runs: Vec<(u32, u32)> = Vec::new();
        let mut start = 0;
        while start < total {
            let end = (start + step - 1).min(total - 1);
            runs.push((start, end));
            start = end + 1;
        }
        if runs.len() > 1 && runs.last().is_some_and(|&(a, b)| b - a + 1 < length.min) {
            let (_, end) = runs.pop().expect("more than one");
            if let Some(before) = runs.last_mut() {
                before.1 = end;
            }
        }
        // A cell of length is one or more cells of the line (a slanted line has more): the
        // last cell of each run is where its share of the line ends.
        let n = u32::try_from(line_cells(from, to).len()).expect("lines are short");
        let cell_of = |l: u32| {
            if total <= 1 {
                0
            } else {
                u32::try_from(u64::from(l) * u64::from(n - 1) / u64::from(total - 1))
                    .expect("below n")
            }
        };
        let mut first = 0;
        runs.iter()
            .enumerate()
            .map(|(i, &(a, b))| {
                let last = if i + 1 == runs.len() {
                    n - 1
                } else {
                    cell_of(b)
                };
                let piece = Footprint::Line {
                    from,
                    to,
                    first: u16::try_from(first).expect("lines are short"),
                    last: u16::try_from(last).expect("lines are short"),
                };
                first = last + 1;
                (piece, b - a + 1)
            })
            .collect()
    }

    /// The ground it makes, if it changes the ground.
    pub fn ground(&self) -> Option<GroundKind> {
        match self.effect {
            StructureEffect::Ground { ground, .. } => Some(ground),
            StructureEffect::Mines(_) => None,
        }
    }

    /// How a blast runs along it, if it carries one.
    pub fn channel(&self) -> Option<&Channel> {
        match &self.effect {
            StructureEffect::Ground { channel, .. } => channel.as_ref(),
            StructureEffect::Mines(_) => None,
        }
    }

    /// Where a soldier taking cover in it stands, if it changes the ground.
    pub fn stand(&self) -> Option<Stand> {
        match self.effect {
            StructureEffect::Ground { stand, .. } => Some(stand),
            StructureEffect::Mines(_) => None,
        }
    }

    /// Its hit points, if blasts wear it down (not a minefield's: mines have none).
    pub fn hp(&self) -> Option<Scalar> {
        match self.effect {
            StructureEffect::Ground { hp, .. } => Some(hp),
            StructureEffect::Mines(_) => None,
        }
    }

    /// Whether a soldier of this movement class flattens it by standing on it.
    pub fn crushed_by(&self, class: MovementClassId) -> bool {
        match self.effect {
            StructureEffect::Ground { crushed_by, .. } => crushed_by.contains(class),
            StructureEffect::Mines(_) => false,
        }
    }

    /// Whether it's a command post.
    pub fn command_post(&self) -> bool {
        self.base == Some(BaseDef::Command)
    }

    /// Its mines, if it's a minefield.
    pub fn mines(&self) -> Option<&Mines> {
        match &self.effect {
            StructureEffect::Mines(m) => Some(m),
            StructureEffect::Ground { .. } => None,
        }
    }
}

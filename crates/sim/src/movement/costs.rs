//! Integer step costs per kind of ground, for one movement class on one map.
//!
//! Costs are small bounded integers, so flow fields can be built with a bucket queue and
//! compared exactly on every target. An orthogonal step out of a cell costs
//! `round(cost × cellSize × 10)`, a diagonal one `round(cost × cellSize × 14.142)`. The
//! coarse unit keeps the bucket ring small (a 2 m open cell is 20), which makes builds
//! faster; the diagonal-to-orthogonal ratio stays within 1 % of √2.

use crate::content::MovementClass;
use crate::core::math::Scalar;
use crate::map::GroundKind;

const ORTHOGONAL: Scalar = 10.0;
const DIAGONAL: Scalar = 14.142;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepCosts {
    orthogonal: [Option<u32>; GroundKind::COUNT],
    diagonal: [Option<u32>; GroundKind::COUNT],
}

impl StepCosts {
    pub fn new(class: &MovementClass, cell_size: Scalar) -> StepCosts {
        let step = |kind: GroundKind, scale: Scalar| {
            // `as` rounds toward zero after the + 0.5, identically on every target.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            class
                .cost(kind)
                .map(|c| ((c * cell_size * scale + 0.5) as u32).max(1))
        };
        StepCosts {
            orthogonal: GroundKind::ALL.map(|k| step(k, ORTHOGONAL)),
            diagonal: GroundKind::ALL.map(|k| step(k, DIAGONAL)),
        }
    }

    /// The cost of one step out of a cell of `kind`, or `None` if the class can't be there.
    pub fn step(&self, kind: GroundKind, diagonal: bool) -> Option<u32> {
        if diagonal {
            self.diagonal[kind.index()]
        } else {
            self.orthogonal[kind.index()]
        }
    }

    pub fn passable(&self, kind: GroundKind) -> bool {
        self.orthogonal[kind.index()].is_some()
    }

    /// The largest single step: sizes the bucket queue.
    pub fn max_step(&self) -> u32 {
        self.diagonal.iter().flatten().copied().max().unwrap_or(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::shipped_content;

    #[test]
    fn costs_scale_with_the_cell_size_and_diagonals() {
        let content = shipped_content();
        let foot = StepCosts::new(content.class(crate::core::ids::MovementClassId(0)), 2.0);
        assert_eq!(foot.step(GroundKind::Open, false), Some(20));
        assert_eq!(foot.step(GroundKind::Open, true), Some(28));
        assert_eq!(foot.step(GroundKind::Forest, false), Some(28));
        assert_eq!(foot.step(GroundKind::Ford, true), Some(71));
        assert_eq!(foot.step(GroundKind::Water, false), None);
        // The dearest step on foot: diagonally through barbed wire (5 × 20 × √2).
        assert_eq!(foot.step(GroundKind::BarbedWire, true), Some(141));
        assert_eq!(foot.max_step(), 141);
        assert!(!foot.passable(GroundKind::Building));
    }
}

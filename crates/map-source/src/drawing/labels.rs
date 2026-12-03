//! Placing text so no two labels overlap. Labels are placed in the order they're asked for,
//! which is their priority: text along a line takes the straightest free spot, or none.

use super::Figure;
use crate::polyline::label_candidates;
use crate::source::Point;
use crate::style::LabelStyle;

/// How wide text is for its size, roughly.
const CHAR_WIDTH: f64 = 0.6;

#[derive(Default)]
pub struct Labels {
    figures: Vec<Figure>,
    /// The boxes the placed labels cover: min x, min y, max x, max y.
    taken: Vec<[f64; 4]>,
}

impl Labels {
    /// `text` at `at`, whether or not it overlaps what's there.
    pub fn put(&mut self, text: &str, at: Point, angle: f64, style: &LabelStyle) {
        let shown = shown(text, style);
        self.taken.push(bounds(&shown, at, angle, style));
        self.figures.push(Figure::Text {
            text: shown,
            at,
            angle,
            size: style.size,
            color: style.color.clone(),
            halo: style.halo.clone(),
        });
    }

    /// `text` along a line, once per `spacing` of it, where it fits and nothing else is.
    pub fn along(&mut self, text: &str, line: &[Point], closed: bool, style: &LabelStyle) {
        let shown = shown(text, style);
        let width = text_width(&shown, style);
        for part in label_candidates(line, closed, width, style.spacing) {
            let free = part
                .into_iter()
                .find(|&(at, angle)| !self.overlaps(bounds(&shown, at, angle, style)));
            if let Some((at, angle)) = free {
                self.put(text, at, angle, style);
            }
        }
    }

    fn overlaps(&self, b: [f64; 4]) -> bool {
        self.taken
            .iter()
            .any(|t| b[0] < t[2] && t[0] < b[2] && b[1] < t[3] && t[1] < b[3])
    }

    pub fn into_figures(self) -> Vec<Figure> {
        self.figures
    }
}

fn shown(text: &str, style: &LabelStyle) -> String {
    if style.uppercase {
        text.to_uppercase()
    } else {
        text.to_owned()
    }
}

#[allow(clippy::cast_precision_loss)] // a name of a few letters
fn text_width(text: &str, style: &LabelStyle) -> f64 {
    text.chars().count() as f64 * style.size * CHAR_WIDTH
}

/// The box a label covers, its halo included, turned by `angle` degrees.
fn bounds(text: &str, at: Point, angle: f64, style: &LabelStyle) -> [f64; 4] {
    let halo = style.halo.as_ref().map_or(0.0, |h| h.width);
    let (w, h) = (
        text_width(text, style) + 2.0 * halo,
        style.size + 2.0 * halo,
    );
    let (sin, cos) = (
        libm::sin(angle.to_radians()).abs(),
        libm::cos(angle.to_radians()).abs(),
    );
    let (ex, ey) = (
        f64::midpoint(cos * w, sin * h),
        f64::midpoint(sin * w, cos * h),
    );
    [at[0] - ex, at[1] - ey, at[0] + ex, at[1] + ey]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> LabelStyle {
        LabelStyle {
            size: 4.0,
            color: "#000000".into(),
            halo: None,
            uppercase: false,
            spacing: f64::INFINITY,
        }
    }

    #[test]
    fn a_label_along_a_line_moves_off_one_already_there() {
        let mut labels = Labels::default();
        labels.put("Town", [50.0, 0.0], 0.0, &style());
        labels.along("Road", &[[0.0, 0.0], [100.0, 0.0]], false, &style());
        let figures = labels.into_figures();
        assert_eq!(figures.len(), 2);
        let Figure::Text { at, .. } = &figures[1] else {
            panic!()
        };
        assert!(
            (at[0] - 50.0).abs() >= 4.0 * 4.0 * CHAR_WIDTH,
            "{at:?} overlaps Town"
        );
    }

    #[test]
    fn a_label_with_no_free_spot_is_left_out() {
        let mut labels = Labels::default();
        labels.put("A very long name across it all", [10.0, 0.0], 0.0, &style());
        labels.along("Lane", &[[0.0, 0.0], [20.0, 0.0]], false, &style());
        assert_eq!(labels.into_figures().len(), 1);
    }
}

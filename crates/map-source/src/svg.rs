//! A drawing as SVG, in meters: the map's own `content/maps/<name>.svg` (minimap, mission
//! cards) and the previews `harness map preview` renders. Only paints the figures it's given.

use std::fmt::Write as _;

use crate::drawing::{Drawing, Figure};
use crate::source::Point;

/// The font labels are set in (bundled as `content/fonts/NotoSans-Regular.ttf`).
pub const FONT: &str = "Noto Sans";

/// The part of the map to show, in meters, and how many pixels a meter becomes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

/// The map's own SVG (`content/maps/<name>.svg`): the whole drawing, a pixel a meter.
pub fn map_svg(drawing: &Drawing) -> String {
    let view = View {
        x: 0.0,
        y: 0.0,
        width: drawing.width,
        height: drawing.height,
        scale: 1.0,
    };
    svg(
        &[&drawing.ground, &drawing.structures, &drawing.labels],
        &drawing.background,
        &view,
    )
}

/// An SVG of `layers`, bottom first, over `background`.
pub fn svg(layers: &[&[Figure]], background: &str, view: &View) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" width="{}" height="{}">"#,
        view.x,
        view.y,
        view.width,
        view.height,
        view.width * view.scale,
        view.height * view.scale
    );
    let _ = writeln!(
        out,
        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#,
        view.x,
        view.y,
        view.width,
        view.height,
        attr(background)
    );
    for figure in layers.iter().flat_map(|l| l.iter()) {
        figure_svg(&mut out, figure);
    }
    out.push_str("</svg>\n");
    out
}

fn figure_svg(out: &mut String, figure: &Figure) {
    match figure {
        Figure::Fill {
            points,
            color,
            alpha,
        } => {
            let _ = writeln!(
                out,
                r#"<path d="{}" fill="{}"{}/>"#,
                path(points, true),
                attr(color),
                opacity("fill-opacity", *alpha)
            );
        }
        Figure::Stroke {
            points,
            closed,
            width,
            color,
            alpha,
            dash,
        } => {
            let cap = if dash.is_empty() { "round" } else { "butt" };
            let dashes = if dash.is_empty() {
                String::new()
            } else {
                let list: Vec<String> = dash.iter().map(ToString::to_string).collect();
                format!(r#" stroke-dasharray="{}""#, list.join(" "))
            };
            let _ = writeln!(
                out,
                r#"<path d="{}" fill="none" stroke="{}" stroke-width="{width}" stroke-linecap="{cap}" stroke-linejoin="round"{dashes}{}/>"#,
                path(points, *closed),
                attr(color),
                opacity("stroke-opacity", *alpha)
            );
        }
        Figure::Text {
            text,
            at,
            angle,
            size,
            color,
            halo,
        } => {
            let [x, y] = *at;
            let turn = if *angle == 0.0 {
                String::new()
            } else {
                format!(r#" transform="rotate({angle} {x} {y})""#)
            };
            let outline = halo.as_ref().map_or_else(String::new, |h| {
                format!(
                    r#" stroke="{}" stroke-width="{}" stroke-linejoin="round" paint-order="stroke""#,
                    attr(&h.color),
                    2.0 * h.width
                )
            });
            let _ = writeln!(
                out,
                r#"<text x="{x}" y="{y}"{turn} font-family="{FONT}" font-size="{size}" fill="{}" text-anchor="middle" dominant-baseline="central"{outline}>{}</text>"#,
                attr(color),
                escape(text)
            );
        }
    }
}

/// `M x y L x y … [Z]`
fn path(points: &[Point], closed: bool) -> String {
    let mut d = String::new();
    for (i, p) in points.iter().enumerate() {
        let _ = write!(d, "{}{} {}", if i == 0 { "M" } else { " L" }, p[0], p[1]);
    }
    if closed {
        d.push_str(" Z");
    }
    d
}

fn opacity(name: &str, alpha: f64) -> String {
    if alpha >= 1.0 {
        String::new()
    } else {
        format!(r#" {name}="{alpha}""#)
    }
}

fn attr(value: &str) -> String {
    escape(value).replace('"', "&quot;")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Halo;

    const VIEW: View = View {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 50.0,
        scale: 2.0,
    };

    #[test]
    fn figures_become_paths_and_text() {
        let figures = [
            Figure::Fill {
                points: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 5.5]],
                color: "#c0d897".into(),
                alpha: 0.45,
            },
            Figure::Stroke {
                points: vec![[0.0, 1.0], [20.0, 1.0]],
                closed: false,
                width: 1.5,
                color: "#f7f7f7".into(),
                alpha: 1.0,
                dash: vec![1.5, 1.5],
            },
            Figure::Text {
                text: "Mill & Co <1>".into(),
                at: [50.0, 25.0],
                angle: -30.0,
                size: 4.0,
                color: "#404040".into(),
                halo: Some(Halo {
                    color: "#ffffff".into(),
                    width: 0.5,
                }),
            },
        ];
        let svg = svg(&[&figures], "#e8e5d8", &VIEW);
        assert!(svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50" width="200" height="100">"#));
        assert!(
            svg.contains(
                r##"<path d="M0 0 L10 0 L10 5.5 Z" fill="#c0d897" fill-opacity="0.45"/>"##
            ),
            "{svg}"
        );
        assert!(
            svg.contains(
                r#"stroke-linecap="butt" stroke-linejoin="round" stroke-dasharray="1.5 1.5"/>"#
            ),
            "{svg}"
        );
        assert!(svg.contains(r#"transform="rotate(-30 50 25)""#), "{svg}");
        assert!(svg.contains(r#"stroke-width="1" stroke-linejoin="round" paint-order="stroke">Mill &amp; Co &lt;1&gt;</text>"#), "{svg}");
        assert!(svg.ends_with("</svg>\n"));
    }

    #[test]
    fn a_view_crops_and_scales() {
        let view = View {
            x: 10.0,
            y: 20.0,
            width: 30.0,
            height: 15.0,
            scale: 4.0,
        };
        let svg = svg(&[], "#000000", &view);
        assert!(
            svg.contains(r#"viewBox="10 20 30 15" width="120" height="60""#),
            "{svg}"
        );
    }
}

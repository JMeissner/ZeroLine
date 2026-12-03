//! A source as the file people and Claude read: the map's own fields one per line, each
//! feature on a line of its own, and whole meters without a trailing `.0`.

use serde::Serialize;
use serde_json::ser::Formatter;

use crate::source::MapSource;

/// The text of `maps-src/<name>.map.json` for `source`, with a trailing newline.
pub fn source_json(source: &MapSource) -> String {
    let mut out = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, Layout::default());
    source
        .serialize(&mut serializer)
        .expect("a MapSource always serializes");
    let mut text = String::from_utf8(out).expect("serde_json writes UTF-8");
    text.push('\n');
    text
}

/// Depth 1 is the map's own object, depth 2 its lists (one feature per line); everything
/// deeper is written on one line with a space after each comma and colon.
#[derive(Default)]
struct Layout {
    depth: usize,
    /// Whether the open list at depth 2 has items, so its `]` goes on a line of its own.
    items: bool,
}

impl Formatter for Layout {
    fn begin_object<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.depth += 1;
        w.write_all(b"{")
    }

    fn end_object<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.depth -= 1;
        w.write_all(if self.depth == 0 { b"\n}" } else { b" }" })
    }

    fn begin_object_key<W: ?Sized + std::io::Write>(
        &mut self,
        w: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        match (self.depth, first) {
            (1, true) => w.write_all(b"\n  "),
            (1, false) => w.write_all(b",\n  "),
            (_, true) => w.write_all(b" "),
            (_, false) => w.write_all(b", "),
        }
    }

    fn begin_object_value<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        w.write_all(b": ")
    }

    fn begin_array<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.depth += 1;
        if self.depth == 2 {
            self.items = false;
        }
        w.write_all(b"[")
    }

    fn end_array<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        self.depth -= 1;
        if self.depth == 1 && self.items {
            w.write_all(b"\n  ]")
        } else {
            w.write_all(b"]")
        }
    }

    fn begin_array_value<W: ?Sized + std::io::Write>(
        &mut self,
        w: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        if self.depth == 2 {
            self.items = true;
            return w.write_all(if first { b"\n    " } else { b",\n    " });
        }
        if first { Ok(()) } else { w.write_all(b", ") }
    }

    #[allow(clippy::cast_possible_truncation)] // only whole values well inside i64
    fn write_f64<W: ?Sized + std::io::Write>(
        &mut self,
        w: &mut W,
        value: f64,
    ) -> std::io::Result<()> {
        if value.fract() == 0.0 && value.abs() < 1e15 {
            write!(w, "{}", value as i64)
        } else {
            serde_json::ser::CompactFormatter.write_f64(w, value)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_source_reads_back_the_same_and_looks_like_the_fixture() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps/small.map.json");
        let source = crate::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let text = source_json(&source);
        assert_eq!(crate::parse(&text).unwrap(), source);
        assert!(
            text.starts_with("{\n  \"format\": 1,\n  \"name\": \"Small\",\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "\n    { \"id\": \"b1\", \"name\": \"House\", \"rect\": [10, 10, 6, 6], \"angle\": 0 },\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("\"size\": { \"width\": 80, \"height\": 48 },"),
            "{text}"
        );
        assert!(text.ends_with("\n  ]\n}\n"), "{text}");
    }

    #[test]
    fn fractions_keep_their_digits_and_empty_lists_stay_on_one_line() {
        let mut source = crate::parse(
            r#"{ "format": 1, "name": "M", "cellSize": 2, "size": { "width": 10, "height": 10 } }"#,
        )
        .unwrap();
        source.elevation = 99.5;
        let text = source_json(&source);
        assert!(text.contains("\"elevation\": 99.5,"), "{text}");
        assert!(text.contains("\"areas\": [],"), "{text}");
        assert_eq!(crate::parse(&text).unwrap(), source);
    }
}

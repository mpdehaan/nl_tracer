//! Repetition: one object description that stands for many (`grid:`). Each
//! copy comes out as an ordinary object description, read like any other.

use crate::node::Node;
use crate::report::{Kind, Report};
use crate::units;

/// Keys a grid item uses itself; every other key is copied to each cell.
const GRID_KEYS: &[&str] = &["grid", "of", "color", "colour", "cells", "at", "name"];

/// Center-to-center spacing as a multiple of a member's size, when only one
/// of the two is given (example 01: 0.4 m spheres, 1 m apart).
const SPACING_PER_SIZE: f64 = 2.5;
/// Spacing when neither is given.
const TYPICAL_SPACING: f64 = 1.0;
/// The spacing of a grid whose spacing is not given: from its members' size
/// when that is given.
pub(crate) fn spacing_for(size: Option<f64>) -> f64 {
    size.map_or(TYPICAL_SPACING, |s| s * SPACING_PER_SIZE)
}

/// The size of a grid's members whose size is not given: from the spacing.
pub(crate) fn member_size(spacing: Option<f64>) -> f64 {
    spacing.unwrap_or(TYPICAL_SPACING) / SPACING_PER_SIZE
}

/// Keys that give a member's size.
const SIZE_KEYS: &[&str] = &["size", "radius", "diameter", "width", "height", "depth"];

/// Rows run from the back (row 1, farthest from a camera looking toward −z)
/// to the front; columns from left to right.
struct Layout {
    rows: usize,
    columns: usize,
    /// Spacing between columns (x) and rows (z), center to center, when given.
    spacing: Option<(f64, f64)>,
}

/// When `fields` describe a grid, the description of every cell (its report
/// path and fields), in row order. `None` when there is no `grid:` key.
pub fn expand_grid(
    fields: &[(String, Node)],
    path: &str,
    r: &mut Report,
) -> Option<Vec<(String, Node)>> {
    let grid = fields.iter().find(|(k, _)| k == "grid").map(|(_, v)| v)?;
    let here = |k: &str| format!("{path}.{k}");
    let layout = read_layout(grid, &here("grid"), r)?;
    let get = |k: &str| fields.iter().find(|(key, _)| key == k).map(|(_, v)| v);

    let description = get("of").and_then(Node::as_str).unwrap_or("").to_string();
    let base = get("name")
        .and_then(Node::as_str)
        .map(str::to_string)
        .or_else(|| description.split_whitespace().last().map(str::to_string))
        .unwrap_or_else(|| "cell".into());
    let colors: Vec<Node> = match get("color").or_else(|| get("colour")) {
        Some(Node::List(c)) if !c.is_empty() => c.clone(),
        Some(single) => vec![single.clone()],
        None => Vec::new(),
    };
    let (cx, cy, cz) = match get("at").map(units::parse_point) {
        Some(Ok(p)) => p,
        Some(Err(e)) => {
            r.push(Kind::Error, here("at"), e);
            (0.0, None, 0.0)
        }
        None => (0.0, None, 0.0),
    };
    let overrides = read_cells(get("cells"), &layout, &here("cells"), r);
    let mut shared: Vec<(String, Node)> = fields
        .iter()
        .filter(|(k, _)| !GRID_KEYS.contains(&k.as_str()))
        .cloned()
        .collect();
    // Size and spacing: each follows from the other when only one is given.
    let size = get("size")
        .and_then(|v| units::parse_size(v).ok())
        .map(|s| s.x.max(s.z));
    // "small sphere" says its size in words.
    let has_size = size.is_some()
        || SIZE_KEYS.iter().any(|k| get(k).is_some())
        || crate::phrase::read(&description).scale.is_some();
    let spacing = match (layout.spacing, size) {
        (Some(s), _) => s,
        (None, Some(size)) => {
            let s = size * SPACING_PER_SIZE;
            r.push(
                Kind::Invented,
                here("grid.spacing"),
                format!("{s:.2} m between cells ({SPACING_PER_SIZE} times their size)"),
            );
            (s, s)
        }
        (None, None) => {
            r.push(
                Kind::Invented,
                here("grid.spacing"),
                format!("{TYPICAL_SPACING} m between cells"),
            );
            (TYPICAL_SPACING, TYPICAL_SPACING)
        }
    };
    if !has_size {
        let size = member_size(Some(spacing.0.min(spacing.1)));
        r.push(
            Kind::Invented,
            here("size"),
            format!("each {size:.2} m across (the spacing over {SPACING_PER_SIZE})"),
        );
        shared.push(("size".into(), Node::Num(size)));
    }

    let mut cells = Vec::with_capacity(layout.rows * layout.columns);
    for row in 1..=layout.rows {
        for column in 1..=layout.columns {
            let offset =
                |i: usize, n: usize, step: f64| (i as f64 - 1.0 - (n as f64 - 1.0) / 2.0) * step;
            let x = cx + offset(column, layout.columns, spacing.0);
            let z = cz + offset(row, layout.rows, spacing.1);
            let mut cell = vec![(
                "name".to_string(),
                Node::Str(format!("{base} {row},{column}")),
            )];
            let mut is = description.clone();
            if !colors.is_empty() {
                // Alternates like a checkerboard: neighbors in rows and columns differ.
                cell.push((
                    "color".into(),
                    colors[(row + column) % colors.len()].clone(),
                ));
            }
            cell.extend(shared.iter().cloned());
            let at = match cy {
                Some(y) => vec![Node::Num(x), Node::Num(y), Node::Num(z)],
                None => vec![Node::Num(x), Node::Num(z)],
            };
            cell.push(("at".into(), Node::List(at)));
            if let Some(extra) = overrides.iter().find(|o| o.0 == (row, column)) {
                for (k, v) in &extra.1 {
                    if k == "is" {
                        // "gold" on a sphere cell: a gold sphere, not a shapeless
                        // gold thing, and gold rather than the alternating color.
                        is = format!("{} {is}", v.as_str().unwrap_or_default());
                        cell.retain(|(key, _)| key != "color");
                    } else {
                        cell.retain(|(key, _)| key != k);
                        cell.push((k.clone(), v.clone()));
                    }
                }
            }
            if !is.trim().is_empty() {
                cell.insert(1, ("is".into(), Node::Str(is.trim().to_string())));
            }
            cells.push((format!("{path}[{row},{column}]"), Node::Map(cell)));
        }
    }
    Some(cells)
}

fn read_layout(grid: &Node, at: &str, r: &mut Report) -> Option<Layout> {
    let Some(entries) = grid.entries() else {
        r.push(Kind::Error, at, "expected { rows:, columns:, spacing: }");
        return None;
    };
    let mut layout = Layout {
        rows: 1,
        columns: 1,
        spacing: None,
    };
    for (k, v) in entries {
        let here = format!("{at}.{k}");
        let count = || {
            v.as_f64()
                .filter(|n| *n >= 1.0 && n.fract() == 0.0)
                .map(|n| n as usize)
        };
        match k.as_str() {
            "rows" => match count() {
                Some(n) => layout.rows = n,
                None => r.push(Kind::Error, here, "expected a whole number of rows"),
            },
            "columns" | "cols" => match count() {
                Some(n) => layout.columns = n,
                None => r.push(Kind::Error, here, "expected a whole number of columns"),
            },
            "spacing" => {
                let read = match v {
                    Node::List(xz) if xz.len() == 2 => units::parse_length(&xz[0])
                        .and_then(|x| units::parse_length(&xz[1]).map(|z| (x, z))),
                    _ => units::parse_length(v).map(|s| (s, s)),
                };
                match read {
                    Ok(s) => layout.spacing = Some(s),
                    Err(e) => r.push(Kind::Error, here, e),
                }
            }
            other => r.push(
                Kind::Unknown,
                here,
                format!("'{other}' is not a grid setting (known: rows, columns, spacing)"),
            ),
        }
    }
    Some(layout)
}

/// One cell's (row, column) and the fields that change it.
type CellChange = ((usize, usize), Vec<(String, Node)>);

/// `cells: { "3,3": { is: gold, scale: 2 } }`: changes to single cells.
fn read_cells(cells: Option<&Node>, layout: &Layout, at: &str, r: &mut Report) -> Vec<CellChange> {
    let Some(entries) = cells.and_then(Node::entries) else {
        if cells.is_some() {
            r.push(Kind::Error, at, "expected cells by \"row,column\"");
        }
        return Vec::new();
    };
    let mut out = Vec::new();
    for (key, v) in entries {
        let here = format!("{at}.{key}");
        let rc: Option<(usize, usize)> = key
            .split_once(',')
            .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
        let fields = match v {
            Node::Map(m) => m.clone(),
            Node::Str(s) => vec![("is".into(), Node::Str(s.clone()))],
            _ => {
                r.push(Kind::Error, &here, "expected a description of the cell");
                continue;
            }
        };
        match rc {
            Some((row, column))
                if (1..=layout.rows).contains(&row) && (1..=layout.columns).contains(&column) =>
            {
                out.push(((row, column), fields));
            }
            Some(_) => r.push(
                Kind::Error,
                here,
                format!(
                    "no such cell in a {} by {} grid",
                    layout.rows, layout.columns
                ),
            ),
            None => r.push(
                Kind::Error,
                here,
                "expected \"row,column\", such as \"3,3\"",
            ),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_fields(src: &str) -> Vec<(String, Node)> {
        crate::node::parse(src).unwrap().entries().unwrap().to_vec()
    }

    #[test]
    fn a_grid_becomes_one_object_per_cell() {
        let mut r = Report::default();
        let f = grid_fields(
            "grid: { rows: 2, columns: 3, spacing: 1 m }\nof: small sphere\ncolor: [red, blue]\n\
             at: [0, 0]\ncells: { \"2,3\": { is: gold, scale: 2 } }\n",
        );
        let cells = expand_grid(&f, "objects[0]", &mut r).unwrap();
        assert_eq!(cells.len(), 6);
        let name = |i: usize| {
            cells[i]
                .1
                .get("name")
                .and_then(Node::as_str)
                .unwrap()
                .to_string()
        };
        assert_eq!(name(0), "sphere 1,1");
        assert_eq!(name(5), "sphere 2,3");
        // Centered on `at`: columns at x = -1, 0, 1; rows at z = -0.5, 0.5.
        assert_eq!(
            cells[0].1.get("at"),
            Some(&Node::List(vec![Node::Num(-1.0), Node::Num(-0.5)]))
        );
        // Checkerboard colors.
        assert_eq!(cells[0].1.get("color"), Some(&Node::Str("red".into())));
        assert_eq!(cells[1].1.get("color"), Some(&Node::Str("blue".into())));
        assert_eq!(cells[3].1.get("color"), Some(&Node::Str("blue".into())));
        // The changed cell keeps its shape.
        assert_eq!(
            cells[5].1.get("is").and_then(Node::as_str),
            Some("gold small sphere")
        );
        assert_eq!(cells[5].1.get("scale"), Some(&Node::Num(2.0)));
        assert_eq!(
            cells[5].1.get("color"),
            None,
            "the cell's own look replaces the alternating color"
        );
        assert!(r.entries.is_empty(), "{r}");
    }

    #[test]
    fn size_and_spacing_follow_from_each_other() {
        let size_of = |src: &str| {
            let mut r = Report::default();
            let cells = expand_grid(&grid_fields(src), "objects[0]", &mut r).unwrap();
            (
                cells[0].1.get("size").cloned(),
                cells[1].1.get("at").cloned(),
                r,
            )
        };
        // Neither given: 1 m apart, 0.4 m across, each reported once.
        let (size, _, r) = size_of("grid: { rows: 2, columns: 2 }\nof: sphere\n");
        assert_eq!(size, Some(Node::Num(0.4)));
        assert_eq!(r.entries.len(), 2, "{r}");
        // Only the size: 2.5 times it apart (columns at x = -0.5, 0.5).
        let (_, at, _) = size_of("grid: { rows: 1, columns: 2 }\nof: sphere\nsize: 0.4\n");
        assert_eq!(at, Some(Node::List(vec![Node::Num(0.5), Node::Num(0.0)])));
    }

    #[test]
    fn bad_cells_and_settings_are_reported() {
        let mut r = Report::default();
        let f = grid_fields(
            "grid: { rows: 2, colums: 2 }\nof: cube\ncells: { \"5,1\": red, \"x\": blue }\n",
        );
        let cells = expand_grid(&f, "objects[0]", &mut r).unwrap();
        assert_eq!(cells.len(), 2);
        assert!(r.of(Kind::Unknown).any(|e| e.message.contains("colums")));
        assert!(
            r.of(Kind::Error)
                .any(|e| e.message.contains("no such cell"))
        );
        assert!(
            r.of(Kind::Error)
                .any(|e| e.message.contains("\"row,column\""))
        );
        assert!(
            r.of(Kind::Invented)
                .any(|e| e.at == "objects[0].grid.spacing")
        );
    }
}

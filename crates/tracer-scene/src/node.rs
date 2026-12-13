//! A small YAML tree, independent of the parser library's types.

use saphyr::{LoadableYamlNode, ScalarOwned, YamlOwned};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Node {
    #[default]
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<Node>),
    /// Keys in document order.
    Map(Vec<(String, Node)>),
}

/// Parses the first YAML document in `src`. An empty file is `Node::Null`.
pub fn parse(src: &str) -> Result<Node, String> {
    let docs = YamlOwned::load_from_str(src).map_err(|e| format!("YAML syntax: {e}"))?;
    Ok(docs.into_iter().next().map(convert).unwrap_or(Node::Null))
}

fn convert(y: YamlOwned) -> Node {
    match y {
        YamlOwned::Value(s) => match s {
            ScalarOwned::Null => Node::Null,
            ScalarOwned::Boolean(b) => Node::Bool(b),
            ScalarOwned::Integer(i) => Node::Num(i as f64),
            ScalarOwned::FloatingPoint(f) => Node::Num(f.into_inner()),
            ScalarOwned::String(s) => Node::Str(s),
        },
        YamlOwned::Representation(s, _, _) => Node::Str(s),
        YamlOwned::Sequence(v) => Node::List(v.into_iter().map(convert).collect()),
        YamlOwned::Mapping(m) => Node::Map(
            m.into_iter()
                .map(|(k, v)| {
                    let key = match convert(k) {
                        Node::Str(s) => s,
                        Node::Num(n) => n.to_string(),
                        Node::Bool(b) => b.to_string(),
                        other => format!("{other:?}"),
                    };
                    (key, convert(v))
                })
                .collect(),
        ),
        YamlOwned::Tagged(_, inner) => convert(*inner),
        YamlOwned::Alias(_) | YamlOwned::BadValue => Node::Null,
    }
}

impl Node {
    pub fn kind(&self) -> &'static str {
        match self {
            Node::Null => "nothing",
            Node::Bool(_) => "true/false",
            Node::Num(_) => "a number",
            Node::Str(_) => "text",
            Node::List(_) => "a list",
            Node::Map(_) => "a set of keys",
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Node::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Node::Num(n) => Some(*n),
            Node::Str(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn entries(&self) -> Option<&[(String, Node)]> {
        match self {
            Node::Map(m) => Some(m),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Node> {
        self.entries()?
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }
}

/// Flow-style YAML on one line: `{name: cube, at: [3, 0.5, 0]}`.
impl Node {
    /// A map with keys in the order given.
    pub fn map<'a>(entries: impl IntoIterator<Item = (&'a str, Node)>) -> Node {
        Node::Map(
            entries
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        )
    }

    /// A list of numbers, such as a position.
    pub fn nums(values: &[f64]) -> Node {
        Node::List(values.iter().map(|&v| Node::Num(v)).collect())
    }

    /// As a YAML file a person would write: maps and lists of maps in block
    /// style, short lists and maps of plain values in flow style, text with
    /// line breaks as a `|` block.
    pub fn to_yaml(&self) -> String {
        let mut out = String::new();
        self.write_block(0, &mut out);
        out
    }

    fn is_flat(&self) -> bool {
        match self {
            Node::List(items) => items
                .iter()
                .all(|i| !matches!(i, Node::List(_) | Node::Map(_))),
            Node::Map(entries) => entries
                .iter()
                .all(|(_, v)| v.is_flat() && !matches!(v, Node::Str(s) if s.contains('\n'))),
            Node::Str(s) => !s.contains('\n'),
            _ => true,
        }
    }

    /// Writes `self` as the value after a key or a list dash, at `indent`.
    fn write_value(&self, indent: usize, out: &mut String) {
        match self {
            Node::Str(s) if s.contains('\n') => {
                // `|-` keeps no final line break; `|` keeps one.
                out.push_str(if s.ends_with('\n') { " |\n" } else { " |-\n" });
                for line in s.trim_end().lines() {
                    out.push_str(&format!("{}{line}\n", "  ".repeat(indent + 1)));
                }
            }
            Node::Map(entries) if !entries.is_empty() && !self.is_flat() => {
                out.push('\n');
                self.write_block(indent + 1, out);
            }
            Node::List(items) if !items.is_empty() && !self.is_flat() => {
                out.push('\n');
                self.write_block(indent + 1, out);
            }
            flat => out.push_str(&format!(" {flat}\n")),
        }
    }

    fn write_block(&self, indent: usize, out: &mut String) {
        let pad = "  ".repeat(indent);
        match self {
            Node::Map(entries) => {
                for (k, v) in entries {
                    out.push_str(&format!("{pad}{}:", Node::Str(k.clone())));
                    v.write_value(indent, out);
                }
            }
            Node::List(items) => {
                for item in items {
                    match item {
                        Node::Map(entries) if !entries.is_empty() => {
                            let mut inner = String::new();
                            item.write_block(indent + 1, &mut inner);
                            out.push_str(&format!("{pad}- {}", &inner[pad.len() + 2..]));
                        }
                        other => {
                            out.push_str(&format!("{pad}-"));
                            other.write_value(indent, out);
                        }
                    }
                }
            }
            flat => out.push_str(&format!("{pad}{flat}\n")),
        }
    }
}

impl From<&str> for Node {
    fn from(s: &str) -> Node {
        Node::Str(s.to_string())
    }
}

impl From<f64> for Node {
    fn from(n: f64) -> Node {
        Node::Num(n)
    }
}

impl From<bool> for Node {
    fn from(b: bool) -> Node {
        Node::Bool(b)
    }
}

impl From<Vec<Node>> for Node {
    fn from(items: Vec<Node>) -> Node {
        Node::List(items)
    }
}

/// Whether plain text would read back as something else (a number, true or
/// false, nothing, a list or map, a comment) or lose its spaces.
fn needs_quotes(s: &str) -> bool {
    s.is_empty()
        || s.trim() != s
        || s.contains([':', ',', '[', ']', '{', '}', '#', '"'])
        || s.starts_with(['-', '?', '*', '&', '!', '|', '>', '\'', '%', '@', '`'])
        || s.parse::<f64>().is_ok()
        || matches!(
            s.to_lowercase().as_str(),
            // YAML 1.2: yes, no, on and off are text.
            "true" | "false" | "null" | "~"
        )
}

impl std::fmt::Display for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Node::Null => write!(f, "null"),
            Node::Bool(b) => write!(f, "{b}"),
            Node::Num(n) => write!(f, "{n}"),
            Node::Str(s) if needs_quotes(s) => write!(f, "{s:?}"),
            Node::Str(s) => write!(f, "{s}"),
            Node::List(items) => {
                write!(f, "[")?;
                for (i, item) in items.iter().enumerate() {
                    write!(f, "{}{item}", if i > 0 { ", " } else { "" })?;
                }
                write!(f, "]")
            }
            Node::Map(entries) => {
                write!(f, "{{")?;
                for (i, (k, v)) in entries.iter().enumerate() {
                    let k = if k.contains([',', ':']) {
                        format!("{k:?}")
                    } else {
                        k.clone()
                    };
                    write!(f, "{}{k}: {v}", if i > 0 { ", " } else { "" })?;
                }
                write!(f, "}}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_maps_lists_and_scalars() {
        let n = parse("a: 1\nb: [1.5, \"3 ft\"]\nc: { d: true }\ne: hello\n").unwrap();
        assert_eq!(n.get("a"), Some(&Node::Num(1.0)));
        assert_eq!(
            n.get("b"),
            Some(&Node::List(vec![Node::Num(1.5), Node::Str("3 ft".into())]))
        );
        assert_eq!(n.get("c").and_then(|c| c.get("d")), Some(&Node::Bool(true)));
        assert_eq!(n.get("e").and_then(Node::as_str), Some("hello"));
        let keys: Vec<_> = n
            .entries()
            .unwrap()
            .iter()
            .map(|(k, _)| k.as_str())
            .collect();
        assert_eq!(keys, ["a", "b", "c", "e"]);
    }

    #[test]
    fn prints_as_flow_yaml_that_reads_back() {
        let n = parse("a: [1, 0.5]\nb: { \"3,3\": gold }\nc: hello world\n").unwrap();
        let text = n.to_string();
        assert_eq!(text, "{a: [1, 0.5], b: {\"3,3\": gold}, c: hello world}");
        assert_eq!(parse(&text).unwrap(), n);
    }

    #[test]
    fn writes_block_yaml_that_reads_back() {
        let item = |name: &str| {
            Node::Map(vec![
                ("name".into(), Node::Str(name.into())),
                (
                    "at".into(),
                    Node::List(vec![Node::Num(1.0), Node::Num(0.5)]),
                ),
                (
                    "on".into(),
                    Node::Map(vec![("object".into(), Node::Str("base, left".into()))]),
                ),
            ])
        };
        let n = Node::Map(vec![
            ("scene".into(), Node::Str("A cube.\nIt is red.".into())),
            (
                "objects".into(),
                Node::List(vec![
                    item("cube"),
                    Node::Map(vec![("parts".into(), Node::List(vec![item("leg")]))]),
                ]),
            ),
        ]);
        assert_eq!(parse(&n.to_yaml()).unwrap(), n, "{}", n.to_yaml());
    }

    #[test]
    fn text_that_looks_like_other_values_stays_text() {
        for text in ["true", "3", "1e3", "null", "- a", "  padded", "on"] {
            let n = Node::map([("k", text.into())]);
            assert_eq!(parse(&n.to_yaml()).unwrap(), n, "{text}");
        }
    }

    #[test]
    fn syntax_errors_are_reported() {
        assert!(parse("a: [1, 2").is_err());
        assert_eq!(parse("").unwrap(), Node::Null);
    }
}

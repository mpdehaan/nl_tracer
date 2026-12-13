//! A small YAML tree, independent of the parser library's types.

use saphyr::{LoadableYamlNode, ScalarOwned, YamlOwned};

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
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
impl std::fmt::Display for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Node::Null => write!(f, "null"),
            Node::Bool(b) => write!(f, "{b}"),
            Node::Num(n) => write!(f, "{n}"),
            Node::Str(s)
                if s.is_empty() || s.contains([':', ',', '[', ']', '{', '}', '#', '"']) =>
            {
                write!(f, "{s:?}")
            }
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
    fn syntax_errors_are_reported() {
        assert!(parse("a: [1, 2").is_err());
        assert_eq!(parse("").unwrap(), Node::Null);
    }
}

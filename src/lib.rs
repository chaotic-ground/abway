//! Lowers Amber source written for a newer compiler into source an older compiler accepts.

use std::fmt;

use tree_sitter::{Node, Parser};

/// An Amber release that retrossil can lower code to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Amber 0.5.1-alpha.
    V0_5,
}

impl std::str::FromStr for Target {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "0.5" | "0.5.1" | "0.5.1-alpha" => Ok(Target::V0_5),
            _ => Err(format!(
                "unsupported target Amber version '{s}'; supported: 0.5"
            )),
        }
    }
}

/// Why a file could not be lowered.
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    /// 1-based line of the offending code.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for Error {}

/// Lowers `source` to Amber that the `target` compiler accepts. Nothing is rewritten yet, so
/// any file that parses comes back unchanged.
pub fn lower(source: &str, target: Target) -> Result<String, Vec<Error>> {
    let Target::V0_5 = target;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_amber::language())
        .expect("the bundled Amber grammar is compatible with tree-sitter");
    let tree = parser
        .parse(source, None)
        .expect("parsing is not cancelled");
    let root = tree.root_node();
    if root.has_error() {
        return Err(vec![Error {
            line: first_error(root).map_or(1, |n| n.start_position().row + 1),
            message: "syntax error".into(),
        }]);
    }
    Ok(source.to_owned())
}

fn first_error(node: Node) -> Option<Node> {
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    let mut cursor = node.walk();
    node.children(&mut cursor).find_map(first_error)
}

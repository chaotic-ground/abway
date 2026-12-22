//! Moves Amber source between compiler versions: [`lower`] for an older compiler, [`raise`] for
//! a newer one.

use std::fmt;

use tree_sitter::{Node, Parser, Tree};

mod lower;
mod raise;

pub use lower::lower;
pub use raise::raise;

/// An Amber release line. Patch releases of one line are treated alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Version {
    /// Amber 0.3.0-alpha to 0.3.5-alpha.
    V0_3,
    /// Amber 0.4.0-alpha.
    V0_4,
    /// Amber 0.5.0-alpha and 0.5.1-alpha.
    V0_5,
    /// Amber 0.6.0-alpha.
    V0_6,
}

impl Version {
    /// Every version abway knows, oldest first.
    pub const ALL: [Version; 4] = [Version::V0_3, Version::V0_4, Version::V0_5, Version::V0_6];

    fn minor(self) -> u32 {
        match self {
            Version::V0_3 => 3,
            Version::V0_4 => 4,
            Version::V0_5 => 5,
            Version::V0_6 => 6,
        }
    }

    fn next(self) -> Option<Version> {
        Version::ALL
            .into_iter()
            .find(|v| v.minor() == self.minor() + 1)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0.{}", self.minor())
    }
}

impl std::str::FromStr for Version {
    type Err = String;

    /// Accepts `0.4`, `0.4.0` and `0.4.0-alpha`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let unsupported = || {
            let known: Vec<String> = Version::ALL.iter().map(Version::to_string).collect();
            format!(
                "unsupported Amber version '{s}'; supported: {}",
                known.join(", ")
            )
        };
        let release = s.split_once('-').map_or(s, |(release, _)| release);
        let mut parts = release.split('.');
        let (Some("0"), Some(minor), patch, None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(unsupported());
        };
        if patch.is_some_and(|p| p.parse::<u32>().is_err()) {
            return Err(unsupported());
        }
        let minor: u32 = minor.parse().map_err(|_| unsupported())?;
        Version::ALL
            .into_iter()
            .find(|v| v.minor() == minor)
            .ok_or_else(unsupported)
    }
}

/// Why a file could not be converted.
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    /// 1-based line of the offending code, or 0 when the error is about the whole file.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for Error {}

struct Edit {
    start: usize,
    end: usize,
    text: String,
}

fn parse(source: &str) -> Result<Tree, Vec<Error>> {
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
    Ok(tree)
}

/// Applies non-overlapping `edits`, whose offsets count from `offset`, to `text`.
fn apply(text: &str, mut edits: Vec<Edit>, offset: usize) -> String {
    let mut out = text.to_owned();
    edits.sort_by_key(|e| std::cmp::Reverse(e.start));
    for edit in edits {
        out.replace_range(edit.start - offset..edit.end - offset, &edit.text);
    }
    out
}

fn first_error(node: Node) -> Option<Node> {
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    let mut cursor = node.walk();
    node.children(&mut cursor).find_map(first_error)
}

#[cfg(test)]
mod tests {
    use super::Version;

    #[test]
    fn versions_parse_with_or_without_patch_and_suffix() {
        for s in ["0.4", "0.4.0", "0.4.0-alpha"] {
            assert_eq!(s.parse(), Ok(Version::V0_4));
        }
        assert_eq!("0.5.1-alpha".parse(), Ok(Version::V0_5));
        for s in ["0.2", "1.0", "0.4.x", "0.4.0.0", "", "nightly"] {
            assert!(s.parse::<Version>().is_err(), "{s} parsed");
        }
    }

    #[test]
    fn versions_order_and_print_by_minor() {
        assert!(Version::V0_3 < Version::V0_6);
        assert_eq!(Version::V0_5.to_string(), "0.5");
        assert_eq!(Version::V0_5.next(), Some(Version::V0_6));
        assert_eq!(Version::V0_6.next(), None);
    }
}

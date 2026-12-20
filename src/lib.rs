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

struct Edit {
    start: usize,
    end: usize,
    text: String,
}

struct Lowerer<'a> {
    source: &'a str,
    edits: Vec<Edit>,
    errors: Vec<Error>,
    temp_count: usize,
}

/// Lowers `source` to Amber that the `target` compiler accepts. Every construct the target
/// lacks is rewritten or reported, and all errors are returned together.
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

    let mut lowerer = Lowerer {
        source,
        edits: Vec::new(),
        errors: Vec::new(),
        temp_count: 0,
    };
    lowerer.visit(root);
    if !lowerer.errors.is_empty() {
        return Err(lowerer.errors);
    }

    Ok(apply(source, lowerer.edits, 0))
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

impl Lowerer<'_> {
    fn text(&self, node: Node) -> &str {
        &self.source[node.byte_range()]
    }

    fn unsupported(&mut self, node: Node, what: &str) {
        self.errors.push(Error {
            line: node.start_position().row + 1,
            message: format!(
                "{what} is not supported by Amber 0.5 and retrossil cannot lower it yet"
            ),
        });
    }

    fn visit(&mut self, node: Node) {
        match node.kind() {
            "variable_init_destruct" | "variable_set_destruct" => {
                self.lower_destructuring(node);
                return;
            }
            "status" => self.lower_status(node),
            "type_name" if node.named_child_count() > 1 => {
                self.unsupported(node, "a union type");
            }
            _ => {}
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.visit(child);
        }
    }

    /// `status()` became the spelling in 0.6; 0.5 only knows `status`.
    fn lower_status(&mut self, node: Node) {
        let text = self.text(node);
        if text != "status" {
            self.edits.push(Edit {
                start: node.start_byte(),
                end: node.end_byte(),
                text: "status".into(),
            });
        }
    }

    /// `let [a, b] = value` becomes a temporary array and one declaration per name.
    fn lower_destructuring(&mut self, node: Node) {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        if children.iter().any(|c| c.kind() == "pub") {
            self.unsupported(node, "a public variable");
            return;
        }
        let keyword = children
            .iter()
            .find(|c| matches!(c.kind(), "let" | "const"))
            .map(|c| self.text(*c).to_owned());
        let names: Vec<String> = children
            .iter()
            .filter(|c| c.kind() == "variable")
            .map(|c| self.text(*c).to_owned())
            .collect();
        let value = node
            .child_by_field_name("value")
            .expect("grammar requires a value");
        // The value and its handler move to the temporary's declaration; lower what is inside
        // them first, then carry those edits along with the text.
        let tail_start = value.start_byte();
        let before = self.edits.len();
        for child in children.iter().filter(|c| c.start_byte() >= tail_start) {
            self.visit(*child);
        }
        let inner: Vec<Edit> = self.edits.drain(before..).collect();
        let tail = apply(&self.source[tail_start..node.end_byte()], inner, tail_start);

        let line_start = self.source[..node.start_byte()]
            .rfind('\n')
            .map_or(0, |i| i + 1);
        let indent: String = self.source[line_start..node.start_byte()]
            .chars()
            .take_while(|c| c.is_whitespace())
            .collect();

        self.temp_count += 1;
        let temp = format!("__retrossil_destruct_{}", self.temp_count);
        let mut text = format!("let {temp} = {tail}");
        for (i, name) in names.iter().enumerate() {
            text.push('\n');
            text.push_str(&indent);
            match &keyword {
                Some(kw) => text.push_str(&format!("{kw} {name} = {temp}[{i}]")),
                None => text.push_str(&format!("{name} = {temp}[{i}]")),
            }
        }
        self.edits.push(Edit {
            start: node.start_byte(),
            end: node.end_byte(),
            text,
        });
    }
}

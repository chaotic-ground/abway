use tree_sitter::Node;

use crate::{Edit, Error, Version, apply, parse};

struct Lowerer<'a> {
    source: &'a str,
    edits: Vec<Edit>,
    errors: Vec<Error>,
    temp_count: usize,
}

/// Lowers Amber 0.6 `source` to Amber that the `target` compiler accepts. Only 0.5 is a target so
/// far. Every construct the target lacks is rewritten or reported, and all errors come together.
pub fn lower(source: &str, target: Version) -> Result<String, Vec<Error>> {
    if target != Version::V0_5 {
        return Err(vec![Error {
            line: 0,
            message: format!("abway can only lower to Amber 0.5, not {target}"),
        }]);
    }
    let tree = parse(source)?;
    let root = tree.root_node();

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

impl Lowerer<'_> {
    fn text(&self, node: Node) -> &str {
        &self.source[node.byte_range()]
    }

    fn unsupported(&mut self, node: Node, what: &str) {
        self.errors.push(Error {
            line: node.start_position().row + 1,
            message: format!("{what} is not supported by Amber 0.5 and abway cannot lower it yet"),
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
        let temp = format!("__abway_destruct_{}", self.temp_count);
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

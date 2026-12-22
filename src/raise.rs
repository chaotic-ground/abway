use std::collections::{BTreeSet, HashMap, HashSet};

use tree_sitter::Node;

use crate::{Edit, Error, Version, apply, parse};

/// A standard library function that a release removed or changed, and the copy of the old one
/// that calls go to instead.
struct Backport {
    module: &'static str,
    name: &'static str,
    /// The name the copy is defined under.
    copy: &'static str,
    source: &'static str,
    /// Copies this one calls, which must come before it.
    requires: &'static [&'static str],
}

macro_rules! backport {
    ($module:literal, $name:literal $(, requires $($required:literal),+)?) => {
        Backport {
            module: $module,
            name: $name,
            copy: concat!("abway_", $name),
            source: include_str!(concat!("backports/", $name, ".ab")),
            requires: &[$($(concat!("abway_", $required)),+)?],
        }
    };
}

/// Raises code by one release, to `to`.
struct Step {
    to: Version,
    backports: &'static [Backport],
    /// Runs once per file, before `syntax`.
    file: fn(&mut Raiser, Node),
    /// Runs on every node.
    syntax: fn(&mut Raiser, Node),
}

const STEPS: &[Step] = &[
    Step {
        to: Version::V0_5,
        backports: &[
            backport!("array", "array_extract_at"),
            backport!("array", "array_first"),
            backport!("array", "array_last"),
            backport!("array", "array_pop"),
            backport!("array", "array_shift"),
            backport!("date", "date_add", requires "date_posix"),
            backport!("date", "date_compare", requires "date_posix"),
            backport!("date", "date_posix"),
            backport!("env", "env_const_get"),
            backport!("fs", "dir_create"),
            backport!("fs", "file_chmod"),
            backport!("fs", "file_chown"),
            backport!("fs", "symlink_create"),
            backport!("text", "parse_number"),
        ],
        file: num_variables,
        syntax: syntax_0_5,
    },
    Step {
        to: Version::V0_6,
        backports: &[backport!("env", "bash_version")],
        file: rename_redeclared,
        syntax: syntax_0_6,
    },
];

/// Raises `source`, written for Amber `from`, so Amber `to` runs it the same way. `from` must be
/// exact: raising newer code can change what it does. Errors are returned together.
pub fn raise(source: &str, from: Version, to: Version) -> Result<String, Vec<Error>> {
    if from > to {
        return Err(whole_file(format!(
            "cannot raise from Amber {from} to the older {to}"
        )));
    }
    let mut state = State {
        starts_blank: source.starts_with('\n'),
        ..State::default()
    };
    let mut text = source.to_owned();
    let mut version = from;
    while let Some(next) = version.next().filter(|_| version < to) {
        let Some(step) = STEPS.iter().find(|s| s.to == next) else {
            return Err(whole_file(format!(
                "abway cannot raise code from Amber {version} to {next} yet"
            )));
        };
        if version == from {
            let tree = parse(source)?;
            let root = tree.root_node();
            let mut cursor = root.walk();
            state.after_imports = root
                .children(&mut cursor)
                .filter(|n| n.kind() == "import_statement")
                .last()
                .map_or(0, |n| n.end_position().row + 1);
        }
        text = raise_step(&text, step, &mut state)?;
        version = next;
    }
    Ok(state.finish(text))
}

fn whole_file(message: String) -> Vec<Error> {
    vec![Error { line: 0, message }]
}

/// What the steps leave for the end. Steps keep the line count, so lines stay comparable.
#[derive(Default)]
struct State {
    backports: Vec<&'static Backport>,
    /// 0-based lines of import statements that were emptied.
    emptied: BTreeSet<usize>,
    /// Whether the original started with a blank line, which removing imports must not add.
    starts_blank: bool,
    /// 0-based line after the original's last top-level import, or 0.
    after_imports: usize,
}

impl State {
    fn add(&mut self, step: &Step, backport: &'static Backport) {
        if self.backports.iter().any(|b| b.copy == backport.copy) {
            return;
        }
        for required in backport.requires {
            let required = step
                .backports
                .iter()
                .find(|b| b.copy == *required)
                .expect("a required copy is in the same step");
            self.add(step, required);
        }
        self.backports.push(backport);
    }

    fn finish(self, text: String) -> String {
        let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
        for &line in self.emptied.iter().rev() {
            if lines.get(line).is_some_and(|l| l.trim().is_empty()) {
                lines.remove(line);
            }
        }
        let mut text: String = lines.concat();
        if !self.emptied.is_empty() && !self.starts_blank {
            text = text.trim_start_matches('\n').to_owned();
        }
        if self.backports.is_empty() {
            return text;
        }
        let copies: Vec<&str> = self.backports.iter().map(|b| b.source).collect();
        let copies = copies.join("\n");
        // Raised code need not parse again (`echo(f() failed { })`), so count lines instead.
        let removed = self.emptied.range(..self.after_imports).count();
        match self.after_imports - removed {
            0 => {
                let body = text.trim_start_matches('\n');
                text = format!("{copies}\n{body}");
            }
            line => {
                let at: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
                text.insert_str(at, &format!("\n{copies}"));
            }
        }
        text
    }
}

struct Raiser<'a> {
    source: &'a str,
    edits: Vec<Edit>,
    errors: Vec<Error>,
    /// Functions to call by another name: local name to the copy's name.
    calls: HashMap<String, &'static Backport>,
}

fn raise_step(source: &str, step: &Step, state: &mut State) -> Result<String, Vec<Error>> {
    let tree = parse(source)?;
    let root = tree.root_node();
    let mut raiser = Raiser {
        source,
        edits: Vec::new(),
        errors: Vec::new(),
        calls: HashMap::new(),
    };
    raiser.std_imports(root, step, state);
    (step.file)(&mut raiser, root);
    raiser.visit(root, step, state);
    if !raiser.errors.is_empty() {
        return Err(raiser.errors);
    }
    Ok(apply(source, raiser.edits, 0))
}

/// `"std/env"` is `Some("env")`.
fn std_module<'a>(raiser: &Raiser<'a>, import: Node) -> Option<&'a str> {
    let path = import.child_by_field_name("path")?;
    raiser.text(path).trim_matches('"').strip_prefix("std/")
}

impl<'a> Raiser<'a> {
    fn text(&self, node: Node) -> &'a str {
        &self.source[node.byte_range()]
    }

    fn error(&mut self, node: Node, message: String) {
        self.errors.push(Error {
            line: node.start_position().row + 1,
            message,
        });
    }

    /// Replaces `start..end` and keeps its line breaks, so later steps report the same lines.
    fn remove(&mut self, start: usize, end: usize) {
        let breaks = self.source[start..end].matches('\n').count();
        self.edits.push(Edit {
            start,
            end,
            text: "\n".repeat(breaks),
        });
    }

    /// Drops imports of removed functions and notes which calls go to their copies.
    fn std_imports(&mut self, root: Node, step: &Step, state: &mut State) {
        let mut cursor = root.walk();
        let top: Vec<Node> = root.children(&mut cursor).collect();
        for import in top.iter().filter(|n| n.kind() == "import_statement") {
            let Some(module) = std_module(self, *import) else {
                continue;
            };
            let removed: Vec<&'static Backport> = step
                .backports
                .iter()
                .filter(|b| b.module == module)
                .collect();
            if removed.is_empty() {
                continue;
            }
            let mut cursor = import.walk();
            let parts: Vec<Node> = import.children(&mut cursor).collect();
            let public = parts.iter().any(|n| n.kind() == "pub");
            let items: Vec<Node> = parts
                .iter()
                .copied()
                .filter(|n| n.kind() == "import_item")
                .collect();

            if parts.iter().any(|n| n.kind() == "*") {
                if public {
                    let names: Vec<&str> = removed.iter().map(|b| b.name).collect();
                    self.error(
                        *import,
                        format!(
                            "re-exporting std/{module}, which lost {}, is not supported",
                            names.join(", ")
                        ),
                    );
                }
                for backport in removed {
                    self.calls.insert(backport.name.to_owned(), backport);
                }
                continue;
            }

            let mut kept = Vec::new();
            for item in &items {
                let mut cursor = item.walk();
                let names: Vec<&str> = item
                    .named_children(&mut cursor)
                    .map(|n| self.text(n))
                    .collect();
                match removed.iter().find(|b| b.name == names[0]) {
                    Some(backport) if public => {
                        self.error(
                            *item,
                            format!(
                                "re-exporting {}, which std/{module} lost, is not supported",
                                backport.name
                            ),
                        );
                    }
                    Some(backport) => {
                        let local = names.last().copied().unwrap_or(backport.name);
                        self.calls.insert(local.to_owned(), backport);
                    }
                    None => kept.push(*item),
                }
            }
            if kept.len() == items.len() {
                continue;
            }
            if kept.is_empty() {
                self.remove(import.start_byte(), import.end_byte());
                state
                    .emptied
                    .extend(import.start_position().row..=import.end_position().row);
                continue;
            }
            let first = items[0];
            let last = items[items.len() - 1];
            let separator = match items.as_slice() {
                [a, b, ..] => &self.source[a.end_byte()..b.start_byte()],
                _ => ", ",
            };
            let joined: Vec<&str> = kept.iter().map(|n| self.text(*n)).collect();
            let mut text = joined.join(separator);
            let lost = self.source[first.start_byte()..last.end_byte()]
                .matches('\n')
                .count()
                - text.matches('\n').count();
            text.push_str(&"\n".repeat(lost));
            self.edits.push(Edit {
                start: first.start_byte(),
                end: last.end_byte(),
                text,
            });
        }

        // A function defined here wins over an import of the same name.
        for definition in top.iter().filter(|n| n.kind() == "function_definition") {
            if let Some(name) = definition.child_by_field_name("name") {
                self.calls.remove(self.text(name));
            }
        }
    }

    fn visit(&mut self, node: Node, step: &Step, state: &mut State) {
        if node.kind() == "function_call"
            && let Some(name) = node.child_by_field_name("name")
            && let Some(backport) = self.calls.get(self.text(name)).copied()
        {
            self.edits.push(Edit {
                start: name.start_byte(),
                end: name.end_byte(),
                text: backport.copy.to_owned(),
            });
            state.add(step, backport);
        }
        (step.syntax)(self, node);
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.visit(child, step, state);
        }
    }

    fn insert(&mut self, at: usize, text: &str) {
        self.edits.push(Edit {
            start: at,
            end: at,
            text: text.to_owned(),
        });
    }
}

/// `let a = 10` makes an `Int` from 0.5, which cannot take the `Num` a division now gives. Each
/// variable that is assigned a division starts as a `Num` instead.
fn num_variables(raiser: &mut Raiser, root: Node) {
    let mut divided = HashSet::new();
    collect_divided(raiser, root, &mut divided);
    declare_num(raiser, root, &divided);
}

fn collect_divided(raiser: &Raiser, node: Node, names: &mut HashSet<String>) {
    if matches!(node.kind(), "variable_assignment" | "shorthand_assignment")
        && let (Some(name), Some(value)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("value"),
        )
        && (operator(raiser, node) == Some("/=") || has_division(raiser, value))
    {
        names.insert(raiser.text(name).to_owned());
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_divided(raiser, child, names);
    }
}

fn has_division(raiser: &Raiser, node: Node) -> bool {
    if node.kind() == "binop" && operator(raiser, node) == Some("/") && !in_index(node) {
        return true;
    }
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .any(|child| has_division(raiser, child))
}

fn declare_num(raiser: &mut Raiser, node: Node, names: &HashSet<String>) {
    if node.kind() == "variable_init"
        && let (Some(name), Some(value)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("value"),
        )
        && value.kind() == "integer"
        && names.contains(raiser.text(name))
    {
        raiser.insert(value.end_byte(), " as Num");
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        declare_num(raiser, child, names);
    }
}

/// Before 0.5 every number was a `Num`; from 0.5 `7 / 2` divides integers.
fn syntax_0_5(raiser: &mut Raiser, node: Node) {
    match node.kind() {
        "binop" if operator(raiser, node) == Some("/") && !in_index(node) => {
            if let Some(left) = node.child_by_field_name("left") {
                as_num(raiser, left);
            }
        }
        "shorthand_assignment" if operator(raiser, node) == Some("/=") => {
            let (Some(name), Some(value)) = (
                node.child_by_field_name("name"),
                node.child_by_field_name("value"),
            ) else {
                return;
            };
            let name_text = raiser.text(name);
            raiser.edits.push(Edit {
                start: name.end_byte(),
                end: value.start_byte(),
                text: format!(" = ({name_text} as Num) / ("),
            });
            raiser.insert(value.end_byte(), ")");
        }
        // 0.5 rejects `[1.5, 2]`: every item must have one type.
        "array" => {
            let mut cursor = node.walk();
            let items: Vec<Node> = node.named_children(&mut cursor).collect();
            if items.iter().any(|n| n.kind() == "number") {
                for item in items.iter().filter(|n| n.kind() == "integer") {
                    // Not `2.0`, which prints as `2.0` where 0.4 printed `2`.
                    raiser.insert(item.end_byte(), " as Num");
                }
            }
        }
        // 0.4 passed `\"` in a command as a quote; 0.5 keeps the backslash.
        "escape_sequence"
            if raiser.text(node) == "\\\""
                && node.parent().is_some_and(|p| p.kind() == "command") =>
        {
            raiser.edits.push(Edit {
                start: node.start_byte(),
                end: node.end_byte(),
                text: "\"".into(),
            });
        }
        _ => {}
    }
}

fn operator<'a>(raiser: &Raiser<'a>, node: Node) -> Option<&'a str> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|n| !n.is_named())
        .map(|n| raiser.text(n))
}

/// Indexes and range bounds must stay integers, and 0.4 failed on fractions there anyway.
fn in_index(node: Node) -> bool {
    let mut node = node;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "subscript" | "range" => return true,
            "binop" | "parentheses" | "unop" => node = parent,
            _ => return false,
        }
    }
    false
}

fn as_num(raiser: &mut Raiser, node: Node) {
    match node.kind() {
        "number" => {}
        "integer" => raiser.insert(node.end_byte(), ".0"),
        "variable" | "parentheses" | "function_call" | "subscript_expression" => {
            raiser.insert(node.start_byte(), "(");
            raiser.insert(node.end_byte(), " as Num)");
        }
        _ => {
            raiser.insert(node.start_byte(), "((");
            raiser.insert(node.end_byte(), ") as Num)");
        }
    }
}

/// 0.6 made `cd` and `lines` failable, and deprecated bare `status` and builtins called without
/// parentheses.
fn syntax_0_6(raiser: &mut Raiser, node: Node) {
    let handled = |node: Node| {
        let mut cursor = node.walk();
        node.children(&mut cursor).any(|n| {
            matches!(
                n.kind(),
                "command_modifier" | "handler" | "handler_propagation"
            )
        })
    };
    let builtin = node
        .child_by_field_name("name")
        .filter(|n| n.kind() == "builtin")
        .map(|n| raiser.text(n));
    match node.kind() {
        "status" if node.is_named() && raiser.text(node) == "status" => {
            raiser.insert(node.end_byte(), "()");
        }
        // 0.5 exits the script when `cd` fails.
        "builtin_stmt" if builtin == Some("cd") && !handled(node) => {
            raiser.insert(node.end_byte(), " failed { exit(status()) }");
        }
        // 0.5 reports a missing file and yields no lines.
        "builtin_expr" if builtin == Some("lines") && !handled(node) => {
            raiser.insert(node.start_byte(), "trust ");
        }
        _ => {}
    }
    if node.kind() == "builtin_stmt" && node.child_by_field_name("arguments").is_none() {
        parenthesize(raiser, node);
    }
}

fn parenthesize(raiser: &mut Raiser, node: Node) {
    let Some(name) = node.child_by_field_name("name") else {
        return;
    };
    let mut cursor = node.walk();
    let arguments: Vec<Node> = node
        .named_children(&mut cursor)
        .filter(|n| n.start_byte() >= name.end_byte())
        .filter(|n| !matches!(n.kind(), "handler" | "handler_propagation"))
        .collect();
    let (Some(first), Some(last)) = (arguments.first(), arguments.last()) else {
        // A bare `exit` exits with 0.
        raiser.insert(name.end_byte(), "(0)");
        return;
    };
    raiser.edits.push(Edit {
        start: name.end_byte(),
        end: first.start_byte(),
        text: "(".into(),
    });
    if let [a, b] = arguments.as_slice() {
        raiser.edits.push(Edit {
            start: a.end_byte(),
            end: b.start_byte(),
            text: ", ".into(),
        });
    }
    // `echo f() failed { }` handles `f()`, and `echo` itself cannot fail.
    let close = match node.child_by_field_name("handler") {
        Some(handler) if raiser.text(name) == "echo" => handler.end_byte(),
        _ => last.end_byte(),
    };
    raiser.insert(close, ")");
}

/// 0.6 rejects declaring a name again in the same scope, where 0.5 shadowed it. Each later
/// declaration gets a fresh name, and so do the uses it shadows.
fn rename_redeclared(raiser: &mut Raiser, root: Node) {
    let mut taken = HashSet::new();
    collect_variables(raiser, root, &mut taken);
    let mut scopes = Scopes {
        stack: vec![HashMap::new()],
        taken,
    };
    scopes.walk(raiser, root);
}

fn collect_variables(raiser: &Raiser, node: Node, names: &mut HashSet<String>) {
    if node.kind() == "variable" {
        names.insert(raiser.text(node).to_owned());
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_variables(raiser, child, names);
    }
}

struct Scopes {
    /// Innermost last: the name each declared name is spelled as now.
    stack: Vec<HashMap<String, String>>,
    taken: HashSet<String>,
}

impl Scopes {
    fn declare(&mut self, raiser: &mut Raiser, name: Node) {
        let text = raiser.text(name);
        let scope = self.stack.last_mut().expect("the file scope stays");
        if !scope.contains_key(text) {
            scope.insert(text.to_owned(), text.to_owned());
            return;
        }
        let fresh = (2..)
            .map(|n| format!("{text}_{n}"))
            .find(|n| !self.taken.contains(n))
            .expect("some suffix is free");
        self.taken.insert(fresh.clone());
        raiser.edits.push(Edit {
            start: name.start_byte(),
            end: name.end_byte(),
            text: fresh.clone(),
        });
        self.stack
            .last_mut()
            .expect("the file scope stays")
            .insert(text.to_owned(), fresh);
    }

    fn resolve(&self, raiser: &mut Raiser, name: Node) {
        let text = raiser.text(name);
        let spelled = self.stack.iter().rev().find_map(|s| s.get(text));
        if let Some(spelled) = spelled.filter(|s| s.as_str() != text) {
            raiser.edits.push(Edit {
                start: name.start_byte(),
                end: name.end_byte(),
                text: spelled.clone(),
            });
        }
    }

    fn children(&mut self, raiser: &mut Raiser, node: Node) {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        for child in children {
            self.walk(raiser, child);
        }
    }

    fn scoped(&mut self, raiser: &mut Raiser, f: impl FnOnce(&mut Self, &mut Raiser)) {
        self.stack.push(HashMap::new());
        f(self, raiser);
        self.stack.pop();
    }

    fn walk(&mut self, raiser: &mut Raiser, node: Node) {
        let name = node.child_by_field_name("name");
        match node.kind() {
            "import_statement" => {}
            "variable" => self.resolve(raiser, node),
            "block" => self.scoped(raiser, |s, r| s.children(r, node)),
            // Parameters share the body's scope.
            "function_definition" => self.scoped(raiser, |s, r| {
                let mut cursor = node.walk();
                let parts: Vec<Node> = node.children(&mut cursor).collect();
                for part in parts {
                    match part.kind() {
                        "function_parameter_list" => {
                            let mut cursor = part.walk();
                            let items: Vec<Node> = part.named_children(&mut cursor).collect();
                            for item in items {
                                if let Some(param) = item.child_by_field_name("name") {
                                    s.declare(r, param);
                                }
                            }
                        }
                        "block" => s.children(r, part),
                        _ => {}
                    }
                }
            }),
            "main_block" | "for_loop" => self.scoped(raiser, |s, r| {
                let mut cursor = node.walk();
                let parts: Vec<Node> = node.children(&mut cursor).collect();
                for part in parts {
                    if part.kind() == "variable" {
                        s.declare(r, part);
                    } else {
                        s.walk(r, part);
                    }
                }
            }),
            "function_call" => {
                let mut cursor = node.walk();
                let parts: Vec<Node> = node.children(&mut cursor).collect();
                for part in parts.into_iter().filter(|p| Some(*p) != name) {
                    self.walk(raiser, part);
                }
            }
            // The value is read before the new name exists.
            "variable_init" => {
                let mut cursor = node.walk();
                let parts: Vec<Node> = node.children(&mut cursor).collect();
                for part in parts.into_iter().filter(|p| Some(*p) != name) {
                    self.walk(raiser, part);
                }
                if let Some(name) = name {
                    self.declare(raiser, name);
                }
            }
            _ => self.children(raiser, node),
        }
    }
}

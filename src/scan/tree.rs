//! Small helpers around tree-sitter.

use tree_sitter::{Language, Node, Parser, Tree};

pub fn parse(language: &Language, text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(language).ok()?;
    parser.parse(text, None)
}

pub fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}

pub fn field<'a>(node: Node<'_>, name: &str, source: &'a str) -> Option<&'a str> {
    node.child_by_field_name(name).map(|child| text(child, source))
}

pub fn children<'a>(node: Node<'a>) -> Vec<Node<'a>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

/// First line, counted from one, and the number of lines.
pub fn lines(node: Node<'_>) -> (u32, u32) {
    let (first, last) = (node.start_position().row, node.end_position().row);
    (u32::try_from(first + 1).unwrap_or(u32::MAX), u32::try_from(last - first + 1).unwrap_or(u32::MAX))
}

/// Visits a node and everything in it. The visitor says whether to go deeper.
pub fn visit<'a>(node: Node<'a>, visitor: &mut impl FnMut(Node<'a>) -> bool) {
    // Without recursion, because generated code can be nested very deeply.
    let mut waiting = vec![node];
    while let Some(node) = waiting.pop() {
        if visitor(node) {
            let first = waiting.len();
            waiting.extend(children(node));
            waiting[first..].reverse();
        }
    }
}

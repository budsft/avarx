//! What a Rust file defines and uses.

use std::collections::HashSet;

use tree_sitter::Node;

use super::{
    Found, Import, Kind, Name, Reference, Relation,
    tree::{children, field, lines, parse, text, visit},
};

/// Traits every other type implements. Their methods say nothing about a
/// project.
const COMMON_TRAITS: &[&str] = &[
    "AsRef",
    "Borrow",
    "Clone",
    "Debug",
    "Default",
    "Deref",
    "DerefMut",
    "Deserialize",
    "Display",
    "Drop",
    "Eq",
    "Error",
    "Extend",
    "From",
    "FromIterator",
    "FromStr",
    "Hash",
    "Index",
    "IndexMut",
    "Into",
    "IntoIterator",
    "Ord",
    "PartialEq",
    "PartialOrd",
    "Serialize",
    "ToString",
    "TryFrom",
    "TryInto",
];

pub fn read(source: &str, is_test: bool) -> Found {
    let mut found = Found::default();
    let Some(tree) = parse(&tree_sitter_rust::LANGUAGE.into(), source) else { return found };
    items(tree.root_node(), source, is_test, &mut found);
    found.references.sort_unstable();
    found.references.dedup();
    found
}

fn items(parent: Node<'_>, source: &str, is_test: bool, found: &mut Found) {
    // Attributes stand before the item they belong to.
    let mut attributes = String::new();
    for node in children(parent) {
        if node.kind() == "attribute_item" {
            attributes.push_str(text(node, source));
            continue;
        }
        if !node.kind().ends_with("comment") {
            item(node, source, &attributes, is_test, found);
            attributes.clear();
        }
    }
}

fn item(node: Node<'_>, source: &str, attributes: &str, is_test: bool, found: &mut Found) {
    let public = children(node).first().is_some_and(|child| child.kind() == "visibility_modifier");
    let name = field(node, "name", source).unwrap_or_default().to_owned();
    let kind = match node.kind() {
        "function_item" if attributes.contains("test]") || attributes.contains("test(") => Kind::Test,
        "function_item" => Kind::Function,
        "struct_item" | "union_item" => Kind::Struct,
        "enum_item" => Kind::Enum,
        "trait_item" => Kind::Trait,
        "type_item" if public => Kind::Type,
        "const_item" | "static_item" if public && name != "_" => Kind::Constant,
        "macro_definition" => Kind::Macro,
        "use_declaration" => {
            if let Some(argument) = node.child_by_field_name("argument") {
                uses(argument, "", source, public, found);
            }
            return;
        }
        "mod_item" => {
            // The tests of a file are not part of what it does.
            if let Some(body) = node.child_by_field_name("body")
                && (is_test || !attributes.contains("cfg(test)"))
            {
                items(body, source, is_test, found);
            }
            return;
        }
        "impl_item" => return implementation(node, source, found),
        _ => return references(node, "", None, source, found),
    };
    add(node, &name, kind, public, found);
    references(node, &name, None, source, found);
    if kind == Kind::Trait
        && let Some(body) = node.child_by_field_name("body")
    {
        methods(body, &name, public, source, found);
    }
}

fn add(node: Node<'_>, name: &str, kind: Kind, public: bool, found: &mut Found) {
    let (line, lines) = lines(node);
    // The same name can be there twice, for two platforms.
    if !name.is_empty() && !found.names.iter().any(|known| known.name == name) {
        found.names.push(Name { name: name.to_owned(), kind, line, lines, public });
    }
}

/// `Tokens` out of `&'a crate::auth::Tokens<T>`.
fn plain_type(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "type_identifier" => Some(text(node, source).to_owned()),
        "generic_type" => plain_type(node.child_by_field_name("type")?, source),
        "scoped_type_identifier" => field(node, "name", source).map(ToOwned::to_owned),
        "reference_type" => plain_type(node.child_by_field_name("type")?, source),
        _ => None,
    }
}

fn implementation(node: Node<'_>, source: &str, found: &mut Found) {
    let Some(owner) = node.child_by_field_name("type").and_then(|owner| plain_type(owner, source))
    else {
        return references(node, "", None, source, found);
    };
    if let Some(of) = node.child_by_field_name("trait") {
        if let Some(path) = path_of(of, source) {
            let from = owner.clone();
            found.references.push(Reference { from, path, kind: Relation::Extends, method: false });
        }
        if plain_type(of, source).is_some_and(|name| COMMON_TRAITS.contains(&name.as_str())) {
            return references(node, &owner, Some(&owner), source, found);
        }
    }
    if let Some(body) = node.child_by_field_name("body") {
        let public = node.child_by_field_name("trait").is_some();
        methods(body, &owner, public, source, found);
    }
}

fn methods(body: Node<'_>, owner: &str, all_public: bool, source: &str, found: &mut Found) {
    for method in children(body) {
        if !matches!(method.kind(), "function_item" | "function_signature_item") {
            references(method, owner, Some(owner), source, found);
            continue;
        }
        let Some(name) = field(method, "name", source) else { continue };
        let name = format!("{owner}::{name}");
        let public = all_public
            || children(method).first().is_some_and(|child| child.kind() == "visibility_modifier");
        add(method, &name, Kind::Method, public, found);
        references(method, &name, Some(owner), source, found);
    }
}

/// Follows a `use` through its braces: `a::{b, c as d, e::*}`.
fn uses(node: Node<'_>, before: &str, source: &str, public: bool, found: &mut Found) {
    let join =
        |path: &str| if before.is_empty() { path.to_owned() } else { format!("{before}::{path}") };
    let mut bring = |path: String, alias: Option<&str>| {
        let (module, name) = path.rsplit_once("::").unwrap_or(("", &path));
        let (module, name) = if name == "self" {
            module.rsplit_once("::").unwrap_or(("", module))
        } else {
            (module, name)
        };
        let import = Import { module: module.to_owned(), name: Some(name.to_owned()), public };
        found.imports.insert(alias.unwrap_or(name).to_owned(), import);
    };
    match node.kind() {
        "use_as_clause" => {
            if let Some(path) = field(node, "path", source) {
                bring(join(path), field(node, "alias", source));
            }
        }
        "scoped_use_list" => {
            let path = field(node, "path", source).map_or_else(|| before.to_owned(), join);
            if let Some(list) = node.child_by_field_name("list") {
                for child in children(list) {
                    uses(child, &path, source, public, found);
                }
            }
        }
        "use_list" => {
            for child in children(node) {
                uses(child, before, source, public, found);
            }
        }
        "use_wildcard" => {
            if let Some(path) = children(node).first() {
                let module = join(text(*path, source));
                found.globs.push(Import { module, name: None, public });
            }
        }
        _ => bring(join(text(node, source)), None),
    }
}

/// The parts of a path, without its type arguments: `Vec::<u8>::new`.
fn path_of(node: Node<'_>, source: &str) -> Option<Vec<String>> {
    match node.kind() {
        "identifier" | "type_identifier" | "crate" | "self" | "super" | "metavariable" => {
            Some(vec![text(node, source).to_owned()])
        }
        "scoped_identifier" | "scoped_type_identifier" => {
            let mut path = match node.child_by_field_name("path") {
                Some(before) => path_of(before, source)?,
                None => return None,
            };
            path.push(field(node, "name", source)?.to_owned());
            Some(path)
        }
        "generic_type" | "generic_function" => path_of(
            node.child_by_field_name("type").or_else(|| node.child_by_field_name("function"))?,
            source,
        ),
        _ => None,
    }
}

/// Everything a piece of code names. `owner` is the type that `Self` and `self`
/// stand for.
fn references(node: Node<'_>, from: &str, owner: Option<&str>, source: &str, found: &mut Found) {
    let local = local_names(node, source);
    let list = &mut found.references;
    let mut add = |path: Vec<String>, method: bool| {
        list.push(Reference { from: from.to_owned(), path, kind: Relation::Uses, method });
    };
    visit(node, &mut |node| {
        match node.kind() {
            "scoped_identifier" | "scoped_type_identifier" => {
                if let Some(mut path) = path_of(node, source) {
                    if path[0] == "Self"
                        && let Some(owner) = owner
                    {
                        path[0] = owner.to_owned();
                    }
                    add(path, false);
                }
                // The parts of it are no names of their own, but there may be
                // type arguments between them.
                return node.to_string().contains("type_arguments");
            }
            "field_expression" => {
                let called = node.parent().is_some_and(|parent| {
                    parent.kind() == "call_expression"
                        && parent.child_by_field_name("function").is_some_and(|callee| callee == node)
                });
                if called && let Some(name) = field(node, "field", source) {
                    let on_self = field(node, "value", source) == Some("self");
                    match owner {
                        Some(owner) if on_self => add(vec![owner.to_owned(), name.to_owned()], false),
                        _ => add(vec![name.to_owned()], true),
                    }
                }
            }
            // A value hides a function of the same name, except where it is made:
            // `let client = client()`.
            "identifier" if local.contains(text(node, source)) && !is_called(node, source) => {}
            // `title: …` inside of a macro is a field.
            "identifier" if node.next_sibling().is_some_and(|next| text(next, source) == ":") => {}
            "identifier" | "type_identifier" => add(vec![text(node, source).to_owned()], false),
            "attribute_item" | "line_comment" | "block_comment" | "string_literal" => return false,
            _ => {}
        }
        true
    });
}

/// Whether a name is followed by arguments, in code or inside of a macro.
fn is_called(node: Node<'_>, source: &str) -> bool {
    let called = |parent: Node<'_>| {
        parent.kind() == "call_expression" && parent.child_by_field_name("function") == Some(node)
    };
    node.parent().is_some_and(called)
        || node
            .next_sibling()
            .is_some_and(|next| next.kind() == "token_tree" && text(next, source).starts_with('('))
}

/// Names that parameters, `let`, loops, closures and patterns give to values.
fn local_names<'a>(node: Node<'_>, source: &'a str) -> HashSet<&'a str> {
    let mut local = HashSet::new();
    visit(node, &mut |node| {
        let pattern = match node.kind() {
            "parameter" | "let_declaration" | "let_condition" | "for_expression" | "match_arm" => {
                node.child_by_field_name("pattern")
            }
            "closure_parameters" => Some(node),
            _ => None,
        };
        if let Some(pattern) = pattern {
            visit(pattern, &mut |node| {
                if matches!(node.kind(), "identifier" | "shorthand_field_identifier") {
                    local.insert(text(node, source));
                }
                true
            });
        }
        true
    });
    local
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"
//! Tokens of AIs.
use std::sync::Arc;
use crate::{db::Db, error::{Error, Result as Outcome}, projects};
use super::*;
pub use password::MIN;

/// One token.
#[derive(Clone)]
pub struct Tokens { db: Db }

impl Tokens {
    pub fn new(db: Db) -> Self { Self::with(db) }
    fn with(db: Db) -> Self { Self { db } }
    pub async fn create(&self, name: &str) -> Outcome<i64> {
        self.check(name)?;
        projects::find(name).await.map_err(Error::from)
    }
    fn check(&self, _name: &str) -> Outcome<()> { self.db.validate_name(); Ok(()) }
}

impl std::fmt::Display for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("x") }
}

impl Handler for Tokens { fn call(&self) {} }

const PRIVATE: usize = 1;
pub const LIMIT: usize = 80;

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {}
}
"#;

    #[test]
    fn names_are_found_with_their_kind_and_place() {
        let found = read(SOURCE, false);
        let names: Vec<_> =
            found.names.iter().map(|name| (name.name.as_str(), name.kind, name.public)).collect();
        assert_eq!(
            names,
            [
                ("Tokens", Kind::Struct, true),
                ("Tokens::new", Kind::Method, true),
                ("Tokens::with", Kind::Method, false),
                ("Tokens::create", Kind::Method, true),
                ("Tokens::check", Kind::Method, false),
                ("Tokens::call", Kind::Method, true),
                ("LIMIT", Kind::Constant, true),
            ]
        );
        assert_eq!((found.names[0].line, found.names[3].lines), (10, 4));
    }

    #[test]
    fn imports_keep_their_path_and_alias() {
        let found = read(SOURCE, false);
        let import = |name: &str| {
            let import = &found.imports[name];
            (import.module.as_str(), import.name.as_deref().unwrap(), import.public)
        };
        assert_eq!(import("Db"), ("crate::db", "Db", false));
        assert_eq!(import("Outcome"), ("crate::error", "Result", false));
        assert_eq!(import("projects"), ("crate", "projects", false));
        assert_eq!(import("MIN"), ("password", "MIN", true));
        assert_eq!(found.globs[0].module, "super");
    }

    #[test]
    fn references_know_where_they_are_and_what_self_is() {
        let found = read(SOURCE, false);
        let has = |from: &str, path: &[&str], kind: Relation, method: bool| {
            let path = path.iter().map(ToString::to_string).collect();
            let wanted = Reference { from: from.into(), path, kind, method };
            assert!(found.references.contains(&wanted), "{wanted:?}");
        };
        has("Tokens::new", &["Tokens", "with"], Relation::Uses, false);
        has("Tokens::create", &["Tokens", "check"], Relation::Uses, false);
        has("Tokens::create", &["projects", "find"], Relation::Uses, false);
        has("Tokens::check", &["validate_name"], Relation::Uses, true);
        has("Tokens", &["Handler"], Relation::Extends, false);
        has("Tokens", &["Db"], Relation::Uses, false);
    }

    #[test]
    fn a_value_is_not_the_function_of_the_same_name() {
        let source = "fn title() {} fn client() {} fn job() {}\n\
                      fn show(title: &str) { let client = client(); println!(\"{}\", title); run(client, job, json!({ work: 1 })); } fn work() {}";
        let found = read(source, false);
        let used: Vec<_> = found
            .references
            .iter()
            .filter(|one| one.from == "show" && !one.method)
            .map(|one| one.path.join("::"))
            .collect();
        assert!(used.contains(&"client".to_owned()) && used.contains(&"job".to_owned()), "{used:?}");
        assert!(!used.contains(&"title".to_owned()) && !used.contains(&"work".to_owned()), "{used:?}");
    }

    #[test]
    fn tests_are_names_only_in_a_test_file() {
        let source = "mod inner { #[tokio::test]\nasync fn it_works() {} }";
        assert_eq!(read(source, true).names[0].kind, Kind::Test);
        assert!(read(&format!("#[cfg(test)]\n{source}"), false).names.is_empty());
    }
}

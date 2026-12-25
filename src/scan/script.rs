//! What a TypeScript or JavaScript file defines and uses.

use std::collections::HashSet;

use tree_sitter::{Language, Node};

use super::{
    Found, Import, Kind, Name, Reference, Relation,
    tree::{children, field, lines, parse, text, visit},
};

pub fn read(source: &str, path: &str) -> Found {
    // `<T>(x: T) => x` is a function in one of them and an element in the other.
    let plain = path.ends_with(".ts") || path.ends_with(".mts") || path.ends_with(".cts");
    let language: Language = if plain {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    } else {
        tree_sitter_typescript::LANGUAGE_TSX.into()
    };
    let mut found = Found::default();
    let Some(tree) = parse(&language, source) else { return found };
    let reader = Reader { source, markup: !plain };
    for node in children(tree.root_node()) {
        reader.statement(node, false, &mut found);
    }
    found.references.sort_unstable();
    found.references.dedup();
    found
}

struct Reader<'a> {
    source: &'a str,
    /// Whether the file can hold elements, so that `Page` is a component.
    markup: bool,
}

/// The text of a string without its quotes.
fn unquoted<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    text(node, source).trim_matches(['"', '\'', '`'])
}

impl Reader<'_> {
    fn statement(&self, node: Node<'_>, public: bool, found: &mut Found) {
        match node.kind() {
            "import_statement" => self.import(node, found),
            "export_statement" => self.export(node, found),
            "function_declaration" | "generator_function_declaration" | "function_signature" => {
                let name = field(node, "name", self.source).unwrap_or("default");
                self.define(node, node, name, self.function_kind(name), public, found);
            }
            "class_declaration" | "abstract_class_declaration" | "class" => {
                self.class(node, field(node, "name", self.source).unwrap_or("default"), public, found);
            }
            "interface_declaration" => self.named(node, Kind::Interface, public, found),
            "type_alias_declaration" => self.named(node, Kind::Type, public, found),
            "enum_declaration" => self.named(node, Kind::Enum, public, found),
            "lexical_declaration" | "variable_declaration" => {
                for declarator in children(node) {
                    self.variable(declarator, public, found);
                }
            }
            "ambient_declaration" => {
                for child in children(node) {
                    self.statement(child, public, found);
                }
            }
            "comment" => {}
            _ => self.references(node, "", None, found),
        }
    }

    fn function_kind(&self, name: &str) -> Kind {
        if self.markup && name.starts_with(char::is_uppercase) {
            Kind::Component
        } else {
            Kind::Function
        }
    }

    fn named(&self, node: Node<'_>, kind: Kind, public: bool, found: &mut Found) {
        if let Some(name) = field(node, "name", self.source) {
            self.define(node, node, name, kind, public, found);
        }
    }

    /// Adds a name, and what is used where it is defined.
    fn define(
        &self,
        whole: Node<'_>,
        body: Node<'_>,
        name: &str,
        kind: Kind,
        public: bool,
        found: &mut Found,
    ) {
        self.add(whole, name, kind, public, found);
        self.references(body, name, None, found);
    }

    fn add(&self, node: Node<'_>, name: &str, kind: Kind, public: bool, found: &mut Found) {
        // An overloaded function is there once for each of its signatures.
        if let Some(known) = found.names.iter_mut().find(|known| known.name == name) {
            known.public |= public;
            return;
        }
        let (line, lines) = lines(node);
        found.names.push(Name { name: name.to_owned(), kind, line, lines, public });
    }

    fn variable(&self, node: Node<'_>, public: bool, found: &mut Found) {
        if node.kind() != "variable_declarator" {
            return;
        }
        let value = node.child_by_field_name("value");
        let name = node.child_by_field_name("name").filter(|name| name.kind() == "identifier");
        let Some(name) = name.map(|name| text(name, self.source)) else {
            return self.references(node, "", None, found);
        };
        if let Some(value) = value {
            if value.kind() == "class" {
                return self.class(value, name, public, found);
            }
            if value.kind() == "call_expression"
                && field(value, "function", self.source) == Some("require")
            {
                if let Some(module) = self.first_argument(value) {
                    let import = Import { module, name: None, public };
                    found.imports.insert(name.to_owned(), import);
                }
                return;
            }
        }
        let function = value.is_some_and(|value| {
            matches!(value.kind(), "arrow_function" | "function_expression" | "generator_function")
        });
        // What is neither a function nor shared is a detail of the file.
        let kind = if function { self.function_kind(name) } else { Kind::Constant };
        if function || public {
            self.define(node, node, name, kind, public, found);
        } else {
            self.references(node, "", None, found);
        }
    }

    fn class(&self, node: Node<'_>, name: &str, public: bool, found: &mut Found) {
        self.add(node, name, Kind::Class, public, found);
        for part in children(node) {
            match part.kind() {
                "class_heritage" => {
                    visit(part, &mut |node| {
                        if matches!(node.kind(), "identifier" | "type_identifier") {
                            let path = vec![text(node, self.source).to_owned()];
                            let from = name.to_owned();
                            let kind = Relation::Extends;
                            found.references.push(Reference { from, path, kind, method: false });
                        }
                        !matches!(node.kind(), "type_arguments")
                    });
                }
                "class_body" => {
                    for member in children(part) {
                        self.member(member, name, found);
                    }
                }
                _ => {}
            }
        }
    }

    fn member(&self, node: Node<'_>, class: &str, found: &mut Found) {
        let function = node.kind() == "method_definition"
            || node.child_by_field_name("value").is_some_and(|value| value.kind() == "arrow_function");
        let own = field(node, "name", self.source).filter(|_| function);
        let Some(own) = own else { return self.references(node, class, Some(class), found) };
        let name = format!("{class}.{own}");
        if own != "constructor" {
            let private = own.starts_with('#')
                || children(node).first().is_some_and(|first| {
                    first.kind() == "accessibility_modifier" && text(*first, self.source) != "public"
                });
            self.add(node, &name, Kind::Method, !private, found);
            self.references(node, &name, Some(class), found);
        } else {
            self.references(node, class, Some(class), found);
        }
    }

    fn import(&self, node: Node<'_>, found: &mut Found) {
        let Some(module) = node.child_by_field_name("source") else { return };
        let module = unquoted(module, self.source).to_owned();
        let clause = children(node).into_iter().find(|child| child.kind() == "import_clause");
        let Some(clause) = clause else {
            found.mentions.push((module, Relation::Imports));
            return;
        };
        let mut bring = |here: &str, name: Option<&str>| {
            let import =
                Import { module: module.clone(), name: name.map(ToOwned::to_owned), public: false };
            found.imports.insert(here.to_owned(), import);
        };
        for part in children(clause) {
            match part.kind() {
                "identifier" => bring(text(part, self.source), Some("default")),
                "namespace_import" => {
                    if let Some(name) = children(part).first() {
                        bring(text(*name, self.source), None);
                    }
                }
                "named_imports" => {
                    for one in children(part) {
                        if let Some(name) = field(one, "name", self.source) {
                            bring(field(one, "alias", self.source).unwrap_or(name), Some(name));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn export(&self, node: Node<'_>, found: &mut Found) {
        if let Some(declaration) = node.child_by_field_name("declaration") {
            return self.statement(declaration, true, found);
        }
        let module = node.child_by_field_name("source").map(|module| unquoted(module, self.source));
        if let Some(value) = node.child_by_field_name("value") {
            return match value.kind() {
                "class" => self.class(value, "default", true, found),
                "arrow_function" | "function_expression" => {
                    self.define(node, value, "default", Kind::Function, true, found);
                }
                "identifier" => {
                    // `export default thing` gives the thing a second name.
                    let here = text(value, self.source).to_owned();
                    if let Some(name) = found.names.iter_mut().find(|name| name.name == here) {
                        name.public = true;
                    }
                    let import = Import { module: String::new(), name: Some(here), public: true };
                    found.imports.insert("default".into(), import);
                }
                _ => self.define(node, value, "default", Kind::Constant, true, found),
            };
        }
        let clause = children(node).into_iter().find(|child| child.kind() == "export_clause");
        let Some(clause) = clause else {
            if let Some(module) = module {
                found.globs.push(Import { module: module.to_owned(), name: None, public: true });
            }
            return;
        };
        for one in children(clause) {
            let Some(name) = field(one, "name", self.source) else { continue };
            let shared = field(one, "alias", self.source).unwrap_or(name);
            match module {
                Some(module) => {
                    let import =
                        Import { module: module.to_owned(), name: Some(name.to_owned()), public: true };
                    found.imports.insert(shared.to_owned(), import);
                }
                None => match found.names.iter_mut().find(|known| known.name == name) {
                    Some(known) => known.public = true,
                    // Shared further down than it is defined, or only passed on.
                    None => {
                        if let Some(import) = found.imports.get_mut(name) {
                            import.public = true;
                        }
                    }
                },
            }
        }
    }

    fn first_argument(&self, call: Node<'_>) -> Option<String> {
        let argument = *children(call.child_by_field_name("arguments")?).first()?;
        (argument.kind() == "string").then(|| unquoted(argument, self.source).to_owned())
    }

    /// Everything a piece of code names. `class` is what `this` stands for.
    fn references(&self, node: Node<'_>, from: &str, class: Option<&str>, found: &mut Found) {
        let local = self.local_names(node);
        let source = self.source;
        let mut list = Vec::new();
        let mut mentions = Vec::new();
        let mut add = |path: Vec<String>, kind: Relation, method: bool| {
            if method || !local.contains(path[0].as_str()) {
                list.push(Reference { from: from.to_owned(), path, kind, method });
            }
        };
        visit(node, &mut |node| {
            match node.kind() {
                "jsx_opening_element" | "jsx_self_closing_element" => {
                    if let Some(name) = node.child_by_field_name("name") {
                        let path: Vec<_> =
                            text(name, source).split('.').map(ToOwned::to_owned).collect();
                        // `<div>` is not a name of ours.
                        if path.len() > 1 || path[0].starts_with(char::is_uppercase) {
                            add(path, Relation::Renders, false);
                        }
                    }
                }
                "call_expression" => {
                    let Some(function) = node.child_by_field_name("function") else { return true };
                    if function.kind() == "import" {
                        if let Some(module) = self.first_argument(node) {
                            mentions.push((module, Relation::Imports));
                        }
                    } else if function.kind() == "member_expression"
                        && let Some(name) = field(function, "property", source)
                    {
                        match (field(function, "object", source), class) {
                            (Some("this"), Some(class)) => {
                                add(vec![class.to_owned(), name.to_owned()], Relation::Uses, false);
                            }
                            _ => add(vec![name.to_owned()], Relation::Uses, true),
                        }
                    }
                }
                "member_expression" | "nested_identifier" | "nested_type_identifier" => {
                    let object =
                        node.child_by_field_name("object").or(node.child_by_field_name("module"));
                    let property = field(node, "property", source).or(field(node, "name", source));
                    if let (Some(object), Some(property)) = (object, property)
                        && object.kind() == "identifier"
                    {
                        let path = vec![text(object, source).to_owned(), property.to_owned()];
                        add(path, Relation::Uses, false);
                    }
                }
                "identifier" | "type_identifier" | "shorthand_property_identifier" => {
                    let element = node.parent().is_some_and(|parent| parent.kind().starts_with("jsx_"));
                    if !element {
                        add(vec![text(node, source).to_owned()], Relation::Uses, false);
                    }
                }
                "comment" | "string" => return false,
                _ => {}
            }
            true
        });
        found.references.extend(list);
        found.mentions.extend(mentions);
    }

    /// Names a function gives to its own values. They hide what is outside.
    fn local_names(&self, node: Node<'_>) -> HashSet<&str> {
        let mut local = HashSet::new();
        let mut names = |pattern: Node<'_>| {
            visit(pattern, &mut |node| {
                if matches!(node.kind(), "identifier" | "shorthand_property_identifier_pattern") {
                    local.insert(text(node, self.source));
                }
                // `{ size = LIMIT }` uses LIMIT, and `(name: Name)` uses Name.
                !matches!(node.kind(), "type_annotation" | "assignment_pattern") || node == pattern
            });
        };
        visit(node, &mut |inner| {
            match inner.kind() {
                "required_parameter" | "optional_parameter" => {
                    if let Some(pattern) = inner.child_by_field_name("pattern") {
                        names(pattern);
                    }
                }
                "variable_declarator" if inner != node => {
                    if let Some(pattern) = inner.child_by_field_name("name") {
                        names(pattern);
                    }
                }
                "arrow_function" => {
                    if let Some(parameter) = inner.child_by_field_name("parameter") {
                        names(parameter);
                    }
                }
                "for_in_statement" => {
                    if let Some(left) = inner.child_by_field_name("left") {
                        names(left);
                    }
                }
                "function_declaration" if inner != node => {
                    if let Some(name) = inner.child_by_field_name("name") {
                        names(name);
                    }
                }
                _ => {}
            }
            true
        });
        local
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"
import * as Primitive from '@ui/dialog'
import { get, type Page as PageType } from './client'
import Button from './button'
import './app.css'
export * from './shapes'
export { copy as duplicate } from './copy'

export type Props = { page: PageType }

export function Dialog(props: Props) {
  const page = get(props.page)
  const close = () => shut(page)
  return <Primitive.Root><Button onClick={close} /><div /></Primitive.Root>
}

const shut = (page: PageType) => window.close()
const limit = 3
export const query = { limit, load: () => import('./heavy') }

class Store extends Base<Props> {
  private cache = new Map()
  constructor() { super(); this.fill() }
  fill() { this.store(get('/')) }
  #hidden() {}
}
export default Store
"#;

    #[test]
    fn names_are_found_with_their_kind() {
        let found = read(SOURCE, "dialog.tsx");
        let names: Vec<_> =
            found.names.iter().map(|name| (name.name.as_str(), name.kind, name.public)).collect();
        assert_eq!(
            names,
            [
                ("Props", Kind::Type, true),
                ("Dialog", Kind::Component, true),
                ("shut", Kind::Function, false),
                ("query", Kind::Constant, true),
                ("Store", Kind::Class, true),
                ("Store.fill", Kind::Method, true),
                ("Store.#hidden", Kind::Method, false),
            ]
        );
    }

    #[test]
    fn imports_and_exports_are_told_apart() {
        let found = read(SOURCE, "dialog.tsx");
        let import = |name: &str| {
            let import = &found.imports[name];
            (import.module.as_str(), import.name.as_deref(), import.public)
        };
        assert_eq!(import("Primitive"), ("@ui/dialog", None, false));
        assert_eq!(import("PageType"), ("./client", Some("Page"), false));
        assert_eq!(import("Button"), ("./button", Some("default"), false));
        assert_eq!(import("duplicate"), ("./copy", Some("copy"), true));
        assert_eq!(import("default"), ("", Some("Store"), true));
        assert_eq!(found.globs[0].module, "./shapes");
        let mentioned: Vec<_> = found.mentions.iter().map(|(module, _)| module.as_str()).collect();
        assert_eq!(mentioned, ["./app.css", "./heavy"]);
    }

    #[test]
    fn references_leave_out_what_is_local() {
        let found = read(SOURCE, "dialog.tsx");
        let has = |from: &str, path: &[&str], kind: Relation| {
            let path: Vec<_> = path.iter().map(ToString::to_string).collect();
            found
                .references
                .iter()
                .any(|one| one.from == from && one.path == path && one.kind == kind && !one.method)
        };
        assert!(has("Dialog", &["get"], Relation::Uses));
        assert!(has("Dialog", &["shut"], Relation::Uses));
        assert!(has("Dialog", &["Button"], Relation::Renders));
        assert!(has("Dialog", &["Primitive", "Root"], Relation::Renders));
        assert!(has("Store", &["Base"], Relation::Extends));
        assert!(has("Store", &["Store", "fill"], Relation::Uses));
        assert!(!has("Dialog", &["page"], Relation::Uses));
        assert!(!has("Dialog", &["close"], Relation::Uses));
        assert!(!has("Dialog", &["div"], Relation::Renders));
    }
}

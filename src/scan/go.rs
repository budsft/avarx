//! What a Go file defines and uses.

use tree_sitter::Node;

use super::{
    Found, Import, Kind, Name, Reference, Relation,
    tree::{children, field, lines, parse, text, visit},
    values::{Chain, Path, Values},
};

struct Reader<'a> {
    source: &'a str,
    is_test: bool,
}

pub fn read(source: &str, is_test: bool) -> Found {
    let mut found = Found::default();
    let Some(tree) = parse(&tree_sitter_go::LANGUAGE.into(), source) else { return found };
    let reader = Reader { source, is_test };
    let mut values = Values::default();
    let mut is_program = false;
    for node in children(tree.root_node()) {
        match node.kind() {
            "package_clause" => is_program = text(node, source).ends_with(" main"),
            "import_declaration" => visit(node, &mut |node| {
                reader.import(node, &mut found);
                true
            }),
            "function_declaration" | "method_declaration" => {
                reader.function(node, &mut values, &mut found);
            }
            "type_declaration" => {
                for one in children(node) {
                    reader.definition(one, &mut values, &mut found);
                }
            }
            "const_declaration" => reader.constants(node, &mut values, &mut found),
            "var_declaration" => visit(node, &mut |node| {
                if node.kind() == "var_spec" {
                    reader.variable(node, &mut values, &mut found);
                }
                matches!(node.kind(), "var_declaration" | "var_spec_list")
            }),
            "comment" => {}
            _ => reader.references(node, "", &mut found),
        }
    }
    found.entry = is_program && found.names.iter().any(|name| name.name == "main");
    found.types.extend(values.known());
    found.references.sort_unstable();
    found.references.dedup();
    found
}

/// In Go, a capital letter shares a name with other packages.
fn is_public(name: &str) -> bool {
    name.starts_with(char::is_uppercase)
}

/// The name a package is used by, judged by its address: `chi` for
/// `github.com/go-chi/chi/v5`.
fn package_name(address: &str) -> &str {
    let mut parts = address.rsplit('/');
    let last = parts.next().unwrap_or(address);
    let is_version = last
        .strip_prefix('v')
        .is_some_and(|rest| rest.starts_with(|digit: char| digit.is_ascii_digit()));
    if is_version { parts.next().unwrap_or(last) } else { last }
}

fn names_of<'a>(node: Node<'_>, source: &'a str) -> Vec<&'a str> {
    let mut cursor = node.walk();
    node.children_by_field_name("name", &mut cursor).map(|name| text(name, source)).collect()
}

/// What stands on one side of `a, err := open()`.
fn side<'a>(node: Node<'a>, name: &str) -> Vec<Node<'a>> {
    node.child_by_field_name(name).map(children).unwrap_or_default()
}

fn add(node: Node<'_>, name: &str, kind: Kind, public: bool, found: &mut Found) {
    // A file can have several `init`.
    if name != "_" && !found.names.iter().any(|known| known.name == name) {
        let (line, lines) = lines(node);
        found.names.push(Name { name: name.to_owned(), kind, line, lines, public });
    }
}

impl<'a> Reader<'a> {
    fn import(&self, node: Node<'_>, found: &mut Found) {
        if node.kind() != "import_spec" {
            return;
        }
        let address = field(node, "path", self.source).unwrap_or_default().trim_matches(['"', '`']);
        let import = Import { module: address.to_owned(), name: None, public: false };
        match field(node, "name", self.source) {
            Some("_") => found.mentions.push((address.to_owned(), Relation::Imports)),
            Some(".") => found.globs.push(import),
            name => {
                found.imports.insert(name.unwrap_or(package_name(address)).to_owned(), import);
            }
        }
    }

    fn function(&self, node: Node<'a>, values: &mut Values, found: &mut Found) {
        let Some(own) = field(node, "name", self.source) else { return };
        let receiver = side(node, "receiver").first().and_then(|one| one.child_by_field_name("type"));
        let owner = receiver.and_then(|receiver| self.type_of(receiver)).map(|path| path.concat());
        let is_test = self.is_test
            && ["Test", "Benchmark", "Example", "Fuzz"].iter().any(|start| own.starts_with(start));
        let (name, kind, public) = match &owner {
            Some(owner) => (format!("{owner}.{own}"), Kind::Method, is_public(owner) && is_public(own)),
            None if is_test => (own.to_owned(), Kind::Test, true),
            None => (own.to_owned(), Kind::Function, is_public(own)),
        };
        add(node, &name, kind, public, found);
        if let Some(result) = node.child_by_field_name("result") {
            // Of `(*Store, error)` the first one counts.
            let first = children(result).first().copied().filter(|_| result.kind() == "parameter_list");
            let result = first.map_or(Some(result), |first| first.child_by_field_name("type"));
            values.declare(&format!("{name}()"), result.and_then(|result| self.type_of(result)));
        }
        self.references(node, &name, found);
    }

    fn definition(&self, node: Node<'a>, values: &mut Values, found: &mut Found) {
        let Some(name) = field(node, "name", self.source) else { return };
        let Some(what) = node.child_by_field_name("type") else { return };
        let kind = match what.kind() {
            "struct_type" => Kind::Struct,
            "interface_type" => Kind::Interface,
            _ => Kind::Type,
        };
        add(node, name, kind, is_public(name), found);
        let extend = |inner: Node<'a>, found: &mut Found| {
            let path = self.type_of(inner);
            if let Some(path) = &path {
                let (from, path) = (name.to_owned(), path.clone());
                found.references.push(Reference { from, path, kind: Relation::Extends, method: false });
            }
            path
        };
        match what.kind() {
            "struct_type" => {
                for one in children(what).into_iter().flat_map(children) {
                    let Some(inner) = one.child_by_field_name("type") else { continue };
                    let names = names_of(one, self.source);
                    for field in &names {
                        values.declare(&format!("{name}.{field}"), self.type_of(inner));
                    }
                    // Without a name, everything the other one can do is passed on.
                    if names.is_empty()
                        && let Some(path) = extend(inner, found)
                    {
                        let field = path.last().cloned().unwrap_or_default();
                        values.declare(&format!("{name}.{field}"), Some(path));
                    }
                }
            }
            "interface_type" => {
                for one in children(what).into_iter().filter(|one| one.kind() == "type_elem") {
                    if let [only] = children(one).as_slice() {
                        extend(*only, found);
                    }
                }
            }
            _ => values.declare(name, self.type_of(what)),
        }
        self.references(node, name, found);
    }

    /// `StatusOpen Status = iota` is a value of Status and belongs to it. Other
    /// constants stand for themselves.
    fn constants(&self, node: Node<'a>, values: &mut Values, found: &mut Found) {
        let mut group = None;
        for one in children(node).into_iter().filter(|one| one.kind() == "const_spec") {
            if let Some(what) = one.child_by_field_name("type") {
                group = self.type_of(what);
            } else if one.child_by_field_name("value").is_some() {
                group = None;
            }
            // `string` is a type as well, but none of ours.
            let of = group
                .as_ref()
                .filter(|path| path.len() == 1)
                .and_then(|path| found.names.iter_mut().find(|name| name.name == path[0]));
            let is_value = of.is_some();
            if let Some(of) = of {
                of.kind = Kind::Enum;
            }
            for name in names_of(one, self.source) {
                values.declare(name, group.clone());
                if is_public(name) && !is_value {
                    add(one, name, Kind::Constant, true, found);
                }
            }
            self.references(one, "", found);
        }
    }

    fn variable(&self, node: Node<'a>, values: &mut Values, found: &mut Found) {
        let names = names_of(node, self.source);
        for (name, what) in self.declared(node, &Values::default()) {
            // `var _ Store = …` gives nothing a name.
            if name != "_" {
                values.declare(name, what);
            }
        }
        // `var _ Store = (*Postgres)(nil)` has the compiler check what this is.
        if names == ["_"]
            && let Some(what) = node.child_by_field_name("type").and_then(|what| self.type_of(what))
            && let [value] = side(node, "value").as_slice()
        {
            let whose = self.path_of(*value, &Values::default(), &mut Vec::new());
            if let Some([whose]) = whose.as_deref() {
                let from = whose.trim_end_matches("()").to_owned();
                let kind = Relation::Extends;
                found.references.push(Reference { from, path: what, kind, method: false });
                return;
            }
        }
        for name in &names {
            if is_public(name) {
                add(node, name, Kind::Constant, true, found);
            }
        }
        let from = names.first().filter(|name| is_public(name)).copied().unwrap_or_default();
        self.references(node, from, found);
    }

    /// The names in `var a, b Store` or `store, err := NewStore()`, and what they
    /// are. Of a call with several results, the first one counts.
    fn declared(&self, node: Node<'a>, local: &Values) -> Vec<(&'a str, Option<Path>)> {
        let (names, right) = if node.kind() == "var_spec" {
            (names_of(node, self.source), side(node, "value"))
        } else {
            let left = side(node, "left");
            (left.iter().map(|one| text(*one, self.source)).collect(), side(node, "right"))
        };
        let what = node.child_by_field_name("type");
        let of = |index: usize| match what {
            Some(what) => self.type_of(what),
            None => self.path_of(*right.get(index)?, local, &mut Vec::new()),
        };
        names.into_iter().enumerate().map(|(index, name)| (name, of(index))).collect()
    }

    /// The name of a type: `store`, `Store` for `*store.Store[T]`.
    fn type_of(&self, node: Node<'_>) -> Option<Path> {
        match node.kind() {
            "type_identifier" => Some(vec![text(node, self.source).to_owned()]),
            "qualified_type" => Some(vec![
                field(node, "package", self.source)?.to_owned(),
                field(node, "name", self.source)?.to_owned(),
            ]),
            "generic_type" => self.type_of(node.child_by_field_name("type")?),
            "pointer_type" | "parenthesized_type" => self.type_of(*children(node).first()?),
            _ => None,
        }
    }

    /// The path of an expression. What is no part of it goes to `rest`.
    fn path_of(&self, mut node: Node<'a>, local: &Values, rest: &mut Vec<Node<'a>>) -> Option<Path> {
        let mut chain = Chain::default();
        loop {
            match node.kind() {
                "identifier" => return Some(chain.after(local.begin(text(node, self.source))?)),
                "type_identifier" | "qualified_type" => return Some(chain.after(self.type_of(node)?)),
                "selector_expression" => {
                    chain.part(field(node, "field", self.source)?);
                    node = node.child_by_field_name("operand")?;
                }
                "call_expression" => {
                    rest.extend(node.child_by_field_name("type_arguments"));
                    let arguments = node.child_by_field_name("arguments")?;
                    node = node.child_by_field_name("function")?;
                    if text(node, self.source) == "new" {
                        return Some(chain.after(self.type_of(*children(arguments).first()?)?));
                    }
                    rest.push(arguments);
                    chain.call();
                }
                // `Store{…}` makes one, and so do `Store(…)` and `value.(Store)`.
                "composite_literal" | "type_conversion_expression" | "type_assertion_expression" => {
                    rest.extend(node.child_by_field_name("body"));
                    rest.extend(node.child_by_field_name("operand"));
                    let what = node.child_by_field_name("type")?;
                    // It can name more than one type: `Set[User]`, `[]User`.
                    rest.push(what);
                    return Some(chain.after(self.type_of(what)?));
                }
                "parenthesized_expression" => node = *children(node).first()?,
                // `&store` and `*store`, but not `<-stores`.
                "unary_expression" if text(node, self.source).starts_with(['&', '*']) => {
                    node = node.child_by_field_name("operand")?;
                }
                _ => {
                    rest.push(node);
                    return None;
                }
            }
        }
    }

    /// Everything a piece of code names.
    fn references(&self, node: Node<'a>, from: &str, found: &mut Found) {
        let local = self.local_values(node);
        let mut waiting = vec![node];
        while let Some(node) = waiting.pop() {
            visit(node, &mut |node| match node.kind() {
                "identifier"
                | "type_identifier"
                | "qualified_type"
                | "selector_expression"
                | "call_expression"
                | "composite_literal" => {
                    if !self.is_field(node) {
                        let path = self.path_of(node, &local, &mut waiting);
                        let last = node
                            .child_by_field_name("function")
                            .and_then(|function| field(function, "field", self.source));
                        found.refer(from, path, last);
                    }
                    false
                }
                "comment" | "interpreted_string_literal" | "raw_string_literal" => false,
                _ => true,
            });
        }
    }

    /// `Name` in `User{Name: name}`. In a map or a list it would be a value.
    fn is_field(&self, node: Node<'_>) -> bool {
        let Some(element) = node.parent().filter(|parent| parent.kind() == "literal_element") else {
            return false;
        };
        let Some(pair) = element.parent().filter(|pair| pair.kind() == "keyed_element") else {
            return false;
        };
        let of_map = || {
            let literal = pair.parent()?.parent()?;
            let what = literal.child_by_field_name("type")?.kind();
            Some(matches!(what, "map_type" | "array_type" | "implicit_length_array_type" | "slice_type"))
        };
        pair.child_by_field_name("key") == Some(element) && of_map() != Some(true)
    }

    /// The parameters and variables of a function, and what they are.
    fn local_values(&self, whole: Node<'a>) -> Values {
        let mut values = Values::default();
        visit(whole, &mut |node| {
            let names = match node.kind() {
                "var_spec" | "const_spec" if node == whole => return true,
                "var_spec" | "short_var_declaration" => self.declared(node, &values),
                "parameter_declaration" => {
                    let what = node.child_by_field_name("type").and_then(|what| self.type_of(what));
                    names_of(node, self.source).into_iter().map(|name| (name, what.clone())).collect()
                }
                // Of these, only the names are known.
                "variadic_parameter_declaration" | "type_parameter_declaration" | "const_spec" => {
                    names_of(node, self.source).into_iter().map(|name| (name, None)).collect()
                }
                "range_clause" | "receive_statement" | "type_switch_statement" => {
                    let left = if node.kind() == "type_switch_statement" { "alias" } else { "left" };
                    side(node, left).iter().map(|one| (text(*one, self.source), None)).collect()
                }
                _ => Vec::new(),
            };
            for (name, what) in names {
                values.assign(name, what);
            }
            true
        });
        // `_` is nothing, wherever it stands.
        values.declare("_", None);
        values
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"
package main

import (
	"fmt"
	_ "shop/drivers"
	. "shop/rules"
	db "shop/store"
	"github.com/go-chi/chi/v5"
)

type Status int

const (
	Open Status = iota
	Closed
)
const Limit, small = 3, 1

var ErrGone = errors.New("gone")
var _ Handler = (*Server)(nil)
var fallback *db.Store

type Handler interface {
	fmt.Stringer
	Handle(name string) error
}

type Server struct {
	*Base
	store, other *db.Store
	byName map[string]User
}

func NewServer(s *db.Store) (*Server, error) { return &Server{store: s}, nil }

func (s *Server) Run(names ...string) error {
	server, err := NewServer(nil)
	if err != nil { return err }
	server.store.Find(Limit)
	for _, one := range names { one.Trim() }
	users := map[Status]string{Open: "x"}
	user := User{Name: small}
	user.Greet(func(b db.Row) { b.Lock() })
	db.New(users).Find(new(Config).Load())
	s.byName[one].Rename()
	return s.stop()
}

func (s *Server) stop() error { return ErrGone }
func main() { chi.NewRouter() }
func init() {}
func init() {}
"#;

    fn path(parts: &str) -> Path {
        parts.split(' ').map(ToOwned::to_owned).collect()
    }

    #[test]
    fn names_are_found_with_their_kind() {
        let found = read(SOURCE, false);
        let names: Vec<_> =
            found.names.iter().map(|name| (name.name.as_str(), name.kind, name.public)).collect();
        assert_eq!(
            names,
            [
                // Its values belong to it.
                ("Status", Kind::Enum, true),
                ("Limit", Kind::Constant, true),
                ("ErrGone", Kind::Constant, true),
                ("Handler", Kind::Interface, true),
                ("Server", Kind::Struct, true),
                ("NewServer", Kind::Function, true),
                ("Server.Run", Kind::Method, true),
                ("Server.stop", Kind::Method, false),
                ("main", Kind::Function, false),
                ("init", Kind::Function, false),
            ]
        );
        assert!(found.entry);
        assert!(!read("package shop\nfunc main() {}", false).entry);
        let test = read("package shop\nfunc TestRun(t *testing.T) {}\nfunc helper() {}", true);
        assert_eq!((test.names[0].kind, test.names[1].kind), (Kind::Test, Kind::Function));
    }

    #[test]
    fn packages_are_known_by_the_name_they_have_here() {
        let found = read(SOURCE, false);
        assert_eq!(found.imports["db"].module, "shop/store");
        assert_eq!(found.imports["chi"].module, "github.com/go-chi/chi/v5");
        assert_eq!(found.globs[0].module, "shop/rules");
        assert_eq!(found.mentions, [("shop/drivers".to_owned(), Relation::Imports)]);
        assert!(!found.imports.contains_key("_"));
    }

    #[test]
    fn values_are_what_the_code_says() {
        let found = read(SOURCE, false);
        let is = |name: &str| found.types.get(name).cloned();
        assert_eq!(is("Server.store"), Some(path("db Store")));
        assert_eq!(is("Server.Base"), Some(path("Base")));
        assert_eq!(is("NewServer()"), Some(path("Server")));
        assert_eq!(is("Closed"), Some(path("Status")));
        assert_eq!(is("fallback"), Some(path("db Store")));
        assert_eq!((is("Server.byName"), is("_")), (None, None));
    }

    #[test]
    fn references_begin_at_what_a_value_is() {
        let found = read(SOURCE, false);
        let has = |from: &str, parts: &str, kind: Relation, method: bool| {
            let wanted = Reference { from: from.into(), path: path(parts), kind, method };
            found.references.contains(&wanted)
        };
        for parts in [
            "NewServer()",
            "NewServer() store Find()",
            "Limit",
            "Open",
            "User Greet()",
            "db Row Lock()",
            "db New()",
            "db New() Find()",
            "Config Load()",
            "Server stop()",
        ] {
            assert!(
                has("Server.Run", parts, Relation::Uses, false),
                "{parts}\nis not in {:#?}",
                found.references
            );
        }
        assert!(has("Server", "Base", Relation::Extends, false));
        assert!(has("Server", "Handler", Relation::Extends, false));
        assert!(has("Handler", "fmt Stringer", Relation::Extends, false));
        assert!(has("Server.Run", "Trim", Relation::Uses, true));
        assert!(has("Server.Run", "Rename", Relation::Uses, true));
        // A field, a variable, and nothing at all.
        for parts in ["Name", "user", "one", "_"] {
            assert!(!has("Server.Run", parts, Relation::Uses, false), "{parts}");
        }
    }
}

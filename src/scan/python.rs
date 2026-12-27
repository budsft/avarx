//! What a Python file defines and uses.

use tree_sitter::Node;

use super::{
    Found, Import, Kind, Name, Reference, Relation,
    tree::{children, field, lines, parse, text, visit},
    values::{Chain, Path, Values},
};

/// `Optional[User]` stands for what is inside of it.
const WRAPPERS: &[&str] = &["Annotated", "ClassVar", "Final", "Mapped", "Optional", "Type", "type"];
/// Servers look for one of these in a file and start it.
const PROGRAMS: &[&str] = &["FastAPI()", "Flask()", "Litestar()", "Quart()", "Sanic()", "Starlette()"];
const ENUMS: &[&str] = &["Enum", "Flag", "IntEnum", "IntFlag", "StrEnum"];

/// The class that a piece of code belongs to.
#[derive(Clone, Copy)]
struct Class<'a> {
    name: &'a str,
    /// What `super()` is, if there is only one class it can be.
    base: Option<&'a Path>,
}

struct Reader<'a> {
    source: &'a str,
    is_test: bool,
}

pub fn read(source: &str, is_test: bool) -> Found {
    let mut found = Found::default();
    let Some(tree) = parse(&tree_sitter_python::LANGUAGE.into(), source) else { return found };
    let reader = Reader { source, is_test };
    // Some imports stand inside of functions, to avoid a circle.
    visit(tree.root_node(), &mut |node| {
        reader.import(node, &mut found);
        true
    });
    let mut values = Values::default();
    reader.statement(tree.root_node(), &mut values, &mut found);
    found.types.extend(values.known());
    found.references.sort_unstable();
    found.references.dedup();
    found
}

/// `_name` is for the file or class it is in.
fn is_public(name: &str) -> bool {
    !name.starts_with('_')
}

/// Python calls `__enter__` and the like by itself. They say nothing about a
/// project, and what they use is used by their class.
fn is_special(name: &str) -> bool {
    name.starts_with("__") && name.ends_with("__")
}

impl<'a> Reader<'a> {
    fn import(&self, node: Node<'_>, found: &mut Found) {
        let module = match node.kind() {
            "import_statement" => None,
            "import_from_statement" => field(node, "module_name", self.source),
            _ => return,
        };
        let mut cursor = node.walk();
        for one in node.children_by_field_name("name", &mut cursor) {
            let name = field(one, "name", self.source).unwrap_or(text(one, self.source));
            let here = field(one, "alias", self.source).unwrap_or(name);
            // Everything a file has can be had from it, also what it imports.
            let import = match module {
                Some(module) => {
                    Import { module: module.to_owned(), name: Some(name.to_owned()), public: true }
                }
                None => Import { module: name.to_owned(), name: None, public: true },
            };
            found.imports.entry(here.to_owned()).or_insert(import);
        }
        if let Some(module) = module
            && children(node).iter().any(|child| child.kind() == "wildcard_import")
        {
            found.globs.push(Import { module: module.to_owned(), name: None, public: true });
        }
    }

    /// A statement outside of functions and classes. `values` are the variables
    /// of the file.
    fn statement(&self, node: Node<'a>, values: &mut Values, found: &mut Found) {
        match node.kind() {
            "import_statement" | "import_from_statement" | "future_import_statement" | "comment" => {}
            "function_definition" | "class_definition" | "decorated_definition" => {
                self.definition(node, None, values, found);
            }
            "type_alias_statement" => {
                if let Some(name) = node.child_by_field_name("left") {
                    let what = node.child_by_field_name("right").and_then(|right| self.type_of(right));
                    self.variable(node, text(name, self.source), Some(Kind::Type), found);
                    values.declare(text(name, self.source), what);
                }
            }
            // Definitions can depend on a condition, or stand in for a package
            // that is missing.
            "module" | "block" | "if_statement" | "elif_clause" | "else_clause" | "try_statement"
            | "except_clause" | "finally_clause" | "with_statement" => {
                let condition = field(node, "condition", self.source).unwrap_or_default();
                found.entry |= condition.contains("__name__") && condition.contains("__main__");
                for child in children(node) {
                    self.statement(child, values, found);
                }
            }
            "expression_statement" => {
                let assignment =
                    children(node).first().copied().filter(|one| one.kind() == "assignment");
                let name = assignment
                    .and_then(|one| one.child_by_field_name("left"))
                    .filter(|left| left.kind() == "identifier")
                    .map(|left| text(left, self.source));
                let (Some(assignment), Some(name)) = (assignment, name) else {
                    return self.references(node, "", None, found);
                };
                self.variable(node, name, self.kind_of_variable(assignment, name), found);
                let nothing = Values::default();
                self.assign(assignment, name, None, values, &nothing);
                let right = assignment.child_by_field_name("right");
                let value = right.and_then(|right| self.value_of(right, None, &nothing));
                found.entry |= right.is_some() && name == "application"
                    || value
                        .is_some_and(|path| path.last().is_some_and(|last| PROGRAMS.contains(&&**last)));
            }
            _ => self.references(node, "", None, found),
        }
    }

    /// Most variables of a file are a detail of it.
    fn kind_of_variable(&self, assignment: Node<'_>, name: &str) -> Option<Kind> {
        let annotation = field(assignment, "type", self.source).unwrap_or_default();
        // `Row = dict[str, Any]`
        let right = assignment.child_by_field_name("right");
        let is_type = annotation.ends_with("TypeAlias")
            || (name.starts_with(char::is_uppercase)
                && right.is_some_and(|right| matches!(right.kind(), "subscript" | "binary_operator")));
        // `T` is mostly the variable of a type.
        let is_constant = name.len() > 1 && name == name.to_uppercase() && name != name.to_lowercase();
        if is_constant { Some(Kind::Constant) } else { is_type.then_some(Kind::Type) }
            .filter(|_| is_public(name))
    }

    fn variable(&self, node: Node<'a>, name: &str, kind: Option<Kind>, found: &mut Found) {
        if let Some(kind) = kind {
            add(node, name, kind, true, found);
        }
        self.references(node, kind.map_or("", |_| name), None, found);
    }

    /// Remembers what a variable or an attribute is. `local` are the values that
    /// the right side can name.
    fn assign(
        &self,
        assignment: Node<'a>,
        name: &str,
        class: Option<Class<'_>>,
        values: &mut Values,
        local: &Values,
    ) {
        if let Some(annotation) = assignment.child_by_field_name("type") {
            values.declare(name, self.type_of(annotation));
        } else if let Some(right) = assignment.child_by_field_name("right")
            // It gets its value later.
            && right.kind() != "none"
        {
            values.assign(name, self.value_of(right, class, local));
        }
    }

    fn definition(
        &self,
        node: Node<'a>,
        class: Option<Class<'_>>,
        values: &mut Values,
        found: &mut Found,
    ) {
        let inner = node.child_by_field_name("definition").unwrap_or(node);
        let Some(own) = field(inner, "name", self.source) else { return };
        let decorators = if inner == node { Vec::new() } else { children(node) };
        let decorated = |names: &[&str]| {
            decorators.iter().filter(|one| one.kind() == "decorator").any(|one| {
                let name = text(*one, self.source).trim_start_matches('@');
                names.contains(&name.rsplit('.').next().unwrap_or(name))
            })
        };
        if inner.kind() == "class_definition" {
            // A class in a class is a detail of it, such as the settings of a model.
            return match class {
                Some(class) => self.references(node, class.name, None, found),
                None => self.class(node, inner, own, values, found),
            };
        }
        // Only says which types go together. The one that does the work follows.
        if decorated(&["overload"]) {
            return;
        }
        let name = class.map_or_else(|| own.to_owned(), |class| format!("{}.{own}", class.name));
        let kind = match class {
            _ if self.is_test && own.starts_with("test") => Kind::Test,
            Some(_) => Kind::Method,
            None => Kind::Function,
        };
        let from = match class {
            Some(class) if is_special(own) => class.name,
            _ => {
                // The setter of a property has its name as well.
                add(node, &name, kind, is_public(own), found);
                &name
            }
        };
        let what = inner.child_by_field_name("return_type").and_then(|result| self.type_of(result));
        if decorated(&["property", "cached_property"]) {
            values.declare(&name, what);
        } else if let Some(what) = what {
            values.declare(&format!("{name}()"), Some(what));
        }
        let itself = class.filter(|_| !decorated(&["staticmethod"]));
        let local = self.local_values(inner, itself);
        if let Some(class) = itself {
            self.attributes(inner, class, &local, values);
        }
        self.uses(node, from, class, &local, found);
    }

    fn class(
        &self,
        node: Node<'a>,
        inner: Node<'a>,
        name: &'a str,
        values: &mut Values,
        found: &mut Found,
    ) {
        let bases = inner.child_by_field_name("superclasses").map(children).unwrap_or_default();
        let nothing = Values::default();
        let paths: Vec<Path> = bases
            .iter()
            .filter_map(|base| self.path_of(*base, None, &nothing, &mut Vec::new()))
            .collect();
        let is_one = |kinds: &[&str]| {
            paths.iter().filter_map(|path| path.last()).any(|last| kinds.contains(&last.as_str()))
        };
        let kind = if is_one(ENUMS) {
            Kind::Enum
        } else if is_one(&["Protocol"]) {
            Kind::Interface
        } else {
            Kind::Class
        };
        add(node, name, kind, is_public(name), found);
        for path in &paths {
            let (from, path) = (name.to_owned(), path.clone());
            found.references.push(Reference { from, path, kind: Relation::Extends, method: false });
        }
        // `Repository[User]` uses User, and `metaclass=Meta` uses Meta.
        for base in bases.iter().filter(|base| !matches!(base.kind(), "identifier" | "attribute")) {
            for part in children(*base).into_iter().skip(1) {
                self.references(part, name, None, found);
            }
        }
        for decorator in children(node).into_iter().filter(|child| child.kind() == "decorator") {
            self.references(decorator, name, None, found);
        }
        let class = Class { name, base: paths.first().filter(|_| paths.len() == 1) };
        for member in inner.child_by_field_name("body").map(children).unwrap_or_default() {
            if matches!(
                member.kind(),
                "function_definition" | "class_definition" | "decorated_definition"
            ) {
                self.definition(member, Some(class), values, found);
                continue;
            }
            self.references(member, name, None, found);
            // `db: Database`, as in the fields of a data class.
            if let Some(assignment) = children(member).first().filter(|one| one.kind() == "assignment")
                && let Some(left) = assignment.child_by_field_name("left")
                && left.kind() == "identifier"
            {
                let attribute = format!("{name}.{}", text(left, self.source));
                self.assign(*assignment, &attribute, None, values, &nothing);
            }
        }
    }

    /// What a method puts into `self`.
    fn attributes(&self, method: Node<'a>, class: Class<'_>, local: &Values, values: &mut Values) {
        let itself = Some(vec![class.name.to_owned()]);
        visit(method, &mut |node| {
            if node.kind() == "assignment"
                && let Some(left) = node.child_by_field_name("left")
                && left.kind() == "attribute"
                && let Some(object) = left.child_by_field_name("object")
                && object.kind() == "identifier"
                && local.begin(text(object, self.source)) == itself
                && let Some(name) = field(left, "attribute", self.source)
            {
                self.assign(node, &format!("{}.{name}", class.name), Some(class), values, local);
            }
            true
        });
    }

    /// What an annotation says: `Database` for `Optional["Database"]`.
    fn type_of(&self, node: Node<'_>) -> Option<Path> {
        let first = || children(node).first().copied();
        match node.kind() {
            "type" | "type_parameter" => self.type_of(first()?),
            "identifier" => Some(vec![text(node, self.source).to_owned()]),
            "attribute" => {
                let mut path = self.type_of(node.child_by_field_name("object")?)?;
                path.push(field(node, "attribute", self.source)?.to_owned());
                Some(path)
            }
            "generic_type" | "subscript" => {
                let path = self.type_of(first()?)?;
                if WRAPPERS.contains(&path.last()?.as_str()) {
                    return self.type_of(*children(node).get(1)?);
                }
                Some(path)
            }
            // `Database | None`
            "binary_operator" | "union_type" => {
                let all = children(node);
                let mut some = all.iter().filter(|one| text(**one, self.source) != "None");
                let only = some.next()?;
                if some.next().is_some() { None } else { self.type_of(*only) }
            }
            "string" => {
                let name = text(node, self.source).trim_matches(['"', '\'']);
                let name = name.strip_suffix("| None").unwrap_or(name).trim();
                let plain = |letter: char| letter.is_alphanumeric() || "_.".contains(letter);
                (!name.is_empty() && name.chars().all(plain))
                    .then(|| name.split('.').map(ToOwned::to_owned).collect())
            }
            _ => None,
        }
    }

    /// What comes out of an expression.
    fn value_of(&self, node: Node<'a>, class: Option<Class<'_>>, local: &Values) -> Option<Path> {
        // `Session = Annotated[Database, Depends(connect)]` is a type.
        if node.kind() == "subscript" {
            return self.type_of(node);
        }
        self.path_of(node, class, local, &mut Vec::new())
    }

    /// The path of an expression. What is no part of it goes to `rest`.
    fn path_of(
        &self,
        mut node: Node<'a>,
        class: Option<Class<'_>>,
        local: &Values,
        rest: &mut Vec<Node<'a>>,
    ) -> Option<Path> {
        let mut chain = Chain::default();
        loop {
            match node.kind() {
                "identifier" => return Some(chain.after(local.begin(text(node, self.source))?)),
                // In a pattern: `case Color.RED`.
                "dotted_name" => {
                    let mut parts = children(node).into_iter().map(|part| text(part, self.source));
                    let mut path = local.begin(parts.next()?)?;
                    path.extend(parts.map(ToOwned::to_owned));
                    return Some(chain.after(path));
                }
                "attribute" => {
                    chain.part(field(node, "attribute", self.source)?);
                    node = node.child_by_field_name("object")?;
                }
                "call" => {
                    rest.extend(node.child_by_field_name("arguments"));
                    node = node.child_by_field_name("function")?;
                    if text(node, self.source) == "super" {
                        return Some(chain.after(class?.base?.clone()));
                    }
                    chain.call();
                }
                // `Repository[User]()` is a repository, but `users[0]` is something
                // else than `users`.
                "subscript" => {
                    let mut parts = children(node).into_iter();
                    node = parts.next()?;
                    rest.extend(parts);
                    if !text(node, self.source).starts_with(char::is_uppercase) {
                        rest.push(node);
                        return None;
                    }
                }
                "await" | "parenthesized_expression" => node = *children(node).first()?,
                _ => {
                    rest.push(node);
                    return None;
                }
            }
        }
    }

    /// Everything a piece of code names, outside of methods.
    fn references(&self, node: Node<'a>, from: &str, class: Option<Class<'_>>, found: &mut Found) {
        let local = self.local_values(node, class);
        self.uses(node, from, class, &local, found);
    }

    fn uses(
        &self,
        node: Node<'a>,
        from: &str,
        class: Option<Class<'_>>,
        local: &Values,
        found: &mut Found,
    ) {
        let mut waiting = vec![node];
        while let Some(node) = waiting.pop() {
            visit(node, &mut |node| {
                match node.kind() {
                    "identifier" | "attribute" | "call" | "dotted_name" => {
                        // The name of an argument, or of what is defined here.
                        let is_name = node.parent().is_some_and(|parent| {
                            matches!(
                                parent.kind(),
                                "keyword_argument" | "function_definition" | "class_definition"
                            ) && parent.child_by_field_name("name") == Some(node)
                        });
                        if !is_name {
                            let path = self.path_of(node, class, local, &mut waiting);
                            let last = node
                                .child_by_field_name("function")
                                .and_then(|function| field(function, "attribute", self.source));
                            found.refer(from, path, last);
                        }
                        return false;
                    }
                    "type" => {
                        if let Some(name) = children(node).first().filter(|one| one.kind() == "string") {
                            let words = text(*name, self.source).split(|letter: char| {
                                !letter.is_alphanumeric() && !"_.".contains(letter)
                            });
                            for word in words.filter(|word| !word.is_empty()) {
                                let path = word.split('.').map(ToOwned::to_owned).collect();
                                found.refer(from, Some(path), None);
                            }
                            return false;
                        }
                    }
                    // `Literal["left"]` holds texts and no types.
                    "generic_type"
                        if children(node)
                            .first()
                            .is_some_and(|name| text(*name, self.source).ends_with("Literal")) =>
                    {
                        return false;
                    }
                    "import_statement"
                    | "import_from_statement"
                    | "global_statement"
                    | "nonlocal_statement"
                    | "keyword_pattern"
                    | "comment" => return false,
                    _ => {}
                }
                true
            });
        }
    }

    /// What a function gives a name to. In Python, that name then belongs to all
    /// of the function.
    fn local_values(&self, whole: Node<'a>, class: Option<Class<'_>>) -> Values {
        let mut values = Values::default();
        let mut outside = Vec::new();
        visit(whole, &mut |node| {
            let named = match node.kind() {
                "parameters" | "lambda_parameters" => {
                    for parameter in children(node) {
                        let name = parameter.child_by_field_name("name");
                        // `*args` and `name: str` have no field for it.
                        if let Some(name) = name.or_else(|| first_identifier(parameter)) {
                            values.add(text(name, self.source));
                        }
                    }
                    None
                }
                "assignment" | "for_statement" | "for_in_clause" => node.child_by_field_name("left"),
                "named_expression" => node.child_by_field_name("name"),
                "function_definition" | "class_definition" if node != whole => {
                    node.child_by_field_name("name")
                }
                "as_pattern" => node.child_by_field_name("alias"),
                // `case other`, but not `case Color.RED`.
                "case_pattern" => children(node)
                    .first()
                    .filter(|name| name.kind() == "dotted_name" && children(**name).len() == 1)
                    .copied(),
                "global_statement" | "nonlocal_statement" => {
                    outside.extend(children(node));
                    None
                }
                _ => None,
            };
            if let Some(named) = named {
                visit(named, &mut |node| {
                    if node.kind() == "identifier" {
                        values.add(text(node, self.source));
                    }
                    // `self.name = …` and `names[0] = …` give nothing a new name.
                    !matches!(node.kind(), "attribute" | "subscript")
                });
            }
            true
        });
        for name in outside {
            values.remove(text(name, self.source));
        }
        self.tell(whole, class, &mut values);
        values
    }

    /// Adds what the values are, in the order of the code.
    fn tell(&self, node: Node<'a>, class: Option<Class<'_>>, values: &mut Values) {
        let mut first = class.filter(|_| node.kind() == "function_definition");
        visit(node, &mut |node| {
            match node.kind() {
                "parameters" => {
                    for (index, parameter) in children(node).into_iter().enumerate() {
                        let name = parameter.child_by_field_name("name");
                        let Some(name) = name.or_else(|| first_identifier(parameter)) else { continue };
                        let name = text(name, self.source);
                        // Mostly called `self`, or `cls`.
                        if index == 0
                            && let Some(class) = first.take()
                        {
                            values.declare(name, Some(vec![class.name.to_owned()]));
                        } else if let Some(annotation) = parameter.child_by_field_name("type") {
                            // `*args: str` are several.
                            let splat = text(parameter, self.source).starts_with('*');
                            values.declare(name, self.type_of(annotation).filter(|_| !splat));
                        }
                    }
                }
                "assignment" => {
                    if let Some(left) = node.child_by_field_name("left")
                        && left.kind() == "identifier"
                    {
                        let what = node
                            .child_by_field_name("right")
                            .and_then(|right| self.value_of(right, class, values));
                        let name = text(left, self.source);
                        if let Some(annotation) = node.child_by_field_name("type") {
                            values.declare(name, self.type_of(annotation));
                        } else if field(node, "right", self.source) != Some("None") {
                            values.assign(name, what);
                        }
                    }
                }
                _ => {}
            }
            true
        });
    }
}

fn first_identifier(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() == "identifier" {
        return Some(node);
    }
    let first = *children(node).first()?;
    matches!(first.kind(), "identifier" | "list_splat_pattern" | "dictionary_splat_pattern")
        .then(|| first_identifier(first))
        .flatten()
}

fn add(node: Node<'_>, name: &str, kind: Kind, public: bool, found: &mut Found) {
    // It can be there twice, for two versions of Python.
    if !found.names.iter().any(|known| known.name == name) {
        let (line, lines) = lines(node);
        found.names.push(Name { name: name.to_owned(), kind, line, lines, public });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"
"""Orders and who may see them."""
import app.db
import json as js
from . import mail
from .models import Order as Row, User
from .rules import *
try:
    from fast import dumps
except ImportError:
    def dumps(x): ...

LIMIT = 3
T = TypeVar("T")
Rows = dict[str, Row]
store = Store(LIMIT)
_cache = {}

class Color(StrEnum):
    RED = "red"

class Orders(Base[Row], mixins.Timed, metaclass=Meta):
    owner: Optional["User"] = None

    def __init__(self, db: app.db.Database, cache=None):
        self.db = db
        self.cache = cache
        self.mail: mail.Sender | None = None

    @overload
    def find(self, key: int) -> Row: ...
    @logged(level=LIMIT)
    def find(self, key, dumps=None) -> Row:
        rows = self.db.query(key)
        first = Row(key)
        first.check_in(title=js)
        self.cache.lookup(key)
        self._send(f"{store.count()}")
        return [row.id for row in rows]

    @property
    def last(self) -> "Row": ...
    @staticmethod
    def parse(text): return text.to_order()
    def _send(self, text: str): super()._send(text)

    class Meta:
        ordering = LIMIT

async def show(user: Annotated[User, Depends(find_user)], other: list["Order"], mode: Literal["Row"]):
    global store
    store = await open_store()
    match user:
        case Color.RED: pass
        case someone: someone.greet_all()

if __name__ == "__main__":
    show()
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
                ("dumps", Kind::Function, true),
                ("LIMIT", Kind::Constant, true),
                ("Rows", Kind::Type, true),
                ("Color", Kind::Enum, true),
                ("Orders", Kind::Class, true),
                ("Orders.find", Kind::Method, true),
                ("Orders.last", Kind::Method, true),
                ("Orders.parse", Kind::Method, true),
                ("Orders._send", Kind::Method, false),
                ("show", Kind::Function, true),
            ]
        );
        assert!(found.entry);
        // The one that does the work, with what stands above it.
        let find = found.names.iter().find(|name| name.name == "Orders.find").unwrap();
        assert!(SOURCE.lines().nth(find.line as usize - 1).unwrap().contains("@logged"));
        let tests = read("class TestOrders:\n    def test_find(self): ...\ndef test_all(): ...", true);
        let kinds: Vec<_> = tests.names.iter().map(|name| name.kind).collect();
        assert_eq!(kinds, [Kind::Class, Kind::Test, Kind::Test]);
    }

    #[test]
    fn imports_keep_their_module_and_alias() {
        let found = read(SOURCE, false);
        let import = |name: &str| {
            let import = &found.imports[name];
            (import.module.as_str(), import.name.as_deref())
        };
        assert_eq!(import("app.db"), ("app.db", None));
        assert_eq!(import("js"), ("json", None));
        assert_eq!(import("mail"), (".", Some("mail")));
        assert_eq!(import("Row"), (".models", Some("Order")));
        assert_eq!(import("dumps"), ("fast", Some("dumps")));
        assert_eq!(found.globs[0].module, ".rules");
    }

    #[test]
    fn values_are_what_the_code_says() {
        let found = read(SOURCE, false);
        let is = |name: &str| found.types.get(name).cloned();
        assert_eq!(is("store"), Some(path("Store()")));
        assert_eq!(is("Orders.owner"), Some(path("User")));
        assert_eq!(is("Orders.db"), Some(path("app db Database")));
        assert_eq!(is("Orders.mail"), Some(path("mail Sender")));
        assert_eq!(is("Orders.find()"), Some(path("Row")));
        assert_eq!(is("Orders.last"), Some(path("Row")));
        assert_eq!(is("Orders.cache"), None);
    }

    #[test]
    fn references_begin_at_what_a_value_is() {
        let found = read(SOURCE, false);
        let has = |from: &str, parts: &str, kind: Relation, method: bool| {
            let wanted = Reference { from: from.into(), path: path(parts), kind, method };
            found.references.contains(&wanted)
        };
        let uses = |from: &str, parts: &str| has(from, parts, Relation::Uses, false);
        for (from, parts) in [
            ("Orders.find", "Orders db query()"),
            ("Orders.find", "Row() check_in()"),
            ("Orders.find", "Orders cache lookup()"),
            ("Orders.find", "Orders _send()"),
            ("Orders.find", "store count()"),
            ("Orders.find", "logged()"),
            ("Orders", "app db Database"),
            ("Orders", "Meta"),
            ("Orders", "Row"),
            ("Orders", "LIMIT"),
            ("show", "User"),
            ("show", "find_user"),
            ("show", "Order"),
            ("show", "open_store()"),
            ("show", "Color RED"),
        ] {
            assert!(uses(from, parts), "{from} {parts}\nis not in {:#?}", found.references);
        }
        assert!(has("Orders", "Base", Relation::Extends, false));
        assert!(has("Orders", "mixins Timed", Relation::Extends, false));
        // Of these, only the name of the method is known.
        assert!(has("Orders.parse", "to_order", Relation::Uses, true));
        assert!(has("show", "greet_all", Relation::Uses, true));
        // An argument, a parameter, a text, and a class that can be two.
        for (from, parts) in [
            ("Orders.find", "title"),
            ("Orders.find", "dumps"),
            ("Orders.find", "key"),
            ("show", "Row"),
            ("Orders._send", "Base _send()"),
        ] {
            assert!(!uses(from, parts), "{from} {parts}");
        }
    }

    #[test]
    fn a_program_begins_where_a_server_looks_for_it() {
        assert!(read("app = FastAPI(title='Shop')", false).entry);
        assert!(read("application = get_wsgi_application()", false).entry);
        assert!(!read("router = APIRouter()", false).entry);
    }
}

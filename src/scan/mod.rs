//! Reads the structure of a project where its code is: files, the names in
//! them, and how they are linked. Code itself never leaves this module.

mod files;
mod go;
mod hints;
mod markup;
mod python;
mod resolve;
mod rust;
mod script;
mod tree;
mod values;

use std::{
    collections::{BTreeMap, HashMap},
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

pub(crate) use files::{is_test, language};
pub use hints::Hint;

use crate::words::words;
use values::Path as Way;

/// What a scan sends to the server.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Outline {
    /// The commit the project is at, if it is a repository.
    #[serde(default)]
    pub commit: String,
    pub files: Vec<File>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct File {
    /// From the project's folder, with forward slashes.
    pub path: String,
    pub language: String,
    pub lines: u32,
    /// Changes when the content does.
    pub hash: String,
    #[serde(default)]
    pub test: bool,
    /// Where the program, or a page of it, begins.
    #[serde(default)]
    pub entry: bool,
    #[serde(default)]
    pub names: Vec<Name>,
    #[serde(default)]
    pub links: Vec<Link>,
}

/// A class, function or other name that a file defines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Name {
    /// Unique in its file: `Tokens`, `Tokens::create`, `Page.render`.
    pub name: String,
    pub kind: Kind,
    pub line: u32,
    pub lines: u32,
    #[serde(default)]
    pub public: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Link {
    /// The name in this file, or nothing for the file as a whole.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    /// `src/db.rs`, or `src/db.rs#Db::open`.
    pub to: String,
    pub kind: Relation,
}

words! {
    Kind {
        Class = "class",
        Component = "component",
        Constant = "constant",
        Enum = "enum",
        Function = "function",
        Interface = "interface",
        Macro = "macro",
        Method = "method",
        Struct = "struct",
        Test = "test",
        Trait = "trait",
        Type = "type",
    }

    Relation {
        Extends = "extends",
        Imports = "imports",
        Renders = "renders",
        Styles = "styles",
        Uses = "uses",
    }
}

/// A file while it is being read.
struct Source {
    path: String,
    language: &'static str,
    text: String,
    found: Found,
}

/// What reading one file on its own brings to light.
#[derive(Default)]
struct Found {
    names: Vec<Name>,
    /// What it brings in from elsewhere, by the name it has here. In order, so
    /// that the same code always gives the same links.
    imports: BTreeMap<String, Import>,
    /// Modules of which everything is brought in.
    globs: Vec<Import>,
    /// Modules that are only named, such as a style sheet.
    mentions: Vec<(String, Relation)>,
    references: Vec<Reference>,
    /// What an attribute, a variable or the result of a function is, where the
    /// code says so: `Server.store`, `db`, `connect()`.
    types: HashMap<String, Way>,
    /// Whether the text itself says that a program begins here.
    entry: bool,
}

/// Nobody writes a longer chain of calls by hand.
const MAX_PARTS: usize = 40;

impl Found {
    /// Adds what an expression names. If the code does not say what it begins
    /// with, only the name of a method is left.
    fn refer(&mut self, from: &str, path: Option<Way>, method: Option<&str>) {
        let mut add = |path: Way, method: bool| {
            self.references.push(Reference {
                from: from.to_owned(),
                path,
                kind: Relation::Uses,
                method,
            });
        };
        match (path, method) {
            (Some(mut path), _) => {
                path.truncate(MAX_PARTS);
                // `connect().find()` uses both.
                for end in 1..path.len() {
                    if path[end - 1].ends_with("()") {
                        add(path[..end].to_vec(), false);
                    }
                }
                add(path, false);
            }
            (None, Some(name)) => add(vec![name.to_owned()], true),
            (None, None) => {}
        }
    }
}

/// Something from another module.
#[derive(Debug, Clone, PartialEq)]
struct Import {
    /// As it is written: `./client`, or the parts of a Rust path with `::`.
    module: String,
    /// The name there. Nothing means the module itself.
    name: Option<String>,
    /// Whether others can get it from here.
    public: bool,
}

/// A name that is used somewhere.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Reference {
    /// The name it is used in, or nothing outside of them.
    from: String,
    /// The parts of what is used: `Db`, or `projects`, `find`. In Python and Go,
    /// `()` marks a part that is called.
    path: Vec<String>,
    kind: Relation,
    /// `something.name()`, where only the name is known.
    method: bool,
}

fn read(Source { path, language, text, .. }: &Source) -> Found {
    match *language {
        "rust" => rust::read(text, files::is_test(path)),
        "typescript" | "javascript" => script::read(text, path),
        "python" => python::read(text, files::is_test(path)),
        "go" => go::read(text, files::is_test(path)),
        "astro" => markup::astro(text, path),
        "html" => markup::html(text),
        "css" => markup::css(text),
        _ => Found::default(),
    }
}

/// Scans a folder. Also gives what the files say about themselves, which is for
/// the AI on this machine and is not part of the outline.
pub fn scan(root: &Path) -> io::Result<(Outline, Vec<Hint>)> {
    let root: PathBuf = root.canonicalize()?;
    let mut sources = files::read(&root)?;
    // Each file is read on its own, so every core can take some.
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let share = sources.len().div_ceil(cores).max(1);
    std::thread::scope(|scope| {
        for part in sources.chunks_mut(share) {
            scope.spawn(|| part.iter_mut().for_each(|source| source.found = read(source)));
        }
    });
    let hints = hints::all(&sources);
    let links = resolve::links(&root, &sources);
    let files = sources
        .into_iter()
        .zip(links)
        .map(|(source, links)| File {
            lines: u32::try_from(source.text.lines().count()).unwrap_or(u32::MAX),
            hash: files::hash(&source.text),
            test: files::is_test(&source.path),
            entry: files::is_entry(&source.path)
                || (source.found.entry && !files::is_test(&source.path)),
            path: source.path,
            language: source.language.to_owned(),
            names: source.found.names,
            links,
        })
        .collect();
    Ok((Outline { commit: files::commit(&root), files }, hints))
}

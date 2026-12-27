//! Goes along the paths of Python and Go, which say what most values are. A
//! path leads through packages and names, and from a value to its class:
//! `self.store.find()` is a method of whatever `store` was declared as.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::Path as Folder,
};

use super::{MAX_STEPS, Project, Target, folder_of, join};
use crate::scan::{Import, Kind, Relation, Source};

/// Files that stand where a Python project, or a part of it, begins.
const PYTHON_PROJECTS: &[&str] = &[
    "Pipfile",
    "manage.py",
    "poetry.lock",
    "pyproject.toml",
    "pytest.ini",
    "requirements.txt",
    "setup.cfg",
    "setup.py",
    "tox.ini",
    "uv.lock",
];

/// Modules that come with Python. A project may have a `logging.py` as well, and
/// `import logging` does not mean that one.
const PYTHON_MODULES: &str = "abc argparse array ast asyncio atexit base64 bdb binascii bisect builtins \
    bz2 cProfile calendar cmath cmd code codecs codeop collections colorsys compileall compression \
    concurrent configparser contextlib contextvars copy copyreg csv ctypes curses dataclasses datetime \
    dbm decimal difflib dis doctest email encodings enum errno faulthandler fcntl filecmp fileinput \
    fnmatch fractions ftplib functools gc getopt getpass gettext glob graphlib grp gzip hashlib heapq \
    hmac html http imaplib importlib inspect io ipaddress itertools json keyword linecache locale \
    logging lzma mailbox marshal math mimetypes mmap multiprocessing netrc numbers opcode operator \
    optparse os pathlib pdb pickle pkgutil platform plistlib poplib posix pprint profile pstats pty pwd \
    pydoc queue quopri random re readline reprlib resource runpy sched secrets select selectors shelve \
    shlex shutil signal site smtplib socket socketserver sqlite3 ssl stat statistics string struct \
    subprocess symtable sys sysconfig syslog tarfile tempfile termios textwrap threading time timeit \
    tkinter token tokenize tomllib trace traceback tracemalloc tty turtle types typing unicodedata \
    unittest urllib uuid venv warnings wave weakref webbrowser winreg wsgiref xml xmlrpc zipapp zipfile \
    zipimport zlib zoneinfo";

/// What Python and Go have in common: files that belong together by their folder.
#[derive(Default)]
pub struct Packages<'a> {
    /// Go: the files of a folder in which a name or a value is.
    shared: HashMap<(&'a str, &'a str), Vec<usize>>,
    /// Go: folders with a `go.mod`, and the address of what is in them.
    modules: Vec<(&'a str, &'a str)>,
    /// Python: folders from which others are imported by name.
    regular: HashSet<String>,
    /// Python: folders at which such a name can begin.
    roots: Vec<String>,
    /// Folders with files of these languages in them, however deep.
    with_code: HashSet<&'a str>,
    /// What each class builds on, as it is written there.
    bases: HashMap<(usize, &'a str), Vec<&'a [String]>>,
}

/// Where a path has led to.
#[derive(Debug, Clone, PartialEq)]
enum Place {
    /// A folder of Go, or a module of Python without its ending.
    Package(String),
    Name(Target),
    /// Not in this project.
    Outside,
    /// Perhaps in this project, but the code does not say what it is.
    Unknown,
}

#[derive(Debug, Clone)]
struct Way {
    place: Place,
    /// The last thing on the way that is on the map.
    last: Option<Target>,
    /// Whether it ended early, at a value of which nobody says what it is.
    open: bool,
}

impl Way {
    fn to(target: Target) -> Self {
        Self { place: Place::Name(target.clone()), last: Some(target), open: false }
    }

    fn end(place: Place) -> Self {
        Self { place, last: None, open: false }
    }
}

/// What a path means, for the map.
pub struct Meaning {
    pub target: Option<Target>,
    /// Whether the last part might still be a method of something here.
    pub open: bool,
}

/// Every folder a file is in, from the nearest to the root.
fn folders_above(path: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(folder_of(path)), |folder| {
        (!folder.is_empty()).then(|| folder_of(folder))
    })
}

fn is_python(source: &Source) -> bool {
    source.language == "python"
}

/// Whether a file of Go is only there for tests, so that programs do not see it.
/// A package in a folder called `test` is one like any other.
fn is_hidden(source: &Source) -> bool {
    source.path.ends_with("_test.go")
}

/// `module github.com/budsft/avarx`
fn module_address(text: &str) -> Option<&str> {
    let line = text.lines().find_map(|line| line.trim().strip_prefix("module "))?;
    Some(line.split("//").next()?.trim().trim_matches('"'))
}

impl<'a> Packages<'a> {
    pub fn new(root: &Folder, sources: &'a [Source]) -> Self {
        let mut packages = Self::default();
        for (file, source) in sources.iter().enumerate() {
            let folder = folder_of(&source.path);
            if source.path.ends_with("go.mod") {
                packages.modules.extend(module_address(&source.text).map(|address| (folder, address)));
            }
            if !matches!(source.language, "python" | "go") {
                continue;
            }
            packages.with_code.extend(folders_above(&source.path));
            for one in source.found.references.iter().filter(|one| one.kind == Relation::Extends) {
                packages.bases.entry((file, &one.from)).or_default().push(&one.path);
            }
            if source.language == "go" {
                let names = source.found.names.iter().map(|name| name.name.as_str());
                let keys: BTreeSet<&str> =
                    names.chain(source.found.types.keys().map(String::as_str)).collect();
                for key in keys {
                    packages.shared.entry((folder, key)).or_default().push(file);
                }
            }
        }
        packages.modules.sort_by_key(|(_, address)| std::cmp::Reverse(address.len()));
        if sources.iter().any(is_python) {
            packages.find_python(root, sources);
        }
        packages
    }

    /// Finds out from where Python looks for modules. A folder with an
    /// `__init__.py` is a package, and so is one that others import through.
    fn find_python(&mut self, root: &Folder, sources: &'a [Source]) {
        let folders: BTreeSet<&str> = sources
            .iter()
            .filter(|one| is_python(one))
            .flat_map(|one| folders_above(&one.path))
            .collect();
        for folder in &folders {
            let has = |name: &str| root.join(folder).join(name).is_file();
            if has("__init__.py") {
                self.regular.insert((*folder).to_owned());
            } else if folder.is_empty()
                || *folder == "src"
                || folder.ends_with("/src")
                || PYTHON_PROJECTS.iter().any(|name| has(name))
            {
                self.roots.push((*folder).to_owned());
            }
        }
        self.roots.sort_by_key(|folder| std::cmp::Reverse(folder.len()));
        let mut modules = BTreeSet::new();
        for source in sources.iter().filter(|one| is_python(one)) {
            let (near, full): (Vec<_>, Vec<_>) =
                modules_of(source).partition(|module| module.starts_with('.'));
            modules.extend(full);
            if !near.is_empty() {
                self.regular.insert(folder_of(&source.path).to_owned());
            }
        }
        for module in modules {
            let path = module.replace('.', "/");
            for root in &self.roots {
                let full = join(root, &path);
                let through = std::iter::once(full.as_str()).chain(folders_above(&full));
                let through = through.take_while(|folder| folder.len() > root.len());
                self.regular
                    .extend(through.filter(|folder| folders.contains(folder)).map(ToOwned::to_owned));
            }
        }
        self.roots.retain(|folder| !self.regular.contains(folder));
    }
}

/// The modules that a Python file names.
fn modules_of(source: &Source) -> impl Iterator<Item = &str> {
    let found = &source.found;
    found.imports.values().chain(&found.globs).map(|import| import.module.as_str())
}

impl Project<'_> {
    pub fn follows_paths(&self, file: usize) -> bool {
        matches!(self.sources[file].language, "python" | "go")
    }

    pub fn follow(&self, file: usize, path: &[String]) -> Meaning {
        let way = self.along(file, path, 0);
        Meaning { target: way.last, open: way.open }
    }

    /// The file that stands for what an import brings in.
    pub fn brought_in(&self, file: usize, import: &Import) -> Option<Target> {
        let way = self.imported(file, import, 0);
        match way.place {
            Place::Package(folder) if self.sources[file].language == "go" => {
                self.main_file(&folder).map(|file| Target { file, name: None })
            }
            _ => way.last,
        }
    }

    /// What `import _ "app/drivers"` is for: the files that set something up as
    /// soon as they are part of a program.
    pub fn set_up_by(&self, file: usize, module: &str) -> Vec<usize> {
        let folder = self.go_folder(module).filter(|_| self.sources[file].language == "go");
        let Some(folder) = folder else { return Vec::new() };
        let files = self.folders.shared.get(&(folder.as_str(), "init")).map_or(&[][..], Vec::as_slice);
        let files: Vec<_> =
            files.iter().copied().filter(|home| !is_hidden(&self.sources[*home])).collect();
        if files.is_empty() { self.main_file(&folder).into_iter().collect() } else { files }
    }

    /// The file of a Go package that is most likely to say what it is about.
    fn main_file(&self, folder: &str) -> Option<usize> {
        let name = folder.rsplit('/').next().unwrap_or(folder);
        let own = |name: &str| self.by_path.get(join(folder, name).as_str()).copied();
        own(&format!("{name}.go")).or_else(|| own("doc.go")).or_else(|| {
            let mut files = self.sources.iter().enumerate().filter(|(_, one)| {
                one.language == "go" && folder_of(&one.path) == folder && !is_hidden(one)
            });
            let only = files.next()?.0;
            files.next().is_none().then_some(only)
        })
    }

    fn along(&self, file: usize, path: &[String], steps: usize) -> Way {
        if steps > MAX_STEPS {
            return Way::end(Place::Unknown);
        }
        let (mut way, taken) = self.begin(file, path, steps);
        for (index, part) in path.iter().enumerate().skip(taken - 1) {
            if index >= taken {
                let name = part.trim_end_matches("()");
                let next = match &way.place {
                    Place::Package(package) => self.in_package(file, package, name, steps),
                    Place::Name(class) => self.member(class, name, steps),
                    Place::Outside => break,
                    Place::Unknown => {
                        way.open = true;
                        break;
                    }
                };
                way = Way { last: next.last.or(way.last), ..next };
            }
            // Something comes after it, so what counts is what the call gives.
            if part.ends_with("()") && index + 1 < path.len() {
                way.place = self.result(way.place, steps);
            }
        }
        way
    }

    /// Where a path begins, and how many of its parts that takes.
    fn begin(&self, file: usize, path: &[String], steps: usize) -> (Way, usize) {
        let first = path[0].trim_end_matches("()");
        if let Some(own) = self.shared(file, first, steps) {
            return (own, 1);
        }
        let found = &self.sources[file].found;
        // `import app.db` is used as `app.db.connect()`.
        for taken in (1..=path.len()).rev() {
            let name = path[..taken].join(".");
            if let Some(import) = found.imports.get(name.trim_end_matches("()")) {
                return (self.imported(file, import, steps), taken);
            }
        }
        let through = found.globs.iter().find_map(|glob| {
            let Place::Package(package) = self.imported(file, glob, steps).place else { return None };
            let way = self.in_package(file, &package, first, steps + 1);
            way.last.is_some().then_some(way)
        });
        // What is left comes with the language, or from a package elsewhere.
        (through.unwrap_or(Way::end(Place::Outside)), 1)
    }

    /// Something in the same file, or in Go in the same folder: a name, or a
    /// variable of which it is known what it is.
    fn shared(&self, file: usize, name: &str, steps: usize) -> Option<Way> {
        let home = self.home(file, name)?;
        if self.names[home].contains(name) {
            return Some(Way::to(Target { file: home, name: Some(name.to_owned()) }));
        }
        self.value(home, name, steps)
    }

    /// The file that has a name or a value which this one can use as its own.
    fn home(&self, file: usize, name: &str) -> Option<usize> {
        let source = &self.sources[file];
        if self.names[file].contains(name) || source.found.types.contains_key(name) {
            return Some(file);
        }
        if source.language != "go" {
            return None;
        }
        let files = self.folders.shared.get(&(folder_of(&source.path), name))?;
        // The program does not see what is only there for its tests. Several
        // others are the same thing for several systems.
        files.iter().copied().find(|home| !is_hidden(&self.sources[*home]) || is_hidden(source))
    }

    /// What a variable, an attribute or a result is, if the code says so. Whoever
    /// uses it uses its class, but not what made it.
    fn value(&self, file: usize, name: &str, steps: usize) -> Option<Way> {
        let home = self.home(file, name)?;
        let what = self.sources[home].found.types.get(name)?;
        let mut place = self.along(home, what, steps + 1).place;
        if what.last().is_some_and(|last| last.ends_with("()")) {
            place = self.result(place, steps + 1);
        }
        Some(match place {
            Place::Name(class) if self.is_class(&class) => Way::to(class),
            Place::Name(_) => Way::end(Place::Unknown),
            place => Way::end(place),
        })
    }

    /// What a call gives: for a class one of its kind, and for a function what it
    /// says it returns.
    fn result(&self, called: Place, steps: usize) -> Place {
        match called {
            Place::Name(function) if !self.is_class(&function) => {
                let result = format!("{}()", self.name_of(&function));
                self.value(function.file, &result, steps + 1).map_or(Place::Unknown, |way| way.place)
            }
            called => called,
        }
    }

    fn name_of<'t>(&self, target: &'t Target) -> &'t str {
        target.name.as_deref().unwrap_or_default()
    }

    fn kind_of(&self, target: &Target) -> Option<Kind> {
        let names = &self.sources[target.file].found.names;
        names.iter().find(|name| name.name == self.name_of(target)).map(|name| name.kind)
    }

    fn is_class(&self, target: &Target) -> bool {
        !matches!(self.kind_of(target), Some(Kind::Function | Kind::Method | Kind::Test))
    }

    /// An attribute or a method, also one that comes from what a class builds on.
    fn member(&self, of: &Target, name: &str, steps: usize) -> Way {
        if steps > MAX_STEPS || !self.is_class(of) {
            return Way::end(Place::Unknown);
        }
        let class = self.name_of(of);
        if let Some(way) = self.shared(of.file, &format!("{class}.{name}"), steps) {
            return way;
        }
        // Another name for a type, or a variable that is on the map itself.
        if let Some(way) = self.value(of.file, class, steps) {
            return match &way.place {
                Place::Name(other) if other != of => self.member(other, name, steps + 1),
                _ => Way::end(way.place),
            };
        }
        let bases = self.folders.bases.get(&(of.file, class)).map_or(&[][..], Vec::as_slice);
        let mut outside = false;
        for base in bases {
            match self.along(of.file, base, steps + 1).place {
                Place::Name(base) if base != *of => {
                    let way = self.member(&base, name, steps + 1);
                    if way.last.is_some() {
                        return way;
                    }
                    outside |= way.place == Place::Outside;
                }
                _ => outside = true,
            }
        }
        Way::end(if outside { Place::Outside } else { Place::Unknown })
    }

    fn in_package(&self, file: usize, package: &str, name: &str, steps: usize) -> Way {
        if steps > MAX_STEPS {
            return Way::end(Place::Unknown);
        }
        if self.sources[file].language == "go" {
            let files = self.folders.shared.get(&(package, name)).map_or(&[][..], Vec::as_slice);
            let home = files.iter().find(|home| !is_hidden(&self.sources[**home]));
            return home
                .and_then(|home| self.shared(*home, name, steps))
                .unwrap_or(Way::end(Place::Unknown));
        }
        let inner = join(package, name);
        let Some(module) = self.python_file(package) else {
            return self.python_module(&inner).unwrap_or(Way::end(Place::Unknown));
        };
        let whole = Target { file: module, name: None };
        if let Some(way) = self.shared(module, name, steps) {
            // A variable is not on the map, but the file that makes it.
            let is_name = self.names[module].contains(name);
            return if is_name { way } else { Way { last: Some(whole), ..way } };
        }
        let found = &self.sources[module].found;
        if let Some(import) = found.imports.get(name) {
            let way = self.imported(module, import, steps + 1);
            if way.last.is_some() {
                return way;
            }
        }
        if let Some(way) = self.python_module(&inner) {
            return way;
        }
        let through = found.globs.iter().find_map(|glob| {
            let Place::Package(package) = self.imported(module, glob, steps + 1).place else {
                return None;
            };
            let way = self.in_package(module, &package, name, steps + 2);
            way.last.is_some().then_some(way)
        });
        through.unwrap_or(Way { last: Some(whole), ..Way::end(Place::Unknown) })
    }

    fn imported(&self, file: usize, import: &Import, steps: usize) -> Way {
        if self.sources[file].language == "go" {
            let folder = self.go_folder(&import.module);
            return Way::end(folder.map_or(Place::Outside, Place::Package));
        }
        let Some(module) = self.python_import(file, &import.module) else {
            return Way::end(Place::Outside);
        };
        match (&module.place, &import.name) {
            (Place::Package(package), Some(name)) => self.in_package(file, package, name, steps + 1),
            _ => module,
        }
    }

    fn go_folder(&self, address: &str) -> Option<String> {
        self.folders.modules.iter().find_map(|(folder, module)| {
            let rest = address.strip_prefix(module)?;
            let path = join(folder, rest.strip_prefix('/').or(rest.is_empty().then_some(""))?);
            self.folders.with_code.contains(path.as_str()).then_some(path)
        })
    }

    // Python -----------------------------------------------------------------

    /// The file of a module. An empty `__init__.py` is not on the map.
    fn python_file(&self, module: &str) -> Option<usize> {
        let find = |path: String| self.by_path.get(path.as_str()).copied();
        find(join(module, "__init__.py")).or_else(|| find(format!("{module}.py")))
    }

    /// A module or a package, if there is one.
    fn python_module(&self, module: &str) -> Option<Way> {
        let file = self.python_file(module);
        (file.is_some() || self.folders.with_code.contains(module)).then(|| Way {
            last: file.map(|file| Target { file, name: None }),
            ..Way::end(Place::Package(module.to_owned()))
        })
    }

    /// The module behind `..models`, or `app.models`.
    fn python_import(&self, file: usize, name: &str) -> Option<Way> {
        let path = &self.sources[file].path;
        let inner = name.trim_start_matches('.');
        let up = name.len() - inner.len();
        let inner = inner.replace('.', "/");
        if up > 0 {
            let folder = folders_above(path).nth(up - 1)?;
            return self.python_module(&join(folder, &inner));
        }
        let first = inner.split('/').next().unwrap_or_default();
        let is_known = PYTHON_MODULES.split_whitespace().any(|known| known == first);
        if is_known && first == inner {
            return None;
        }
        // Python begins to look at the folder of a script, and that of a test.
        let nearest = folders_above(path).filter(|folder| !self.folders.regular.contains(*folder));
        // Whole modules come before folders that only hold some.
        let mut found: Vec<Way> =
            nearest.filter_map(|folder| self.python_module(&join(folder, &inner))).collect();
        found.sort_by_key(|way| way.last.is_none());
        if let Some(way) = found.into_iter().next() {
            return Some(way);
        }
        // Another part of the same repository, if only one can be meant.
        let mut elsewhere =
            self.folders.roots.iter().filter_map(|folder| self.python_module(&join(folder, &inner)));
        let only = elsewhere.next()?;
        elsewhere.next().is_none().then_some(only)
    }
}

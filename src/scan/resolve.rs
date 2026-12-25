//! Finds out which file and name a reference means. What cannot be told with
//! certainty is left out: a wrong link on a map is worse than a missing one.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::Path,
};

use serde_json::Value;

use super::{Import, Kind, Link, Reference, Relation, Source};

/// Re-exports are followed this far. It also ends circles.
const MAX_STEPS: usize = 8;

/// Methods of the standard library and of common packages. A call of one of
/// these says nothing, even if a project has a method of the same name.
const COMMON_METHODS: &[&str] = &[
    "abort",
    "acquire",
    "add",
    "all",
    "and_then",
    "any",
    "append",
    "apply",
    "args",
    "as_bytes",
    "as_deref",
    "as_mut",
    "as_ref",
    "as_slice",
    "as_str",
    "assign",
    "at",
    "await",
    "begin",
    "bind",
    "blur",
    "body",
    "borrow",
    "build",
    "bytes",
    "call",
    "cancel",
    "catch",
    "chain",
    "changed",
    "chars",
    "check",
    "checked",
    "clear",
    "click",
    "clone",
    "cloned",
    "close",
    "closest",
    "collect",
    "commit",
    "concat",
    "connect",
    "contains",
    "context",
    "copied",
    "copy",
    "count",
    "create",
    "debug",
    "default",
    "delete",
    "describe",
    "destroy",
    "dispose",
    "drain",
    "drop",
    "emit",
    "encode",
    "end",
    "enter",
    "entries",
    "entry",
    "enumerate",
    "eq",
    "error",
    "every",
    "exec",
    "execute",
    "exit",
    "expect",
    "extend",
    "fail",
    "fetch",
    "fetch_all",
    "fetch_one",
    "fetch_optional",
    "fill",
    "filter",
    "filter_map",
    "finally",
    "find",
    "find_map",
    "finish",
    "first",
    "flat_map",
    "flatten",
    "flush",
    "focus",
    "fold",
    "forEach",
    "format",
    "from",
    "get",
    "get_mut",
    "get_or_insert_with",
    "goto",
    "has",
    "hash",
    "header",
    "headers",
    "id",
    "includes",
    "indexOf",
    "info",
    "init",
    "insert",
    "inspect",
    "into",
    "into_iter",
    "invoke",
    "is_empty",
    "is_err",
    "is_none",
    "is_ok",
    "is_some",
    "iter",
    "iter_mut",
    "join",
    "json",
    "keys",
    "kind",
    "last",
    "layer",
    "len",
    "length",
    "lines",
    "listen",
    "load",
    "lock",
    "log",
    "map",
    "map_err",
    "match",
    "matches",
    "max",
    "max_by_key",
    "merge",
    "message",
    "min",
    "min_by_key",
    "name",
    "new",
    "next",
    "none",
    "notify",
    "now",
    "off",
    "ok",
    "ok_or",
    "ok_or_else",
    "on",
    "once",
    "open",
    "or",
    "or_else",
    "or_insert",
    "or_insert_with",
    "parent",
    "parse",
    "patch",
    "path",
    "pause",
    "peek",
    "peekable",
    "play",
    "poll",
    "pop",
    "position",
    "post",
    "prepend",
    "product",
    "push",
    "push_str",
    "put",
    "query",
    "querySelector",
    "read",
    "receive",
    "record",
    "recv",
    "reduce",
    "register",
    "release",
    "remove",
    "render",
    "replace",
    "request",
    "reset",
    "resize",
    "resolve",
    "resume",
    "retain",
    "rev",
    "reverse",
    "route",
    "run",
    "save",
    "scale",
    "schedule",
    "scroll",
    "search",
    "seek",
    "select",
    "send",
    "serve",
    "set",
    "setAttribute",
    "size",
    "skip",
    "sleep",
    "slice",
    "some",
    "sort",
    "sort_by",
    "sort_by_key",
    "sort_unstable",
    "source",
    "spawn",
    "splice",
    "split",
    "split_once",
    "start",
    "starts_with",
    "startsWith",
    "state",
    "status",
    "step",
    "stop",
    "strip_prefix",
    "submit",
    "subscribe",
    "sum",
    "swap",
    "sync",
    "take",
    "tap",
    "test",
    "text",
    "then",
    "then_some",
    "to_owned",
    "to_string",
    "toString",
    "to_vec",
    "toggle",
    "trace",
    "transform",
    "translate",
    "trim",
    "truncate",
    "type",
    "unwrap",
    "unwrap_or",
    "unwrap_or_default",
    "unwrap_or_else",
    "update",
    "url",
    "use",
    "validate",
    "value",
    "values",
    "wait",
    "warn",
    "watch",
    "with",
    "write",
    "write_all",
    "zip",
];

/// Where something is defined: a file, and a name in it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Target {
    file: usize,
    name: Option<String>,
}

pub fn links(root: &Path, sources: &[Source]) -> Vec<Vec<Link>> {
    let project = Project::new(root, sources);
    (0..sources.len()).map(|file| project.links(file)).collect()
}

struct Project<'a> {
    sources: &'a [Source],
    by_path: HashMap<&'a str, usize>,
    names: Vec<HashSet<&'a str>>,
    /// Where each method is, for calls that name nothing else.
    methods: HashMap<(&'a str, &'a str), Vec<Target>>,
    /// Folders with a `Cargo.toml`, and the names they are used by.
    crates: Vec<(String, String)>,
    /// Folders with a `package.json`, and the names they are used by.
    packages: Vec<(String, String)>,
    /// Short forms of paths from `tsconfig.json`: folder, pattern and targets.
    aliases: Vec<(String, String, Vec<String>)>,
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn join(folder: &str, path: &str) -> String {
    let mut parts: Vec<&str> =
        if path.starts_with('/') { Vec::new() } else { folder.split('/').collect() };
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.retain(|part| !part.is_empty());
    parts.join("/")
}

fn family(language: &str) -> &str {
    if language == "rust" { "rust" } else { "script" }
}

impl<'a> Project<'a> {
    fn new(root: &Path, sources: &'a [Source]) -> Self {
        let mut project = Self {
            sources,
            by_path: sources.iter().enumerate().map(|(index, one)| (one.path.as_str(), index)).collect(),
            names: sources
                .iter()
                .map(|one| one.found.names.iter().map(|name| name.name.as_str()).collect())
                .collect(),
            methods: HashMap::new(),
            crates: Vec::new(),
            packages: Vec::new(),
            aliases: Vec::new(),
        };
        for (file, source) in sources.iter().enumerate() {
            for name in source.found.names.iter().filter(|name| name.kind == Kind::Method) {
                let last = name.name.rsplit([':', '.']).next().unwrap_or(&name.name);
                let target = Target { file, name: Some(name.name.clone()) };
                project.methods.entry((family(source.language), last)).or_default().push(target);
            }
            let folder = folder_of(&source.path).to_owned();
            if source.path.ends_with("Cargo.toml") {
                project.crates.push((folder, crate_name(&source.text)));
            } else if source.path.ends_with("package.json") {
                let package: Value = serde_json::from_str(&source.text).unwrap_or_default();
                let name = package["name"].as_str().unwrap_or_default().to_owned();
                project.packages.push((folder, name));
            }
        }
        let folders: BTreeSet<&str> = sources
            .iter()
            .flat_map(|one| {
                let mut folder = one.path.as_str();
                std::iter::from_fn(move || {
                    folder = (!folder.is_empty()).then(|| folder_of(folder))?;
                    Some(folder)
                })
            })
            .collect();
        for folder in folders {
            for file in ["tsconfig.json", "tsconfig.app.json", "jsconfig.json"] {
                let text = fs::read_to_string(root.join(folder).join(file)).unwrap_or_default();
                project.aliases.extend(read_aliases(folder, &text));
            }
        }
        // The nearest one counts, and that is the one with the longest path.
        project.crates.sort_by_key(|(folder, _)| std::cmp::Reverse(folder.len()));
        project.aliases.sort_by_key(|(folder, ..)| std::cmp::Reverse(folder.len()));
        project
    }

    fn links(&self, file: usize) -> Vec<Link> {
        let source = &self.sources[file];
        let mut links = BTreeSet::new();
        let mut add = |from: &str, target: Target, kind: Relation| {
            let itself = target.file == file && target.name.as_deref().is_none_or(|name| name == from);
            if !itself && !(target.file == file && from.is_empty()) {
                let path = &self.sources[target.file].path;
                let to = target.name.map_or_else(|| path.clone(), |name| format!("{path}#{name}"));
                links.insert(Link { from: from.to_owned(), to, kind });
            }
        };
        // The files it refers to by name.
        let mut used = HashSet::from([file]);
        // A name that is not on the map stands for its file.
        let own = |from: &'a str| if self.names[file].contains(from) { from } else { "" };
        for reference in source.found.references.iter().filter(|one| !one.method) {
            if let Some(target) = self.meaning(file, reference) {
                used.insert(target.file);
                add(own(&reference.from), target, reference.kind);
            }
        }
        for (name, import) in &source.found.imports {
            if let Some(target) = self.import(file, import, name, 0)
                && used.insert(target.file)
            {
                add("", target, Relation::Imports);
            }
        }
        for import in &source.found.globs {
            if let Some(module) = self.module(file, &import.module, 0)
                && used.insert(module)
            {
                add("", Target { file: module, name: None }, Relation::Imports);
            }
        }
        for reference in source.found.references.iter().filter(|one| one.method) {
            if let Some(target) = self.method(file, &reference.path[0], &used) {
                add(own(&reference.from), target, reference.kind);
            }
        }
        for (module, kind) in &source.found.mentions {
            if let Some(module) = self.script_module(file, module) {
                let style = self.sources[module].language == "css";
                add(
                    "",
                    Target { file: module, name: None },
                    if style { Relation::Styles } else { *kind },
                );
            }
        }
        links.into_iter().collect()
    }

    /// The method behind `something.name()`, if there is only one of that name.
    /// Dates have a `month()` as well, so a plain word counts only where the file
    /// refers to the other one anyway.
    fn method(&self, file: usize, name: &str, used: &HashSet<usize>) -> Option<Target> {
        if COMMON_METHODS.contains(&name) {
            return None;
        }
        let known = self.methods.get(&(family(self.sources[file].language), name))?;
        let [only] = known.as_slice() else { return None };
        let telling = name.contains('_') || name.contains(char::is_uppercase);
        (telling || used.contains(&only.file)).then(|| only.clone())
    }

    fn meaning(&self, file: usize, reference: &Reference) -> Option<Target> {
        let source = &self.sources[file];
        if source.language == "rust" {
            // On its own, a small name is a function or a value, not a module.
            let target = self.rust_path(file, &reference.path, 0)?;
            return (reference.path.len() > 1 || target.name.is_some()).then_some(target);
        }
        let (first, rest) = reference.path.split_first()?;
        if let Some(import) = source.found.imports.get(first)
            && !import.module.is_empty()
        {
            let name = import.name.as_ref().or(rest.first());
            let import = Import { name: name.cloned(), ..import.clone() };
            return self.import(file, &import, first, 0);
        }
        let member = rest.first().map(|name| format!("{first}.{name}"));
        self.own(file, member.as_deref()).or_else(|| self.own(file, Some(first)))
    }

    fn own(&self, file: usize, name: Option<&str>) -> Option<Target> {
        let name = name.filter(|name| self.names[file].contains(name))?;
        Some(Target { file, name: Some(name.to_owned()) })
    }

    /// What a file has from elsewhere under some name.
    fn import(&self, file: usize, import: &Import, here: &str, steps: usize) -> Option<Target> {
        if self.sources[file].language == "rust" {
            let mut path: Vec<String> = import
                .module
                .split("::")
                .filter(|part| !part.is_empty())
                .map(ToOwned::to_owned)
                .collect();
            path.extend(import.name.clone());
            // `use tokens::Tokens` in a file would otherwise lead back to itself.
            if steps > MAX_STEPS || (path.len() == 1 && path[0] == here) {
                return None;
            }
            return self.rust_path(file, &path, steps + 1);
        }
        if import.module.is_empty() {
            return self.own(file, import.name.as_deref());
        }
        let module = self.script_module(file, &import.module)?;
        let found = import.name.as_deref().and_then(|name| self.exported(module, name, steps + 1));
        Some(found.unwrap_or(Target { file: module, name: None }))
    }

    // Scripts --------------------------------------------------------------

    /// The file behind `./client`, `~/lib/dates` or the name of a package here.
    fn script_module(&self, file: usize, module: &str) -> Option<usize> {
        let path = &self.sources[file].path;
        let folder = folder_of(path);
        let module = module.split(['?', '#']).next().unwrap_or(module);
        if module.starts_with('.') {
            return self.script_file(&join(folder, module));
        }
        if let Some(rest) = module.strip_prefix('/') {
            // From the page a bundler starts at.
            return self.script_file(&join(folder, rest));
        }
        for (base, pattern, targets) in &self.aliases {
            let inside = base.is_empty() || path.starts_with(&format!("{base}/"));
            let rest = match pattern.split_once('*') {
                Some((start, end)) => module.strip_prefix(start).and_then(|rest| rest.strip_suffix(end)),
                None => (module == pattern).then_some(""),
            };
            if let (true, Some(rest)) = (inside, rest) {
                let found = targets
                    .iter()
                    .find_map(|target| self.script_file(&join(base, &target.replacen('*', rest, 1))));
                if found.is_some() {
                    return found;
                }
            }
        }
        for (folder, name) in &self.packages {
            let Some(rest) = module.strip_prefix(name.as_str()).filter(|_| !name.is_empty()) else {
                continue;
            };
            if rest.is_empty() || rest.starts_with('/') {
                let rest = rest.trim_start_matches('/');
                return ["", "src"]
                    .iter()
                    .find_map(|inner| self.script_file(&join(&join(folder, inner), rest)));
            }
        }
        // `@import 'base.css'` needs no dot.
        module.ends_with(".css").then(|| self.script_file(&join(folder, module))).flatten()
    }

    fn script_file(&self, path: &str) -> Option<usize> {
        let find = |path: &str| self.by_path.get(path).copied();
        if let Some(found) = find(path) {
            return Some(found);
        }
        const ENDINGS: &[&str] = &[
            "ts", "tsx", "js", "jsx", "mts", "mjs", "cts", "cjs", "css", "scss", "less", "astro", "vue",
            "svelte",
        ];
        // Code for Node names the file that a build will make: `./a.js`.
        let plain = [".js", ".jsx", ".mjs", ".cjs"].iter().find_map(|ending| path.strip_suffix(ending));
        [Some(path), plain].into_iter().flatten().find_map(|path| {
            let slash = if path.is_empty() { "" } else { "/" };
            ENDINGS.iter().find_map(|ending| find(&format!("{path}.{ending}"))).or_else(|| {
                ENDINGS.iter().find_map(|ending| find(&format!("{path}{slash}index.{ending}")))
            })
        })
    }

    /// Follows a name to where it is defined, through files that pass it on.
    fn exported(&self, file: usize, name: &str, steps: usize) -> Option<Target> {
        if steps > MAX_STEPS {
            return None;
        }
        if let Some(own) = self.own(file, Some(name)) {
            return Some(own);
        }
        let found = &self.sources[file].found;
        if let Some(import) = found.imports.get(name).filter(|import| import.public) {
            return self.import(file, import, name, steps);
        }
        found.globs.iter().filter(|glob| glob.public).find_map(|glob| {
            let module = self.script_module(file, &glob.module)?;
            self.exported(module, name, steps + 1)
        })
    }

    fn module(&self, file: usize, module: &str, steps: usize) -> Option<usize> {
        if self.sources[file].language == "rust" {
            let path: Vec<String> = module.split("::").map(ToOwned::to_owned).collect();
            return self.rust_path(file, &path, steps + 1).map(|target| target.file);
        }
        self.script_module(file, module)
    }

    // Rust -----------------------------------------------------------------

    /// The nearest folder with a `Cargo.toml`.
    fn crate_folder(&self, path: &str) -> &str {
        self.crates
            .iter()
            .map(|(folder, _)| folder.as_str())
            .find(|folder| folder.is_empty() || path.starts_with(&format!("{folder}/")))
            .unwrap_or("")
    }

    /// Whether a file is a crate of its own: `tests/api.rs`, `src/bin/tool.rs`.
    fn is_crate_root(&self, path: &str) -> bool {
        let inside = path.strip_prefix(self.crate_folder(path)).unwrap_or(path).trim_start_matches('/');
        let (folder, name) = inside.rsplit_once('/').unwrap_or(("", inside));
        matches!(name, "main.rs" | "lib.rs")
            || matches!(folder, "src/bin" | "tests" | "examples" | "benches")
            || inside == "build.rs"
    }

    /// The folder that holds the modules of a file.
    fn module_folder(&self, path: &str) -> String {
        let folder = folder_of(path);
        if self.is_crate_root(path) || path.ends_with("/mod.rs") {
            return folder.to_owned();
        }
        path.strip_suffix(".rs").unwrap_or(path).to_owned()
    }

    fn child(&self, file: usize, name: &str) -> Option<usize> {
        let folder = self.module_folder(&self.sources[file].path);
        let path = join(&folder, name);
        self.by_path
            .get(format!("{path}.rs").as_str())
            .or_else(|| self.by_path.get(format!("{path}/mod.rs").as_str()))
            .copied()
            .filter(|child| *child != file)
    }

    /// The file whose module this one is, up to `lib.rs` or `main.rs`.
    fn parent(&self, file: usize) -> Option<usize> {
        let path = &self.sources[file].path;
        if self.is_crate_root(path) {
            return None;
        }
        let folder = folder_of(path);
        let folder = if path.ends_with("/mod.rs") { folder_of(folder) } else { folder };
        let find = |name: &str| self.by_path.get(join(folder, name).as_str()).copied();
        find("mod.rs")
            .or_else(|| self.by_path.get(format!("{folder}.rs").as_str()).copied())
            .or_else(|| find("lib.rs"))
            .or_else(|| find("main.rs"))
    }

    fn crate_root(&self, file: usize) -> usize {
        let mut root = file;
        for _ in 0..32 {
            match self.parent(root) {
                Some(parent) => root = parent,
                None => break,
            }
        }
        root
    }

    fn rust_path(&self, file: usize, path: &[String], steps: usize) -> Option<Target> {
        if steps > MAX_STEPS {
            return None;
        }
        let (first, rest) = path.split_first()?;
        match first.as_str() {
            "crate" => return self.descend(self.crate_root(file), rest, steps),
            "self" => return self.descend(file, rest, steps),
            "super" => return self.descend(self.parent(file)?, rest, steps),
            _ => {}
        }
        if let Some(import) = self.sources[file].found.imports.get(first) {
            let target = self.import(file, import, first, steps)?;
            return self.within(target, rest, steps);
        }
        if self.names[file].contains(first.as_str()) {
            return self.name_in(file, path);
        }
        if let Some(child) = self.child(file, first).filter(|_| !rest.is_empty()) {
            return self.descend(child, rest, steps);
        }
        if let Some((folder, _)) = self.crates.iter().find(|(_, name)| name == first) {
            let library = self.by_path.get(join(folder, "src/lib.rs").as_str())?;
            return self.descend(*library, rest, steps);
        }
        self.through_globs(file, path, steps, false)
    }

    /// Goes on from what an import led to.
    fn within(&self, target: Target, rest: &[String], steps: usize) -> Option<Target> {
        let Some(name) = target.name else {
            return if rest.is_empty() {
                Some(Target { file: target.file, name: None })
            } else {
                self.descend(target.file, rest, steps + 1)
            };
        };
        let mut path = vec![name];
        path.extend(rest.iter().cloned());
        self.name_in(target.file, &path)
    }

    /// `Tokens::create` if there is such a method, and otherwise `Tokens`.
    fn name_in(&self, file: usize, path: &[String]) -> Option<Target> {
        let method = path.get(1).map(|method| format!("{}::{method}", path[0]));
        self.own(file, method.as_deref()).or_else(|| self.own(file, path.first().map(String::as_str)))
    }

    /// Follows a path from a module: into its modules, its names, and what it
    /// passes on.
    fn descend(&self, mut file: usize, path: &[String], steps: usize) -> Option<Target> {
        if steps > MAX_STEPS {
            return None;
        }
        let mut rest = path;
        while let Some((first, after)) = rest.split_first() {
            if first == "super" {
                file = self.parent(file)?;
            } else if let Some(found) = self.name_in(file, rest).filter(|_| {
                // A module and a function may share a name. More path means the module.
                after.is_empty() || self.child(file, first).is_none()
            }) {
                return Some(found);
            } else if let Some(child) = self.child(file, first) {
                file = child;
            } else if let Some(import) = self.sources[file].found.imports.get(first) {
                let target = self.import(file, import, first, steps + 1)?;
                return self.within(target, after, steps + 1);
            } else {
                // Made by a macro, perhaps. The file is still right.
                return self
                    .through_globs(file, rest, steps, true)
                    .or(Some(Target { file, name: None }));
            }
            rest = after;
        }
        Some(Target { file, name: None })
    }

    fn through_globs(&self, file: usize, path: &[String], steps: usize, public: bool) -> Option<Target> {
        let globs = self.sources[file].found.globs.iter().filter(|glob| glob.public || !public);
        globs.filter_map(|glob| self.module(file, &glob.module, steps + 1)).find_map(|module| {
            if module == file {
                return None;
            }
            self.name_in(module, path).or_else(|| {
                let import = self.sources[module].found.imports.get(&path[0])?;
                let target = self.import(module, import, &path[0], steps + 2)?;
                self.within(target, &path[1..], steps + 2)
            })
        })
    }
}

/// The name a crate is used by: that of its library, or of the package.
fn crate_name(toml: &str) -> String {
    let mut section = "";
    let mut package = "";
    let mut library = "";
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        } else if let Some(value) = line.strip_prefix("name").map(str::trim_start)
            && let Some(name) = value.strip_prefix('=').map(|name| name.trim().trim_matches('"'))
        {
            match section {
                "[package]" => package = name,
                "[lib]" => library = name,
                _ => {}
            }
        }
    }
    if library.is_empty() { package } else { library }.replace('-', "_")
}

/// The `paths` of a `tsconfig.json`, which may hold comments.
fn read_aliases(folder: &str, text: &str) -> Vec<(String, String, Vec<String>)> {
    let config: Value = serde_json::from_str(&without_comments(text)).unwrap_or_default();
    let options = &config["compilerOptions"];
    let base = join(folder, options["baseUrl"].as_str().unwrap_or("."));
    let Some(paths) = options["paths"].as_object() else { return Vec::new() };
    let targets = |value: &Value| {
        let targets = value.as_array().into_iter().flatten();
        targets.filter_map(Value::as_str).map(ToOwned::to_owned).collect()
    };
    paths.iter().map(|(pattern, value)| (base.clone(), pattern.clone(), targets(value))).collect()
}

fn without_comments(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    let mut quoted = false;
    while let Some(letter) = letters.next() {
        match letter {
            '"' => quoted = !quoted,
            '\\' if quoted => {
                plain.push(letter);
                plain.extend(letters.next());
                continue;
            }
            '/' if !quoted && letters.peek() == Some(&'/') => {
                while letters.next_if(|next| *next != '\n').is_some() {}
                continue;
            }
            '/' if !quoted && letters.peek() == Some(&'*') => {
                let mut before = ' ';
                for next in letters.by_ref() {
                    if before == '*' && next == '/' {
                        break;
                    }
                    before = next;
                }
                continue;
            }
            // A comma before the end of a list is fine here, but not in JSON.
            ']' | '}' if !quoted => {
                let kept = plain.trim_end().trim_end_matches(',').len();
                plain.truncate(kept);
            }
            _ => {}
        }
        plain.push(letter);
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::scan;

    /// Writes files into a new folder and scans it. Gives `file#name kind target`.
    fn links_of(files: &[(&str, &str)]) -> Vec<String> {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = folder.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let (outline, _) = scan(folder.path()).unwrap();
        let mut links = Vec::new();
        for file in &outline.files {
            for link in &file.links {
                let from = if link.from.is_empty() { String::new() } else { format!("#{}", link.from) };
                links.push(format!("{}{from} {} {}", file.path, link.kind, link.to));
            }
        }
        links
    }

    #[test]
    fn rust_paths_lead_through_modules_and_reexports() {
        let links = links_of(&[
            ("Cargo.toml", "[package]\nname = \"my-app\"\n[[bin]]\nname = \"tool\"\n"),
            ("src/lib.rs", "pub mod auth;\npub mod db;\nmod web;\npub fn serve() { web::router(); }"),
            ("src/main.rs", "use my_app::auth::Tokens;\nfn main() { my_app::serve(); Tokens::new(); }"),
            (
                "src/db.rs",
                "pub struct Db;\nimpl Db { pub fn validate_name(&self) {} }\npub fn open() -> Db { Db }",
            ),
            (
                "src/auth/mod.rs",
                "mod tokens;\npub use tokens::Tokens;\nuse crate::db::Db;\npub(crate) fn digest(db: &Db) {}",
            ),
            (
                "src/auth/tokens.rs",
                "use super::digest;\nuse crate::db;\npub struct Tokens(db::Db);\n\
                 impl Tokens { pub fn new() -> Self { let db = db::open(); digest(&db); db.validate_name(); Self(db) }\n\
                 pub fn month(&self) {} }",
            ),
            ("src/clock.rs", "pub fn today(date: Date) { date.month(); }"),
            ("src/web.rs", "use crate::auth::*;\npub fn router() -> Tokens { Tokens::new() }"),
            ("tests/api.rs", "mod support;\n#[test]\nfn it_works() { support::client(); }"),
            ("tests/support/mod.rs", "pub fn client() { my_app::db::open(); }"),
        ]);
        for expected in [
            "src/lib.rs#serve uses src/web.rs#router",
            "src/main.rs#main uses src/auth/tokens.rs#Tokens::new",
            "src/main.rs#main uses src/lib.rs#serve",
            "src/auth/mod.rs#digest uses src/db.rs#Db",
            "src/auth/tokens.rs#Tokens uses src/db.rs#Db",
            "src/auth/tokens.rs#Tokens::new uses src/db.rs#open",
            "src/auth/tokens.rs#Tokens::new uses src/auth/mod.rs#digest",
            "src/auth/tokens.rs#Tokens::new uses src/db.rs#Db::validate_name",
            "src/web.rs#router uses src/auth/tokens.rs#Tokens::new",
            "tests/api.rs#it_works uses tests/support/mod.rs#client",
            "tests/support/mod.rs#client uses src/db.rs#open",
        ] {
            assert!(links.iter().any(|link| link == expected), "{expected}\nis not in {links:#?}");
        }
        // Dates have a month as well.
        assert!(!links.iter().any(|link| link.starts_with("src/clock.rs")));
        // `db` is a value here, although there is a module of that name.
        assert!(!links.iter().any(|link| link == "src/auth/tokens.rs#Tokens::new uses src/db.rs"));
    }

    #[test]
    fn script_imports_lead_through_aliases_and_index_files() {
        let links = links_of(&[
            ("web/index.html", "<script type=\"module\" src=\"/src/main.tsx\"></script>"),
            (
                "web/tsconfig.json",
                "{ // short paths\n\"compilerOptions\": { \"paths\": { \"~/*\": [\"./src/*\"], } } }",
            ),
            (
                "web/src/main.tsx",
                "import './app.css'\nimport { Button } from '~/ui'\nimport * as api from '~/api/client'\n\
                 export function App() { return <Button onClick={() => api.get('/')} /> }\n\
                 const Late = lazy(() => import('./late'))",
            ),
            ("web/src/app.css", "@import './base.css';"),
            ("web/src/base.css", "a{}"),
            ("web/src/ui/index.ts", "export * from './button'\n"),
            ("web/src/ui/button.tsx", "export const Button = () => <button />"),
            (
                "web/src/api/client.ts",
                "export const get = (path: string) => request(path)\nconst request = (path: string) => fetch(path)",
            ),
            (
                "web/src/late.ts",
                "import { get } from './api/client.js'\nexport default class Late { load() { get('x') } }",
            ),
        ]);
        for expected in [
            "web/index.html imports web/src/main.tsx",
            "web/src/main.tsx styles web/src/app.css",
            "web/src/app.css styles web/src/base.css",
            "web/src/main.tsx#App renders web/src/ui/button.tsx#Button",
            "web/src/main.tsx#App uses web/src/api/client.ts#get",
            "web/src/main.tsx imports web/src/late.ts",
            "web/src/api/client.ts#get uses web/src/api/client.ts#request",
            "web/src/late.ts#Late.load uses web/src/api/client.ts#get",
        ] {
            assert!(links.iter().any(|link| link == expected), "{expected}\nis not in {links:#?}");
        }
    }

    #[test]
    fn a_configuration_may_hold_comments() {
        let text = r#"{ /* a */ "compilerOptions": { "baseUrl": ".", // b
            "paths": { "@/*": ["src/*", "lib//x/*",], }, }, }"#;
        let aliases = read_aliases("web", text);
        assert_eq!(aliases, [("web".into(), "@/*".into(), vec!["src/*".into(), "lib//x/*".into()])]);
        assert_eq!(
            crate_name("[package]\nname = \"a-b\"\n[lib]\nname = \"c\"\n[[bin]]\nname = \"d\""),
            "c"
        );
    }
}

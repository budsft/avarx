//! Says what a change touches: which functions and other names are different
//! between two states of a project, and what else uses them. It needs both
//! states as folders and no server, so that it also works where nobody has an
//! Avarx, such as in a check on a pull request.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs, io,
    path::Path,
};

use crate::{
    map::{circles, group, shortest_round},
    scan::{self, File, Outline},
};

mod tell;

/// A name in a file. Without a name, it is what stands outside of all names, or
/// a file in which the scanner knows none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Place<'a> {
    file: &'a str,
    name: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate<'a> {
    Changed,
    New,
    Gone,
    /// The same as before, but it was in this file.
    Moved(&'a str),
}

#[derive(Debug)]
struct Change<'a> {
    place: Place<'a>,
    fate: Fate<'a>,
    users: Users<'a>,
}

#[derive(Debug, Default)]
struct Users<'a> {
    /// What uses it and has not changed itself.
    outside: BTreeSet<Place<'a>>,
    /// What uses it and is a part of the change as well.
    inside: BTreeSet<Place<'a>>,
}

#[derive(Debug, Default)]
struct Touched<'a> {
    changes: Vec<Change<'a>>,
    /// Every file that is different, new or gone.
    files: BTreeSet<&'a str>,
    /// Files that are the same in another place, and where they were.
    moved: BTreeMap<&'a str, &'a str>,
    /// The folder that stands for the part of the project a file is in.
    parts: HashMap<&'a str, String>,
    /// Ways from a file back to itself, through several parts, that were not
    /// there before.
    circles: Vec<Vec<&'a str>>,
}

/// Compares two folders and gives the answer in Markdown.
pub fn compare(before: &Path, after: &Path) -> io::Result<String> {
    let scan = |folder: &Path| {
        let named =
            |error: io::Error| io::Error::new(error.kind(), format!("{}: {error}", folder.display()));
        scan::scan(folder).map(|(outline, _)| outline).map_err(named)
    };
    let (old, new) = (scan(before)?, scan(after)?);
    let read = |root: &Path, file: &File| fs::read_to_string(root.join(&file.path)).unwrap_or_default();
    let touched = find(&old, &new, |file| read(before, file), |file| read(after, file));
    Ok(tell::tell(&touched))
}

fn find<'a>(
    old: &'a Outline,
    new: &'a Outline,
    old_text: impl Fn(&File) -> String,
    new_text: impl Fn(&File) -> String,
) -> Touched<'a> {
    let old_files: BTreeMap<&str, &File> = old.files.iter().map(|file| (&*file.path, file)).collect();
    let new_files: BTreeMap<&str, &File> = new.files.iter().map(|file| (&*file.path, file)).collect();
    let moved = moved_files(&old_files, &new_files);
    let mut touched = Touched {
        moved: moved.iter().map(|(now, file)| (*now, &*file.path)).collect(),
        ..Touched::default()
    };

    // What each name was and is, as far as its file is different at all.
    let (mut was, mut is) = (BTreeMap::new(), BTreeMap::new());
    for (path, file) in &new_files {
        let before = moved.get(path).or_else(|| old_files.get(path));
        if before.is_none_or(|before| before.hash != file.hash) {
            touched.files.insert(*path);
            is.extend(own_texts(file, &new_text(file)));
            for (place, text) in before.map(|file| own_texts(file, &old_text(file))).unwrap_or_default()
            {
                was.insert(Place { file: path, ..place }, text);
            }
        }
    }
    let came_from: HashSet<&str> = moved.values().map(|file| &*file.path).collect();
    for (path, file) in &old_files {
        if !new_files.contains_key(path) && !came_from.contains(path) {
            touched.files.insert(*path);
            was.extend(own_texts(file, &old_text(file)));
        }
    }

    let mut fates: BTreeMap<Place, Fate> = BTreeMap::new();
    for (place, text) in &is {
        match was.get(place) {
            None => fates.insert(*place, Fate::New),
            Some(before) if before != text => fates.insert(*place, Fate::Changed),
            Some(_) => None,
        };
    }
    let mut gone: Vec<Place> = was.keys().filter(|place| !is.contains_key(place)).copied().collect();
    for (place, fate) in &mut fates {
        let same = |other: &Place| other.name == place.name && was[other] == is[place];
        if *fate == Fate::New
            && !place.name.is_empty()
            && let Some(index) = gone.iter().position(same)
        {
            *fate = Fate::Moved(gone.remove(index).file);
        }
    }
    fates.extend(gone.into_iter().map(|place| (place, Fate::Gone)));

    let mut users = users(old, new, &moved, &fates);
    let is_plain = |file: &str| {
        let names =
            |files: &BTreeMap<&str, &File>| files.get(file).is_some_and(|file| !file.names.is_empty());
        !names(&old_files) && !names(&new_files)
    };
    for (place, fate) in fates {
        // Lines outside of every name are mostly imports. They only count where
        // the scanner knows no names, as in a style sheet.
        if !place.name.is_empty() || is_plain(place.file) {
            let users = users.remove(&place).unwrap_or_default();
            touched.changes.push(Change { place, fate, users });
        }
    }

    let paths: Vec<&str> =
        new_files.keys().chain(&touched.files).copied().collect::<BTreeSet<_>>().into_iter().collect();
    touched.parts = paths.iter().copied().zip(group(&paths)).collect();
    touched.circles = new_circles(old, new, &moved, &touched.parts);
    touched
}

/// Files that are the same as one that is gone. Gives what each of them was.
fn moved_files<'a>(
    old: &BTreeMap<&'a str, &'a File>,
    new: &BTreeMap<&'a str, &'a File>,
) -> HashMap<&'a str, &'a File> {
    let mut gone: HashMap<&str, Vec<&File>> = HashMap::new();
    for (_, file) in old.iter().filter(|(path, _)| !new.contains_key(*path)) {
        gone.entry(&file.hash).or_default().push(file);
    }
    let added = new.iter().filter(|(path, _)| !old.contains_key(*path));
    added.filter_map(|(path, file)| Some((*path, gone.get_mut(&*file.hash)?.pop()?))).collect()
}

/// The lines of each name, without those of the names inside of it: a class has
/// not changed because one of its methods did.
fn own_texts<'a>(file: &'a File, text: &str) -> Vec<(Place<'a>, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let range = |line: u32, count: u32| {
        let start = (line as usize).saturating_sub(1).min(lines.len());
        start..(start + count as usize).min(lines.len())
    };
    // The innermost name of each line. Longer ones come first, so that those
    // inside of them take over.
    let mut owners = vec![usize::MAX; lines.len()];
    let mut order: Vec<usize> = (0..file.names.len()).collect();
    order.sort_by_key(|index| std::cmp::Reverse(file.names[*index].lines));
    for index in order {
        let name = &file.names[index];
        owners[range(name.line, name.lines)].fill(index);
    }
    let own = |index: usize, all: std::ops::Range<usize>| {
        let own: Vec<&str> = all.filter(|line| owners[*line] == index).map(|line| lines[line]).collect();
        // How far a whole block stands from the edge says nothing.
        let indent = |line: &&str| line.len() - line.trim_start().len();
        let edge = own.iter().filter(|line| !line.trim().is_empty()).map(indent).min().unwrap_or(0);
        let own: Vec<&str> = own
            .iter()
            .map(|line| line.get(edge..).unwrap_or_default().trim_end())
            .filter(|line| !line.is_empty())
            .collect();
        own.join("\n")
    };
    let names = file.names.iter().enumerate().map(|(index, name)| {
        let place = Place { file: &file.path, name: &name.name };
        (place, own(index, range(name.line, name.lines)))
    });
    let rest = (Place { file: &file.path, name: "" }, own(usize::MAX, 0..lines.len()));
    names.chain([rest]).collect()
}

/// `src/db.rs#Db::open`
fn place(key: &str) -> Place<'_> {
    let (file, name) = key.split_once('#').unwrap_or((key, ""));
    Place { file, name }
}

/// What a name is called where it is used: `open` for `Db::open`.
fn short(name: &str) -> &str {
    name.rsplit([':', '.']).next().unwrap_or(name)
}

/// What uses each name that is different, or used it before it was gone.
fn users<'a>(
    old: &'a Outline,
    new: &'a Outline,
    moved: &HashMap<&'a str, &'a File>,
    fates: &BTreeMap<Place<'a>, Fate<'a>>,
) -> HashMap<Place<'a>, Users<'a>> {
    let mut users: HashMap<Place, Users> = HashMap::new();
    let mut still_there = HashSet::new();
    for file in &new.files {
        for link in &file.links {
            let user = Place { file: &file.path, name: &link.from };
            let used = place(&link.to);
            still_there.insert((user, short(used.name)));
            if let Some(Fate::Changed | Fate::New) = fates.get(&used) {
                let users = users.entry(used).or_default();
                let is_inside = fates.contains_key(&user);
                (if is_inside { &mut users.inside } else { &mut users.outside }).insert(user);
            }
        }
    }
    // Whoever used something that is gone, and has not changed, still names it.
    // If the name now leads somewhere else, all is well.
    let now: HashMap<&str, &str> = moved.iter().map(|(now, file)| (&*file.path, *now)).collect();
    let present: HashSet<&str> = new.files.iter().map(|file| &*file.path).collect();
    for file in &old.files {
        let path = now.get(&*file.path).copied().unwrap_or(&file.path);
        for link in file.links.iter().filter(|_| present.contains(path)) {
            let user = Place { file: path, name: &link.from };
            let used = place(&link.to);
            if fates.get(&used) == Some(&Fate::Gone)
                && !fates.contains_key(&user)
                && !still_there.contains(&(user, short(used.name)))
            {
                users.entry(used).or_default().outside.insert(user);
            }
        }
    }
    users
}

/// Circles that lead through a part of the project where there was none.
fn new_circles<'a>(
    old: &'a Outline,
    new: &'a Outline,
    moved: &HashMap<&'a str, &'a File>,
    parts: &HashMap<&'a str, String>,
) -> Vec<Vec<&'a str>> {
    // Both states with the files as they are called now.
    let now: HashMap<&str, &str> = moved.iter().map(|(now, file)| (&*file.path, *now)).collect();
    let files: Vec<&str> = new.files.iter().map(|file| &*file.path).collect();
    let position: HashMap<&str, usize> =
        files.iter().enumerate().map(|(at, path)| (*path, at)).collect();
    let links = |outline: &'a Outline| {
        let at = |path: &'a str| position.get(now.get(path).copied().unwrap_or(path)).copied();
        let all: BTreeSet<(usize, usize)> = outline
            .files
            .iter()
            .flat_map(|file| file.links.iter().map(|link| (&*file.path, place(&link.to).file)))
            .filter_map(|(from, to)| Some((at(from)?, at(to)?)))
            .filter(|(from, to)| from != to)
            .collect();
        all.into_iter().collect::<Vec<_>>()
    };
    let part = |at: usize| parts.get(files[at]).map_or("", String::as_str);
    let (old_links, new_links) = (links(old), links(new));
    let known: HashSet<(usize, usize)> = old_links.iter().copied().collect();
    let old_circles = circles(files.len(), &old_links);
    let mut found = Vec::new();
    for circle in circles(files.len(), &new_links) {
        let through: BTreeSet<&str> = circle.iter().map(|at| part(*at)).collect();
        // It may only have grown within the parts it went through before.
        let before: BTreeSet<&str> = old_circles
            .iter()
            .filter(|old| old.iter().filter(|at| circle.contains(at)).count() > 1)
            .flat_map(|old| old.iter().map(|at| part(*at)))
            .collect();
        if through.len() < 2 || through.is_subset(&before) {
            continue;
        }
        let crosses = |from: usize, to: usize| part(from) != part(to);
        let round = shortest_round(&circle, &new_links, |from, to| {
            crosses(from, to) && !known.contains(&(from, to))
        })
        .or_else(|| shortest_round(&circle, &new_links, crosses));
        found.extend(round.map(|round| round.into_iter().map(|at| files[at]).collect()));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes two states of a project and compares them.
    fn compared(before: &[(&str, &str)], after: &[(&str, &str)]) -> String {
        let folder = tempfile::tempdir().unwrap();
        for (state, files) in [("before", before), ("after", after)] {
            fs::create_dir(folder.path().join(state)).unwrap();
            for (path, text) in files {
                let path = folder.path().join(state).join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            }
        }
        compare(&folder.path().join("before"), &folder.path().join("after")).unwrap()
    }

    fn borrowed(files: &[(String, String)]) -> Vec<(&str, &str)> {
        files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect()
    }

    #[track_caller]
    fn says(text: &str, expected: &[&str], wrong: &[&str]) {
        for one in expected {
            assert!(text.contains(one), "{one:?}\nis not in\n{text}");
        }
        for one in wrong {
            assert!(!text.contains(one), "{one:?}\nis in\n{text}");
        }
    }

    const STORE: &str = "import json\n\
        class Store:\n    limit = 3\n    def find(self):\n        return 1\n    def save(self):\n        return 2\n\
        def helper():\n    return 3\n";
    const WEB: &str = "from shop.store.rows import Store, helper\n\
        def index(store: Store):\n    return store.find()\n\
        def about(store: Store):\n    return helper()\n";
    const JOBS: &str = "from shop.store.rows import Store\ndef nightly(store: Store): store.save()\n";
    const TEST: &str = "from shop.store.rows import Store\ndef test_find(): Store().find()\n";

    /// Parts are folders with some files in them.
    fn shop<'a>(store: &'a str, web: &'a str) -> Vec<(&'a str, &'a str)> {
        let mut files = vec![
            ("shop/store/rows.py", store),
            ("shop/web/pages.py", web),
            ("shop/jobs/nightly.py", JOBS),
            ("tests/test_store.py", TEST),
        ];
        // Enough of them for the folders to become parts of their own.
        for path in FILLING {
            files.push((path, "A = 1\n"));
        }
        files
    }

    const FILLING: &[&str] = &[
        "shop/store/a1.py",
        "shop/store/a2.py",
        "shop/store/a3.py",
        "shop/store/a4.py",
        "shop/store/a5.py",
        "shop/store/a6.py",
        "shop/store/a7.py",
        "shop/store/a8.py",
        "shop/store/a9.py",
        "shop/store/b1.py",
        "shop/store/b2.py",
        "shop/store/b3.py",
        "shop/web/a1.py",
        "shop/web/a2.py",
        "shop/web/a3.py",
        "shop/web/a4.py",
        "shop/web/a5.py",
        "shop/web/a6.py",
        "shop/web/a7.py",
        "shop/web/a8.py",
        "shop/web/a9.py",
        "shop/web/b1.py",
        "shop/web/b2.py",
        "shop/jobs/a1.py",
        "shop/jobs/a2.py",
        "shop/jobs/a3.py",
        "shop/jobs/a4.py",
        "shop/jobs/a5.py",
        "shop/jobs/a6.py",
        "shop/jobs/a7.py",
        "shop/jobs/a8.py",
        "shop/jobs/a9.py",
        "shop/jobs/b1.py",
        "shop/jobs/b2.py",
    ];

    #[test]
    fn a_changed_function_comes_with_what_uses_it() {
        let text = compared(&shop(STORE, WEB), &shop(&STORE.replace("return 1", "return 10"), WEB));
        says(
            &text,
            &[
                "**1 file in `shop/store`.** Functions and other names: 1 changed. 1 other place uses what \
                 changed, and 1 test does.",
                "[\"<b>shop/store</b><br/>1 file changed\"]:::changed",
                "[\"shop/web\"]",
                "-->|1|",
                "- `Store.find` used by `shop/web/pages.py#index` and `tests/test_store.py#test_find`",
            ],
            // Neither the class around it nor its other method has changed.
            &["`Store`", "Store.save", "jobs", "about", "-.->"],
        );
    }

    #[test]
    fn what_only_moved_has_not_changed() {
        let helper = "def helper():\n    return 3\n";
        let above =
            format!("# Rows of the shop\n{}", STORE.replace("import json\n", "import json\n\n\n"));
        let text = compared(&shop(STORE, WEB), &shop(&above, WEB));
        says(
            &text,
            &["**1 file in `shop/store`.**", "**Other files:** `shop/store/rows.py`"],
            &["names:"],
        );

        let web = WEB.replace("import Store, helper", "import Store\nfrom shop.store.a1 import helper");
        let mut after = shop("", &web);
        let store = STORE.replace(helper, "");
        after[0].1 = &store;
        after.iter_mut().find(|(path, _)| *path == "shop/store/a1.py").unwrap().1 = helper;
        let text = compared(&shop(STORE, WEB), &after);
        says(
            &text,
            &["names: 1 moved.", "- Moved here: `helper` from `shop/store/rows.py`"],
            &["still used", "New", "Gone"],
        );

        // A whole file, and nothing else.
        let mut after = shop(STORE, WEB);
        after[2].0 = "shop/jobs/night.py";
        says(
            &compared(&shop(STORE, WEB), &after),
            &[
                "Only 1 file was moved.",
                "**Moved files:** `shop/jobs/night.py` from `shop/jobs/nightly.py`",
            ],
            &["mermaid"],
        );
    }

    #[test]
    fn what_is_gone_but_still_used_is_said() {
        let store = STORE.replace("def helper():\n    return 3\n", "");
        let text = compared(&shop(STORE, WEB), &shop(&store, WEB));
        says(&text, &["- `helper` is gone, but still used by `shop/web/pages.py#about`"], &["#index"]);
    }

    #[test]
    fn parts_that_changed_together_are_joined() {
        let store = format!("{STORE}def count(): return 4\n");
        let web = WEB.replace("helper()", "count()").replace(", helper", ", count");
        let text = compared(&shop(STORE, WEB), &shop(&store, &web));
        says(&text, &["- New: `count`", "- Changed: `about`", "-.->", "1 changed, 1 new"], &["-->|"]);
    }

    #[test]
    fn parts_without_an_arrow_share_a_box() {
        let store = STORE.replace("return 1", "return 10");
        let mut after = shop(&store, WEB);
        let jobs = after.iter().position(|(path, _)| *path == "shop/jobs/a1.py").unwrap();
        after[jobs].1 = "A = 2\n";
        let text = compared(&shop(STORE, WEB), &after);
        says(&text, &["alone[\"<b>Also changed</b><br/>shop/jobs\"]:::changed", "-->|1|"], &[]);
        after[0].1 = STORE;
        let text = compared(&shop(STORE, WEB), &after);
        says(&text, &["**1 file in `shop/jobs`.**"], &["mermaid"]);
    }

    #[test]
    fn a_new_circle_between_parts_is_told_once() {
        let back = format!("from shop.web.pages import index\n{STORE}def show(): index()\n");
        let circle = "**New circle between parts:** `shop/store/rows.py` → `shop/web/pages.py` → \
                      `shop/store/rows.py`";
        says(&compared(&shop(STORE, WEB), &shop(&back, WEB)), &[circle], &[]);
        let more = back.replace("return 1", "return 10");
        says(&compared(&shop(&back, WEB), &shop(&more, WEB)), &["`Store.find`"], &["New circle"]);
    }

    #[test]
    fn a_new_project_has_no_before() {
        let text = compared(&[], &shop(STORE, WEB));
        says(
            &text,
            &["37 files", "- New: `Store`, `Store.find`, `Store.save` and `helper`"],
            &["An arrow", "Nothing else", "gone"],
        );
        says(
            &compared(&shop(STORE, WEB), &shop(STORE, WEB)),
            &["No code has changed."],
            &["mermaid", "<details>"],
        );
        let folder = tempfile::tempdir().unwrap();
        let error = compare(&folder.path().join("nowhere"), folder.path()).unwrap_err().to_string();
        assert!(error.contains("nowhere"), "{error}");
    }

    #[test]
    fn only_tests_are_said_to_be_only_tests() {
        let mut after = shop(STORE, WEB);
        let test = TEST.replace("test_find", "test_all");
        after[3].1 = &test;
        let text = compared(&shop(STORE, WEB), &after);
        says(
            &text,
            &["Only tests have changed, in 1 file.", "**Tests:** `tests/test_store.py`"],
            &["mermaid"],
        );
    }

    #[test]
    fn names_from_the_code_are_only_names() {
        const FOLDER: &str = "shop/@octocat <img src=x>\"];click `#1` \u{202e}|end";
        let files = |result: &str| {
            let method = format!("export class Box {{ '@octocat`<b>'() {{ return {result} }} }}");
            let find = format!("export function find() {{ return {result} }}");
            let mut files =
                vec![(format!("{FOLDER}/box.ts"), method), ("shop/plain/a.ts".to_owned(), find)];
            for index in 0..20 {
                let page = "import { find } from '../plain/a'\nexport function page() { find() }";
                files.push((format!("{FOLDER}/{index}.ts"), page.to_owned()));
                files.push((format!("shop/plain/b{index}.ts"), "let a = 1".to_owned()));
            }
            files
        };
        let (before, after) = (files("1"), files("2"));
        let text = compared(&borrowed(&before), &borrowed(&after));
        says(
            &text,
            &[
                "20 other places use",
                "- `find` used by",
                "-->|20|",
                "#64;octocat #60;img",
                "@octocat'<b>'`",
            ],
            &["\u{202e}"],
        );
        // In the drawing, every sign is a number. Elsewhere, all of it is code.
        let drawing = text.split("```").nth(1).unwrap();
        says(drawing, &["#124;end"], &["@", "`", "<img", "|end", "click #96;#1"]);
        let rest: String = text.split("```").step_by(2).collect();
        let outside: String = rest.lines().flat_map(|line| line.split('`').step_by(2)).collect();
        says(&outside, &[], &["octocat", "<img", "<b>"]);
    }

    #[test]
    fn a_very_large_change_still_fits() {
        let name = "a_rather_long_name_for_a_function_that_does_not_do_much";
        let body: String = (0..60).map(|index| format!("def {name}_{index}(): ...\n")).collect();
        let user = format!("from part0.first import {name}_1\nclass User:\n    first = {name}_1\n");
        let mut files = vec![("part0/first.py".to_owned(), body.clone())];
        for index in 0..900 {
            // Two thirds of the parts use the first one, and the others nothing.
            let text = if index % 3 == 0 { body.clone() } else { user.clone() };
            files.push((format!("part{}/{name}_{index}.py", index % 90), text));
        }
        let text = compared(&[], &borrowed(&files));
        assert!(text.chars().count() < 65_536, "{}", text.chars().count());
        says(&text, &["and 41 more parts", "and 23 more", " more files.", "</details>"], &[]);
        assert_eq!(text.matches("]:::changed").count(), 21);
    }
}

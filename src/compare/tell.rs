//! Puts what a change touches into Markdown, for a comment on GitHub. File
//! names and names in the code can come from anybody, so none of them gets into
//! the text as it is.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

use super::{Change, Fate, Place, Touched};
use crate::scan::is_test;

/// By this, a later answer finds the comment it takes the place of.
const MARK: &str = "<!-- avarx-map -->";
/// GitHub takes 65,536 characters for a comment. This leaves room for the end.
const MAX_LETTERS: usize = 60_000;
/// More than this is no longer seen at a glance.
const MAX_PARTS: usize = 20;
const MAX_ALONE: usize = 6;
const MAX_NAMES: usize = 30;
const MAX_USERS: usize = 6;
const MAX_NAME: usize = 100;

pub fn tell(touched: &Touched<'_>) -> String {
    let mut text = format!("{MARK}\n### What this change touches\n\n{}\n", summary(touched));
    for circle in touched.circles.iter().take(5) {
        let round: Vec<String> = circle.iter().map(|file| code(file)).collect();
        let _ = writeln!(text, "\n**New circle between parts:** {}", round.join(" → "));
    }
    if let Some(drawing) = drawing(touched) {
        let _ = write!(text, "\n```mermaid\n{drawing}```\n\nMarked parts have changed.");
        if drawing.contains("-->") {
            text.push_str(
                " An arrow leads from what uses something to where it was changed, with the number of places \
                 that do.",
            );
        }
        if drawing.contains("-.->") {
            text.push_str(" A dotted arrow means that both ends have changed.");
        }
        text.push('\n');
    }
    let list = list(touched, MAX_LETTERS.saturating_sub(text.chars().count()));
    if !list.is_empty() {
        let _ = write!(
            text,
            "\n<details>\n<summary>What changed, and what uses it</summary>\n\n{list}</details>\n"
        );
    }
    text
}

fn count(number: usize, one: &str, many: &str) -> String {
    if number == 1 { format!("1 {one}") } else { format!("{number} {many}") }
}

/// `a`, `b` and 3 more
fn some(all: &[String], most: usize) -> String {
    let left = all.len().saturating_sub(most);
    let shown = &all[..all.len() - left];
    match (shown, left) {
        ([], _) => String::new(),
        ([only], 0) => only.clone(),
        ([before @ .., last], 0) => format!("{} and {last}", before.join(", ")),
        _ => format!("{} and {left} more", shown.join(", ")),
    }
}

/// Text that nobody can read as anything else: no mention, no link, no HTML.
fn code(text: &str) -> String {
    format!("`{}`", harmless(text).replace('`', "'"))
}

/// Without letters that cannot be seen or turn the direction of a line, and not
/// too long.
fn harmless(text: &str) -> String {
    let hidden = |letter: char| {
        letter.is_control()
            || matches!(letter, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let letters: Vec<char> =
        text.chars().map(|one| if hidden(one) { '\u{fffd}' } else { one }).collect();
    if letters.len() <= MAX_NAME {
        return letters.into_iter().collect();
    }
    // The end of a path says more than its middle.
    let half = MAX_NAME / 2;
    letters[..half].iter().chain(&['…']).chain(&letters[letters.len() - half..]).collect()
}

/// For a label in Mermaid. Whatever could mean something there becomes a number.
fn label(text: &str) -> String {
    let mut label = String::new();
    for letter in harmless(text).chars() {
        if letter.is_alphanumeric() || " /._-".contains(letter) {
            label.push(letter);
        } else {
            let _ = write!(label, "#{};", u32::from(letter));
        }
    }
    label
}

fn part_name(part: &str) -> &str {
    if part.is_empty() { "Top level" } else { part }
}

impl Touched<'_> {
    fn part(&self, file: &str) -> &str {
        self.parts.get(file).map_or("", String::as_str)
    }
}

/// One or two sentences that are enough for whoever reads no further.
fn summary(touched: &Touched<'_>) -> String {
    let code_files: Vec<&str> = touched.files.iter().copied().filter(|file| !is_test(file)).collect();
    if touched.files.is_empty() {
        return match touched.moved.len() {
            0 => "No code has changed.".into(),
            moved => format!("Only {} moved.", count(moved, "file was", "files were")),
        };
    }
    if code_files.is_empty() {
        return format!("Only tests have changed, in {}.", count(touched.files.len(), "file", "files"));
    }
    let named = |fate: fn(&Fate<'_>) -> bool| {
        let ours = |one: &&Change<'_>| !one.place.name.is_empty() && !is_test(one.place.file);
        touched.changes.iter().filter(ours).filter(|one| fate(&one.fate)).count()
    };
    let old = named(|fate| matches!(fate, Fate::Changed | Fate::Gone));
    let what: Vec<String> = [
        (named(|fate| *fate == Fate::Changed), "changed"),
        (named(|fate| *fate == Fate::New), "new"),
        (named(|fate| *fate == Fate::Gone), "gone"),
        (named(|fate| matches!(fate, Fate::Moved(_))), "moved"),
    ]
    .into_iter()
    .filter(|(number, _)| *number > 0)
    .map(|(number, word)| format!("{number} {word}"))
    .collect();
    let parts: BTreeSet<&str> = code_files.iter().map(|file| touched.part(file)).collect();
    let parts: Vec<String> = parts.into_iter().map(|part| code(part_name(part))).collect();
    let mut text = format!("**{} in {}.**", count(code_files.len(), "file", "files"), some(&parts, 4));
    if !what.is_empty() {
        let _ = write!(text, " Functions and other names: {}.", what.join(", "));
    }
    let users: BTreeSet<Place<'_>> =
        touched.changes.iter().flat_map(|change| change.users.outside.iter().copied()).collect();
    let tests = users.iter().filter(|user| is_test(user.file)).count();
    let _ = match (users.len() - tests, tests) {
        // Nobody can use yet what is only new.
        (0, 0) if old == 0 => Ok(()),
        (0, 0) => write!(text, " Nothing else uses what changed, as far as a scan can tell."),
        (0, tests) => write!(text, " Only {} what changed.", count(tests, "test uses", "tests use")),
        (others, 0) => {
            write!(text, " {} what changed.", count(others, "other place uses", "other places use"))
        }
        (others, tests) => write!(
            text,
            " {} what changed, and {}.",
            count(others, "other place uses", "other places use"),
            count(tests, "test does", "tests do")
        ),
    };
    text
}

/// The parts that have changed and those that use them. Tests would point at
/// everything, so they are left out.
fn drawing(touched: &Touched<'_>) -> Option<String> {
    let mut changed: BTreeMap<&str, usize> = BTreeMap::new();
    for file in touched.files.iter().filter(|file| !is_test(file)) {
        *changed.entry(touched.part(file)).or_default() += 1;
    }
    let mut roads: BTreeMap<(&str, &str), BTreeSet<Place<'_>>> = BTreeMap::new();
    let mut together: BTreeSet<(&str, &str)> = BTreeSet::new();
    for change in touched.changes.iter().filter(|change| !is_test(change.place.file)) {
        let to = touched.part(change.place.file);
        for user in change.users.outside.iter().filter(|user| !is_test(user.file)) {
            let from = touched.part(user.file);
            if from != to {
                roads.entry((from, to)).or_default().insert(*user);
            }
        }
        let inside = change.users.inside.iter().filter(|user| !is_test(user.file));
        together
            .extend(inside.map(|user| (touched.part(user.file), to)).filter(|(from, to)| from != to));
    }
    let mut weight: BTreeMap<&str, usize> = BTreeMap::new();
    for ((from, to), users) in &roads {
        *weight.entry(from).or_default() += users.len();
        *weight.entry(to).or_default() += users.len();
    }
    for (from, to) in &together {
        weight.entry(from).or_default();
        weight.entry(to).or_default();
    }
    // Without an arrow, the names of the parts say as much as a drawing.
    if weight.is_empty() {
        return None;
    }
    let mut parts: Vec<&str> = weight.keys().copied().collect();
    parts.sort_by_key(|part| {
        std::cmp::Reverse((changed.contains_key(part), weight.get(part), changed.get(part)))
    });
    let left = parts.len().saturating_sub(MAX_PARTS);
    parts.truncate(MAX_PARTS);
    let mut text = "flowchart LR\n".to_owned();
    for (index, part) in parts.iter().enumerate() {
        let name = label(part_name(part));
        let _ = match changed.get(part) {
            Some(files) => writeln!(
                text,
                "  p{index}[\"<b>{name}</b><br/>{}\"]:::changed",
                count(*files, "file changed", "files changed")
            ),
            None => writeln!(text, "  p{index}[\"{name}\"]"),
        };
    }
    if left > 0 {
        let _ = writeln!(text, "  more[\"and {}\"]", count(left, "more part", "more parts"));
    }
    // One box for all that stands alone, or they would pile up beside the rest.
    let alone: Vec<String> = changed
        .keys()
        .filter(|part| !weight.contains_key(*part))
        .map(|part| label(part_name(part)))
        .collect();
    if !alone.is_empty() {
        let mut lines = alone;
        if lines.len() > MAX_ALONE {
            let left = lines.split_off(MAX_ALONE).len();
            lines.push(format!("and {left} more"));
        }
        let _ = writeln!(text, "  alone[\"<b>Also changed</b><br/>{}\"]:::changed", lines.join("<br/>"));
    }
    let position = |part: &str| parts.iter().position(|other| *other == part);
    for ((from, to), users) in &roads {
        if let (Some(from), Some(to)) = (position(from), position(to)) {
            let _ = writeln!(text, "  p{from} -->|{}| p{to}", users.len());
        }
    }
    for (from, to) in together.iter().filter(|road| !roads.contains_key(*road)) {
        if let (Some(from), Some(to)) = (position(from), position(to)) {
            let _ = writeln!(text, "  p{from} -.-> p{to}");
        }
    }
    text.push_str("  classDef changed fill:#c2371c,stroke:#c2371c,color:#ffffff\n");
    Some(text)
}

fn list(touched: &Touched<'_>, room: usize) -> String {
    let mut files: BTreeMap<&str, Vec<&Change<'_>>> =
        touched.files.iter().map(|file| (*file, Vec::new())).collect();
    for change in &touched.changes {
        files.entry(change.place.file).or_default().push(change);
    }
    let (tests, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|(file, _)| is_test(file));
    // Of some there is nothing to say but that they are different.
    let speaks =
        |change: &&Change<'_>| !change.place.name.is_empty() || !change.users.outside.is_empty();
    let (mut files, plain): (Vec<_>, Vec<_>) =
        files.into_iter().partition(|(_, changes)| changes.iter().any(speaks));
    files.sort_by_key(|(_, changes)| {
        std::cmp::Reverse(changes.iter().map(|change| change.users.outside.len()).sum::<usize>())
    });
    let mut end = String::new();
    let names = |files: Vec<(&str, _)>| files.iter().map(|(file, _)| code(file)).collect::<Vec<_>>();
    let moved = touched.moved.iter().map(|(now, before)| format!("{} from {}", code(now), code(before)));
    for (word, files) in
        [("Other files", names(plain)), ("Moved files", moved.collect()), ("Tests", names(tests))]
    {
        if !files.is_empty() {
            let _ = writeln!(end, "**{word}:** {}\n", some(&files, 20));
        }
    }
    let room = room.saturating_sub(end.chars().count());
    let mut text = String::new();
    let mut used = 0;
    for (index, (file, changes)) in files.iter().enumerate() {
        let entry = entry(file, changes);
        used += entry.chars().count();
        if used > room {
            let _ = writeln!(text, "And {}.\n", count(files.len() - index, "more file", "more files"));
            break;
        }
        text.push_str(&entry);
    }
    text + &end
}

/// A file with its names, the most used ones first.
fn entry(file: &str, changes: &[&Change<'_>]) -> String {
    let mut text = format!("**{}**\n", code(file));
    let mut used: Vec<_> = changes.iter().filter(|change| !change.users.outside.is_empty()).collect();
    used.sort_by_key(|change| std::cmp::Reverse(change.users.outside.len()));
    for change in used.iter().take(MAX_NAMES) {
        let mut users: Vec<_> = change.users.outside.iter().collect();
        users.sort_by_key(|user| (is_test(user.file), user.file != file));
        let users: Vec<String> = users
            .into_iter()
            .map(|user| match user.name {
                "" => code(user.file),
                name if user.file == file => code(name),
                name => code(&format!("{}#{name}", user.file)),
            })
            .collect();
        let what = if change.place.name.is_empty() {
            "It is".to_owned()
        } else if change.fate == Fate::Gone {
            format!("{} is gone, but still", code(change.place.name))
        } else {
            code(change.place.name)
        };
        let _ = writeln!(text, "- {what} used by {}", some(&users, MAX_USERS));
    }
    if used.len() > MAX_NAMES {
        let _ = writeln!(text, "- and {} more that are used", used.len() - MAX_NAMES);
    }
    let mut others: [(&str, Vec<String>); 4] =
        [("Also changed", vec![]), ("New", vec![]), ("Gone", vec![]), ("Moved here", vec![])];
    for change in changes.iter().filter(|one| one.users.outside.is_empty() && !one.place.name.is_empty())
    {
        let name = code(change.place.name);
        match change.fate {
            Fate::Changed => others[0].1.push(name),
            Fate::New => others[1].1.push(name),
            Fate::Gone => others[2].1.push(name),
            Fate::Moved(from) => others[3].1.push(format!("{name} from {}", code(from))),
        }
    }
    if used.is_empty() {
        others[0].0 = "Changed";
    }
    for (word, names) in others.iter().filter(|(_, names)| !names.is_empty()) {
        let _ = writeln!(text, "- {word}: {}", some(names, MAX_NAMES));
    }
    text.push('\n');
    text
}

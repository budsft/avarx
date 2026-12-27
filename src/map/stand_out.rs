//! What a map shows about a project by itself: circles between regions, and
//! files that nothing leads to. Anybody else would have to look at every file
//! for that.

use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    fmt::Write,
};

use sqlx::FromRow;

use crate::{error::Result, projects::Project, state::App};

/// A longer list says no more than that there are many.
const MAX_LISTED: usize = 12;
/// Here a file that nobody imports may well be forgotten. In Rust, the compiler
/// tells about those. In Go, a file is part of its package without an import,
/// and in Python, frameworks find migrations and commands by their place. In
/// other languages a scan does not see who uses what.
const IMPORTING_LANGUAGES: &[&str] = &["typescript", "javascript", "astro"];
/// Tools find what is in these folders by its place, and nothing imports it.
const FOUND_BY_PLACE: &[&str] = &["routes", "pages", "app", "examples", "scripts", "public"];

#[derive(Debug, FromRow)]
struct File {
    id: i64,
    key: String,
    region_id: Option<i64>,
    language: String,
    is_test: bool,
    is_entry: bool,
}

pub async fn stands_out(app: &App, project: &Project) -> Result<String> {
    let files: Vec<File> = sqlx::query_as(
        "SELECT id, key, region_id, language, is_test, is_entry FROM nodes
          WHERE project_id = ?1 AND kind = 'file' ORDER BY key",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    // From file to file. A name is in a file, or in a class that is in one.
    let links: Vec<(i64, i64, bool)> = sqlx::query_as(
        "SELECT DISTINCT COALESCE(above_a.parent_id, a.parent_id, a.id),
                COALESCE(above_b.parent_id, b.parent_id, b.id), l.origin = 'scan'
           FROM links l
           JOIN nodes a ON a.id = l.from_id LEFT JOIN nodes above_a ON above_a.id = a.parent_id
           JOIN nodes b ON b.id = l.to_id LEFT JOIN nodes above_b ON above_b.id = b.parent_id
          WHERE l.project_id = ?1",
    )
    .bind(project.id)
    .fetch_all(&app.db.read)
    .await?;
    let position: HashMap<i64, usize> =
        files.iter().enumerate().map(|(index, file)| (file.id, index)).collect();
    let used: HashSet<i64> =
        links.iter().filter(|(from, to, _)| from != to).map(|(_, to, _)| *to).collect();
    // A page that calls a route is linked to it, and yet does not depend on it.
    let scanned: Vec<(usize, usize)> = links
        .iter()
        .filter(|(from, to, scanned)| *scanned && from != to)
        .filter_map(|(from, to, _)| Some((*position.get(from)?, *position.get(to)?)))
        .collect();

    let mut text = String::new();
    let mut within = 0;
    let region = |index: usize| files[index].region_id;
    for circle in circles(files.len(), &scanned) {
        let regions: BTreeSet<_> = circle.iter().map(|index| region(*index)).collect();
        let Some(round) = shortest_round(&circle, &scanned, |from, to| region(from) != region(to))
        else {
            within += 1;
            continue;
        };
        let round: Vec<_> = round.iter().map(|index| files[*index].key.as_str()).collect();
        let _ = writeln!(
            text,
            "- A circle across {} regions with {} files. The shortest way round: {}",
            regions.len(),
            circle.len(),
            round.join(" > "),
        );
    }
    if text.is_empty() {
        text.push_str("- No circle crosses regions.\n");
    }
    if within > 0 {
        let _ = writeln!(text, "- {within} more circles stay within one region, which is common.");
    }

    let imported: Vec<_> = files.iter().filter(|file| is_for_import(file)).collect();
    let unused: Vec<_> =
        imported.iter().filter(|file| !used.contains(&file.id)).map(|file| file.key.as_str()).collect();
    if !unused.is_empty() {
        let left = unused.len().saturating_sub(MAX_LISTED);
        let more = if left > 0 { format!(", and {left} more") } else { String::new() };
        let listed = unused[..unused.len() - left].join(", ");
        let _ = writeln!(text, "- Nothing imports these, as far as a scan can tell: {listed}{more}");
    } else if !imported.is_empty() {
        text.push_str("- Every file that is there to be imported is imported somewhere.\n");
    }
    Ok(text)
}

/// Whether a file is only of use to others that import it.
fn is_for_import(file: &File) -> bool {
    IMPORTING_LANGUAGES.contains(&file.language.as_str())
        && !file.is_test
        && !file.is_entry
        && !file.key.contains(".config.")
        && !file.key.ends_with(".d.ts")
        && !file.key.split('/').any(|part| FOUND_BY_PLACE.contains(&part))
}

/// Groups in which every one leads to every other one, by Tarjan's method.
/// Without recursion, because a chain of files can be long.
pub fn circles(count: usize, links: &[(usize, usize)]) -> Vec<Vec<usize>> {
    const NEW: usize = usize::MAX;
    let mut out = vec![Vec::new(); count];
    for (from, to) in links {
        out[*from].push(*to);
    }
    let (mut order, mut lowest, mut is_waiting) = (vec![NEW; count], vec![0; count], vec![false; count]);
    let (mut waiting, mut found, mut next) = (Vec::new(), Vec::new(), 0);
    for start in 0..count {
        if order[start] != NEW {
            continue;
        }
        // Each step is a node, and how many of its links have been followed.
        let mut path = vec![(start, 0)];
        while let Some((node, followed)) = path.last_mut() {
            let node = *node;
            if order[node] == NEW {
                (order[node], lowest[node], is_waiting[node]) = (next, next, true);
                waiting.push(node);
                next += 1;
            }
            if let Some(&to) = out[node].get(*followed) {
                *followed += 1;
                if order[to] == NEW {
                    path.push((to, 0));
                } else if is_waiting[to] {
                    lowest[node] = lowest[node].min(order[to]);
                }
                continue;
            }
            path.pop();
            if let Some((before, _)) = path.last() {
                lowest[*before] = lowest[*before].min(lowest[node]);
            }
            if lowest[node] == order[node] {
                let start = waiting.iter().rposition(|other| *other == node).unwrap_or(0);
                let mut circle = waiting.split_off(start);
                for member in &circle {
                    is_waiting[*member] = false;
                }
                if circle.len() > 1 {
                    circle.sort_unstable();
                    found.push(circle);
                }
            }
        }
    }
    found.sort_by_key(|circle| std::cmp::Reverse(circle.len()));
    found
}

/// The shortest way from a file back to itself that takes one of the links that
/// count, such as one to another region.
pub fn shortest_round(
    circle: &[usize],
    links: &[(usize, usize)],
    counts: impl Fn(usize, usize) -> bool,
) -> Option<Vec<usize>> {
    let inside: HashSet<usize> = circle.iter().copied().collect();
    let mut out: HashMap<usize, Vec<usize>> = HashMap::new();
    for (from, to) in links.iter().filter(|(from, to)| inside.contains(from) && inside.contains(to)) {
        out.entry(*from).or_default().push(*to);
    }
    let back = |from: usize, to: usize| {
        let mut before = HashMap::from([(from, from)]);
        let mut next = VecDeque::from([from]);
        while let Some(node) = next.pop_front() {
            if node == to {
                let mut way = vec![node];
                while way[way.len() - 1] != from {
                    way.push(before[&way[way.len() - 1]]);
                }
                way.reverse();
                return Some(way);
            }
            for other in out.get(&node).into_iter().flatten() {
                before.entry(*other).or_insert_with(|| {
                    next.push_back(*other);
                    node
                });
            }
        }
        None
    };
    links
        .iter()
        .filter(|(from, to)| inside.contains(from) && inside.contains(to) && counts(*from, *to))
        .filter_map(|(from, to)| {
            let mut round = vec![*from];
            round.extend(back(*to, *from)?);
            Some(round)
        })
        .min_by_key(Vec::len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circles_are_found_and_the_shortest_way_round_them() {
        // 0 > 1 > 2 > 0 with a short cut 2 > 1, then 3 > 4 > 3, and 5 on its own.
        let links = [(0, 1), (1, 2), (2, 0), (2, 1), (2, 3), (3, 4), (4, 3), (4, 5)];
        assert_eq!(circles(6, &links), [vec![0, 1, 2], vec![3, 4]]);
        let crosses = |from: usize, to: usize| (from > 1) != (to > 1);
        assert_eq!(shortest_round(&[0, 1, 2], &links, crosses), Some(vec![1, 2, 1]));
        assert_eq!(shortest_round(&[3, 4], &links, crosses), None);
        assert_eq!(circles(3, &[(0, 1), (1, 2)]), Vec::<Vec<usize>>::new());
    }

    #[test]
    fn a_long_chain_does_not_need_a_deep_stack() {
        let count = 200_000;
        let mut links: Vec<_> = (1..count).map(|index| (index - 1, index)).collect();
        links.push((count - 1, 0));
        assert_eq!(circles(count, &links)[0].len(), count);
    }
}

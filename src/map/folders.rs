//! Regions for a project that nobody has described yet, by its folders.

use std::collections::BTreeMap;

/// More files than this are too many to take in, and fewer hardly a region.
const MANY: usize = 36;
const FEW: usize = 4;

#[derive(Default)]
struct Folder<'a> {
    files: Vec<usize>,
    folders: BTreeMap<&'a str, Folder<'a>>,
}

impl<'a> Folder<'a> {
    fn total(&self) -> usize {
        self.files.len() + self.folders.values().map(Self::total).sum::<usize>()
    }

    fn all(&self, groups: &mut [String], group: &str) {
        for file in &self.files {
            group.clone_into(&mut groups[*file]);
        }
        for folder in self.folders.values() {
            folder.all(groups, group);
        }
    }

    fn split(&self, groups: &mut [String], path: &str) {
        if self.total() <= MANY {
            return self.all(groups, path);
        }
        for file in &self.files {
            path.clone_into(&mut groups[*file]);
        }
        for (name, folder) in &self.folders {
            if folder.total() < FEW {
                folder.all(groups, path);
            } else {
                let path = if path.is_empty() { (*name).to_owned() } else { format!("{path}/{name}") };
                folder.split(groups, &path);
            }
        }
    }
}

/// A folder for each path. Big folders are split and small ones joined to the
/// one they are in.
pub fn group(paths: &[&str]) -> Vec<String> {
    let mut root = Folder::default();
    for (index, path) in paths.iter().enumerate() {
        let mut folder = &mut root;
        let mut parts: Vec<_> = path.split('/').collect();
        parts.pop();
        for part in parts {
            folder = folder.folders.entry(part).or_default();
        }
        folder.files.push(index);
    }
    let mut groups = vec![String::new(); paths.len()];
    // Even a small project is easier to read in its two or three parts.
    if root.total() <= MANY && root.folders.values().filter(|folder| folder.total() >= FEW).count() > 1 {
        for (name, folder) in &root.folders {
            folder.all(&mut groups, if folder.total() >= FEW { name } else { "" });
        }
    } else {
        root.split(&mut groups, "");
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_folders_are_split_and_small_ones_joined() {
        let mut paths = vec!["Cargo.toml".to_owned(), "src/main.rs".into(), "src/tiny/one.rs".into()];
        paths.extend((0..20).map(|index| format!("src/api/{index}.rs")));
        paths.extend((0..20).map(|index| format!("src/jobs/{index}.rs")));
        paths.extend((0..5).map(|index| format!("tests/{index}.rs")));
        let paths: Vec<_> = paths.iter().map(String::as_str).collect();
        let groups = group(&paths);
        assert_eq!(&groups[..4], ["", "src", "src", "src/api"]);
        assert_eq!((groups[23].as_str(), groups[43].as_str()), ("src/jobs", "tests"));
        assert_eq!(group(&["a.rs", "b/c.rs"]), ["", ""]);
    }
}

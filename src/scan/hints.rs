//! The first sentence a file says about itself. It spares an AI from opening
//! the file, and it is only printed on the machine where the code is.

use super::Source;

pub struct Hint {
    pub path: String,
    pub text: String,
}

const MAX_LETTERS: usize = 180;

pub fn all(sources: &[Source]) -> Vec<Hint> {
    let hint = |source: &Source| {
        let text = match source.language {
            "python" => docstring(&source.text),
            "go" => package_comment(&source.text),
            _ => None,
        };
        let text = first_sentence(&text.or_else(|| opening_comment(&source.text))?)?;
        Some(Hint { path: source.path.clone(), text })
    };
    sources.iter().filter_map(hint).collect()
}

/// The comment a file begins with, without its marks.
fn opening_comment(text: &str) -> Option<String> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let text = if text.starts_with("#!") { text.split_once('\n')?.1.trim_start() } else { text };
    if let Some(block) = text.strip_prefix("/*").or_else(|| text.strip_prefix("<!--")) {
        let block = block.split("*/").next()?.split("-->").next()?;
        let lines = block.lines().map(|line| line.trim().trim_start_matches('*').trim());
        return Some(lines.collect::<Vec<_>>().join(" "));
    }
    let mark = ["//!", "//", "--", "# "].into_iter().find(|mark| text.starts_with(mark))?;
    let lines = text.lines().map_while(|line| line.trim_start().strip_prefix(mark.trim_end()));
    Some(lines.map(|line| line.trim_start_matches(['/', '!']).trim()).collect::<Vec<_>>().join(" "))
}

/// The text a Python file begins with, after comments such as a licence.
fn docstring(text: &str) -> Option<String> {
    let start = text
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty() || line.starts_with('#'))
        .map(str::len)
        .sum();
    let text = &text[start..];
    let mark = ["\"\"\"", "'''"].into_iter().find(|mark| text.starts_with(mark))?;
    let text = text[mark.len()..].split(mark).next()?;
    // A heading counts, and it often has no full stop.
    Some(text.trim().split("\n\n").next()?.to_owned())
}

/// The comment right above `package`, which Go shows as what the package is for.
fn package_comment(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let package = lines.iter().position(|line| line.starts_with("package "))?;
    let start = lines[..package].iter().rposition(|line| !line.starts_with("//")).map_or(0, |at| at + 1);
    let lines = lines[start..package].iter().filter(|line| !line.starts_with("//go:"));
    let lines: Vec<&str> = lines.map(|line| line.trim_start_matches('/').trim()).collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

fn first_sentence(comment: &str) -> Option<String> {
    let comment = comment.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = comment.find(". ").map_or(comment.len(), |end| end + 1);
    let sentence: String = comment[..end].chars().take(MAX_LETTERS).collect();
    let useful = sentence.split(' ').count() >= 3
        && !["eslint", "prettier", "syntax=", "Copyright", "SPDX", "@ts-"]
            .iter()
            .any(|noise| sentence.contains(noise));
    useful.then_some(sentence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_heard_by_its_first_sentence() {
        let hint = |text: &str| opening_comment(text).and_then(|comment| first_sentence(&comment));
        assert_eq!(
            hint("//! Tokens of AIs, stored\n//! as hashes. More text.\nuse a;").as_deref(),
            Some("Tokens of AIs, stored as hashes.")
        );
        assert_eq!(
            hint("/**\n * Follows the events.\n */\nexport {}").as_deref(),
            Some("Follows the events.")
        );
        assert_eq!(hint("#!/bin/sh\n# Builds the image\nset -e").as_deref(), Some("Builds the image"));
        assert_eq!(
            docstring("# Copyright 2020\n\n\"\"\"\nSends mail to members\n\nMore.\n\"\"\"\nimport a")
                .as_deref(),
            Some("Sends mail to members")
        );
        assert_eq!(docstring("import a\nx = \"\"\"text\"\"\""), None);
        assert_eq!(
            package_comment(
                "// Copyright 2020\n\n//go:build linux\n// Package db keeps\n// rows.\npackage db"
            )
            .as_deref(),
            Some("Package db keeps rows.")
        );
        assert_eq!(hint("-- One row for each run.\nCREATE").as_deref(), Some("One row for each run."));
        for quiet in
            ["use a;", "// eslint-disable-next-line no-console", "# syntax=docker/dockerfile:1", "// ok"]
        {
            assert_eq!(hint(quiet), None, "{quiet}");
        }
    }
}

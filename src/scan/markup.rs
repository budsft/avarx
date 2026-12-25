//! What pages and style sheets bring in. They define no names of their own.

use super::{Found, Import, Reference, Relation, script};

/// The value of an attribute, wherever it is in the text.
fn attributes<'a>(text: &'a str, element: &str, attribute: &str) -> Vec<&'a str> {
    let mut values = Vec::new();
    for part in text.split(&format!("<{element}")).skip(1) {
        let Some(tag) = part.split('>').next() else { continue };
        let Some((_, rest)) = tag.split_once(&format!("{attribute}=")) else { continue };
        let Some(quote) = rest.chars().next().filter(|first| matches!(first, '"' | '\'')) else {
            continue;
        };
        if let Some(value) = rest[1..].split(quote).next() {
            values.push(value);
        }
    }
    values
}

pub fn html(text: &str) -> Found {
    let mut found = Found::default();
    let own = |address: &&str| !address.contains("//") && !address.contains(':');
    for script in attributes(text, "script", "src").into_iter().filter(own) {
        found.mentions.push((script.to_owned(), Relation::Imports));
    }
    for style in attributes(text, "link", "href").into_iter().filter(own) {
        if style.ends_with(".css") {
            found.mentions.push((style.to_owned(), Relation::Styles));
        }
    }
    found
}

pub fn css(text: &str) -> Found {
    let mut found = Found::default();
    for rule in ["@import", "@use", "@forward"] {
        for part in text.split(rule).skip(1) {
            let rest = part.trim_start().trim_start_matches("url(");
            let Some(quote) = rest.chars().next().filter(|first| matches!(first, '"' | '\'')) else {
                continue;
            };
            if let Some(module) = rest[1..].split(quote).next() {
                found.mentions.push((module.to_owned(), Relation::Styles));
            }
        }
    }
    found
}

/// The script between the fences, and the components of the template below it.
pub fn astro(text: &str, path: &str) -> Found {
    let (script, template) = match text.trim_start().strip_prefix("---") {
        Some(rest) => rest.split_once("\n---").unwrap_or((rest, "")),
        None => ("", text),
    };
    let mut found = script::read(script, &format!("{path}.ts"));
    // The page is one thing, so what is used in it belongs to all of it.
    for reference in &mut found.references {
        reference.from.clear();
    }
    found.names.clear();
    found.imports.retain(|_, import: &mut Import| !import.module.is_empty());
    for tag in template.split('<').skip(1) {
        let name: String =
            tag.chars().take_while(|letter| letter.is_alphanumeric() || *letter == '.').collect();
        if name.starts_with(char::is_uppercase) {
            let path = name.split('.').map(ToOwned::to_owned).collect();
            let kind = Relation::Renders;
            found.references.push(Reference { from: String::new(), path, kind, method: false });
        }
    }
    found.references.sort_unstable();
    found.references.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_bring_in_scripts_styles_and_components() {
        let page = html(
            r#"<link rel="stylesheet" href="/a.css"><link rel="icon" href="/x.svg">
               <script type="module" src='/src/main.tsx'></script><script src="https://cdn.test/x.js"></script>"#,
        );
        let expected =
            [("/src/main.tsx".to_owned(), Relation::Imports), ("/a.css".to_owned(), Relation::Styles)];
        assert_eq!(page.mentions, expected);

        let sheet = css("@import './boxes.css';\n@import url(\"base.css\");\n@import 'tailwindcss';");
        let modules: Vec<_> = sheet.mentions.iter().map(|(module, _)| module.as_str()).collect();
        assert_eq!(modules, ["./boxes.css", "base.css", "tailwindcss"]);

        let post = "---\nimport Layout from '../layouts/Base.astro'\nconst title = 'x'\n---\n<Layout><p>Hi</p></Layout>";
        let found = astro(post, "src/pages/index.astro");
        assert_eq!(found.imports["Layout"].module, "../layouts/Base.astro");
        assert!(
            found.references.iter().any(|one| one.path == ["Layout"] && one.kind == Relation::Renders)
        );
        assert!(found.names.is_empty());
    }
}

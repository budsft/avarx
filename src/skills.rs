//! Skills that Avarx hands to an AI: folders with a `SKILL.md`.

/// A skill as it is handed out.
#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub description: String,
    /// Path and content. The first one is `SKILL.md`.
    pub files: Vec<(String, String)>,
}

/// What Avarx itself can teach.
const BUILT_IN: &[&str] = &[include_str!("../skills/vibemap/SKILL.md")];

pub fn built_in() -> Vec<Skill> {
    BUILT_IN.iter().filter_map(|text| from_markdown(text).ok()).collect()
}

/// Reads the head of a `SKILL.md`, which has to give a name and a description.
pub fn from_markdown(text: &str) -> Result<Skill, String> {
    let head = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"))
        .map(|(head, _)| head)
        .ok_or("a SKILL.md begins with a head between two lines of `---`")?;
    let field = |name: &str| {
        let value = head.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        let value = value.trim();
        let quoted = value.len() > 1
            && [('"', '"'), ('\'', '\'')]
                .iter()
                .any(|(open, close)| value.starts_with(*open) && value.ends_with(*close));
        Some(if quoted { value[1..value.len() - 1].to_owned() } else { value.to_owned() })
    };
    let name = field("name").filter(|name| is_valid_name(name));
    let name = name.ok_or("the head needs a `name` of small letters, digits and hyphens")?;
    let description =
        field("description").filter(|text| !text.is_empty() && text.chars().count() <= 1024);
    let description =
        description.ok_or("the head needs a `description` of one line, up to 1024 characters")?;
    Ok(Skill { name, description, files: vec![("SKILL.md".into(), text.to_owned())] })
}

fn is_valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .chars()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-')
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
}

impl Skill {
    /// The instructions without the head, for programs that do not know skills.
    pub fn instructions(&self) -> &str {
        let text = self.files.first().map_or("", |(_, text)| text.as_str());
        let body = text.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---"));
        body.map_or(text, |(_, body)| body.trim_start_matches('-').trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_skill_can_be_read() {
        let skills = built_in();
        assert_eq!(skills.len(), BUILT_IN.len());
        for skill in skills {
            assert!(skill.instructions().starts_with("# "), "{}", skill.name);
            assert!(skill.description.contains("Use when"), "{} does not say when", skill.name);
        }
    }

    #[test]
    fn the_head_says_what_a_skill_is() {
        let skill =
            from_markdown("---\nname: tidy-up\ndescription: \"Tidies: up.\"\n---\n\n# Tidy\n").unwrap();
        assert_eq!((skill.name.as_str(), skill.description.as_str()), ("tidy-up", "Tidies: up."));
        assert_eq!(skill.instructions(), "# Tidy");
        for bad in ["# Tidy", "---\nname: Tidy Up\ndescription: x\n---\n", "---\nname: tidy\n---\n"] {
            assert!(from_markdown(bad).is_err(), "{bad}");
        }
    }
}

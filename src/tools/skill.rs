use std::fmt::Write;

use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    error::{Error, Result},
    skills,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// The name of the skill, such as `vibemap`. Without it you get the list of all skills.
    #[serde(default)]
    name: Option<String>,
    /// One of its other files, when the instructions refer to it.
    #[serde(default)]
    file: Option<String>,
}

pub async fn read(context: &Context<'_>, input: Read) -> Result<String> {
    let skills = skills::offered(context.app, context.caller).await?;
    let Some(name) = input.name else {
        let mut text = String::new();
        for skill in &skills {
            let _ = writeln!(text, "- {}: {}", skill.name, skill.description);
        }
        return Ok(text);
    };
    let name = name.trim().trim_start_matches("avarx:");
    let skill = skills.iter().find(|skill| skill.name == name).ok_or_else(|| {
        let names: Vec<_> = skills.iter().map(|skill| skill.name.as_str()).collect();
        Error::not_found(
            "unknown_skill",
            format!("there is no skill {name:?}; there are {}", names.join(", ")),
        )
    })?;
    if let Some(path) = input.file {
        let file = skill.files.iter().find(|(known, _)| *known == path);
        return file.map(|(_, text)| text.clone()).ok_or_else(|| {
            let paths: Vec<_> = skill.files.iter().map(|(path, _)| path.as_str()).collect();
            Error::not_found(
                "unknown_file",
                format!("{name} has no {path:?}; it has {}", paths.join(", ")),
            )
        });
    }
    let mut text = skill.instructions().to_owned();
    if skill.files.len() > 1 {
        text.push_str("\n\nOther files of this skill: ");
        let paths: Vec<_> = skill.files[1..].iter().map(|(path, _)| path.as_str()).collect();
        text.push_str(&paths.join(", "));
    }
    Ok(text)
}

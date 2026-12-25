//! Changing a long text without sending all of it, and without losing what
//! somebody else has written meanwhile.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::error::{Error, Result};

/// One part of a text that is replaced.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    /// A part of the text exactly as it is now. It has to be there only once. Leave it empty to add
    /// something at the end.
    #[serde(default)]
    pub old: String,
    /// What takes its place.
    pub new: String,
}

/// Makes the edits one after another. An AI is told which one does not fit.
pub fn edited(text: &str, edits: &[Edit]) -> Result<String> {
    let mut text = text.to_owned();
    for Edit { old, new } in edits {
        if old.is_empty() {
            let end = text.trim_end().len();
            text.truncate(end);
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str(new);
            continue;
        }
        let shown: String = old.chars().take(80).collect();
        text = match text.matches(old.as_str()).count() {
            1 => text.replacen(old.as_str(), new, 1),
            0 => {
                return Err(Error::bad_request(
                    "edit_not_found",
                    format!("this is not in the text, so nothing was changed: {shown:?}"),
                ));
            }
            count => {
                return Err(Error::bad_request(
                    "edit_not_unique",
                    format!(
                        "this is in the text {count} times, so nothing was changed; include more of what \
                         is around it: {shown:?}"
                    ),
                ));
            }
        };
    }
    Ok(text)
}

/// Refuses to save over a change that the person has not seen. Both are the
/// time of the last change: the one that is stored, and the one they began with.
pub fn must_be_seen(stored: Option<i64>, seen: Option<i64>) -> Result<()> {
    if stored == seen {
        return Ok(());
    }
    Err(Error::conflict("changed_meanwhile", "somebody has changed this while you were writing"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(old: &str, new: &str) -> Edit {
        Edit { old: old.into(), new: new.into() }
    }

    #[test]
    fn only_an_edit_that_is_clear_is_made() {
        let text = "Deploy with `make up`.\nLogs: `make logs`.\n";
        let changed = edited(text, &[edit("`make up`", "`just up`"), edit("", "Ask Vera.")]).unwrap();
        assert_eq!(changed, "Deploy with `just up`.\nLogs: `make logs`.\n\nAsk Vera.");
        assert_eq!(edited("", &[edit("", "First.")]).unwrap(), "First.");
        assert!(edited(text, &[edit("`make", "`just")]).unwrap_err().to_string().contains("2 times"));
        assert!(edited(text, &[edit("docker", "podman")]).unwrap_err().to_string().contains("not in"));
    }
}

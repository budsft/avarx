//! Everything an AI can do here. MCP and the web API offer the same tools, and
//! both end in `call`. Answers are text, written to be read by an AI: short,
//! and with what to do next.

mod advice;
mod map;
mod plan;
mod routine;
mod skill;
mod start;
mod suggest;
mod varchive;
mod vardrobe;

use std::sync::{Arc, LazyLock};

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::{
    auth::Caller,
    error::{Error, Result},
    projects::{self, Project, Whereabouts},
    state::AppState,
};

/// Who calls a tool, and the address they know this Avarx by.
pub struct Context<'a> {
    pub app: &'a AppState,
    pub caller: &'a Caller,
    pub address: &'a str,
}

impl Context<'_> {
    /// The project a tool was asked about.
    async fn project(&self, slug: &str) -> Result<Project> {
        let whereabouts = Whereabouts { project: Some(slug), ..Whereabouts::default() };
        projects::recognise(self.app, self.caller, &whereabouts).await?.ok_or_else(|| {
            Error::bad_request("no_project", "say which project; `start` tells you its short name")
        })
    }
}

pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub writes: bool,
    /// JSON Schema of the arguments.
    pub schema: Arc<Map<String, Value>>,
}

macro_rules! tools {
    ($($name:literal, $title:literal, writes: $writes:literal, $function:path as $input:ty, $description:literal;)+) => {
        pub static ALL: LazyLock<Vec<Tool>> = LazyLock::new(|| vec![$(Tool {
            name: $name,
            title: $title,
            description: $description,
            writes: $writes,
            schema: Arc::new(schema::<$input>()),
        }),+]);

        pub async fn call(context: &Context<'_>, name: &str, arguments: Value) -> Result<String> {
            match name {
                $($name => $function(context, arguments_of::<$input>(arguments)?).await,)+
                _ => Err(Error::not_found("unknown_tool", format!(
                    "there is no tool {name:?}; if your program lists it, that list is from before an \
                     update, so ask the person to restart the program"
                ))),
            }
        }
    };
}

tools! {
    "start", "Start in a project", writes: false, start::start as start::Start,
    "Call this first when you begin to work in a project, and before any other Avarx tool. Tells you \
     which project this is, the rules its people want you to follow, the skills they wrote, and what \
     is waiting: plans, routines, and parts of the map that are out of date.";

    "map_scan", "Scan a project", writes: true, map::scan as map::OfProject,
    "The first step of a map. Gives a command to run in the project's folder. It reads the code there and \
     sends Avarx the paths, names and links, but no code. Run it again when code has changed.";

    "map_work", "Get files to describe", writes: false, map::work as map::OfProject,
    "The next files that need a description on the map, with their names and links, so that you rarely \
     have to open them. Files that have changed come with what was said before. Answer with `map_write`.";

    "map_write", "Describe files on the map", writes: true, map::write as crate::map::Description,
    "Puts regions, descriptions of files, and links that a scan cannot see on the map. Send many lines at \
     once. The answer says which lines were not understood and holds the next files to describe.";

    "map_read", "Look at the map", writes: false, map::read as map::Read,
    "Finds your way in a project without reading its code. Without `about` and `find`: its regions, where \
     it begins, what is used most, and what stands out, such as circles between regions. With `about`: one region, file or name with all its links, for \
     example to see what a change affects. With `find`: where something is.";

    "advice_read", "Read the advice", writes: false, advice::read as advice::Read,
    "What was noticed about this project before: what is worth fixing, could be better, or is good to know. \
     With a `number`, all of one piece, such as when the person says \"look into advice 3\".";

    "advice_write", "Give advice", writes: true, advice::give as advice::Give,
    "Puts what you noticed about the project where its person finds it, with a number for each piece. Only \
     when they ask for advice, and read the skill `vibecheck` first.";

    "advice_update", "Report on advice", writes: true, advice::update as advice::Update,
    "Tells the person what came out of a piece of advice that you have looked into.";

    "varchive_read", "Read the Varchive", writes: false, varchive::read as varchive::Read,
    "The Varchive holds private pages about a project: how it works, how to run it, decisions and traps. \
     Look here before you work on a part that you do not know, and when the code does not say why.";

    "varchive_write", "Write in the Varchive", writes: true, varchive::write as varchive::WritePage,
    "Adds or changes a private page in the Varchive. Read the skill `vibedoc` first. Never write a \
     password, key or token on a page.";

    "plan_read", "Read a plan", writes: false, plan::read as plan::Read,
    "What a person wants to have done in this project, step by step. Read the skill `plan` before you work \
     on one.";

    "plan_write", "Draft plans", writes: true, plan::write as plan::WritePlans,
    "Writes plans for the person, as drafts that they read and make ready in the browser. Only when they ask \
     for a plan, and read the skill `vibeplan` first. To change any other plan, use `suggest`.";

    "plan_update", "Report on a plan", writes: true, plan::update as plan::Update,
    "Tells the person how far the work on a plan is: call it when you begin a step, when it is done, and \
     when something is in the way. They watch this in the browser.";

    "routine_start", "Begin a routine", writes: true, routine::start as routine::Start,
    "The same work in many projects, such as a daily look at security alerts. Without `routine` you get \
     the list. With it, you get the instruction and the projects to go through. Read the skill `routine` \
     first.";

    "routine_report", "Report from a routine", writes: true, routine::report as routine::Report,
    "What you found or did in a project during a run of a routine. Call it after each project. The answer \
     says which projects are left.";

    "vardrobe_find", "Look into the Vardrobe", writes: false, vardrobe::find as vardrobe::Find,
    "Parts of interfaces that were taken out of projects to be used again: buttons, dialogs, cards and \
     more. Look here before you design one, when the person wants something that they have liked before.";

    "vardrobe_get", "Take a piece", writes: false, vardrobe::get as vardrobe::Get,
    "Everything about one piece: how to use it, code that runs on its own, and the original code.";

    "vardrobe_save", "Put a piece in", writes: true, vardrobe::save as vardrobe::Save,
    "Puts a part of an interface into the Vardrobe, or corrects one that is there. Read the skill \
     `vibesect` first: the code has to run without the project it is from.";

    "suggest", "Suggest a change", writes: true, suggest::suggest as suggest::Suggest,
    "Proposes a change to rules, skills, plans or routines, or a new one of these. You cannot change them \
     yourself, because they steer every AI. The person sees your text next to the present one and decides. \
     For a plan that they have asked you for, use `plan_write`.";

    "skill_read", "Read a skill", writes: false, skill::read as skill::Read,
    "Instructions for a kind of work, such as `vibemap`. Only needed if your program does not list the \
     skills of Avarx by itself.";
}

fn schema<T: JsonSchema>() -> Map<String, Value> {
    let Value::Object(mut schema) = schemars::schema_for!(T).to_value() else { return Map::new() };
    // The name of a Rust type means nothing to an AI.
    schema.remove("$schema");
    schema.remove("title");
    schema.remove("description");
    schema
}

fn arguments_of<T: DeserializeOwned>(arguments: Value) -> Result<T> {
    let arguments = if arguments.is_null() { Value::Object(Map::new()) } else { arguments };
    serde_json::from_value(arguments)
        .map_err(|error| Error::bad_request("invalid_arguments", error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_described_for_an_ai() {
        assert!(crate::mcp::INSTRUCTIONS.len() < 2000, "programs would cut the instructions off");
        for tool in ALL.iter() {
            assert!(tool.description.len() < 2000, "{} has a long description", tool.name);
            assert_eq!(tool.schema["type"], "object", "{}", tool.name);
            let Some(properties) = tool.schema.get("properties").and_then(Value::as_object) else {
                continue;
            };
            for (name, property) in properties {
                assert!(
                    property.get("description").is_some(),
                    "{}.{name} needs a description",
                    tool.name
                );
            }
        }
    }
}

use std::fmt::Write;

use schemars::JsonSchema;
use serde::Deserialize;

use super::Context;
use crate::{
    clock::written,
    error::{Error, Result},
    plans::{self, Draft, Plan, PlanCard, PlanState, StepChange, StepState},
    projects::Project,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// The short name of the project.
    project: String,
    /// The number of a plan. Without it you get the one that is being worked on, or the list.
    #[serde(default)]
    plan: Option<i64>,
}

pub async fn read(context: &Context<'_>, input: Read) -> Result<String> {
    let project = context.project(&input.project).await?;
    if let Some(id) = input.plan {
        let plan = plans::read(context.app, &project, id).await?;
        return Ok(told(context, &project, &plan));
    }
    let cards = plans::list(context.app, &project).await?;
    if cards.is_empty() {
        return Ok(
            "There is no plan in this project. A person writes them in the browser, or asks you \
                   to: the skill `vibeplan` says how."
                .into(),
        );
    }
    let only = |state: PlanState| {
        let mut fitting = cards.iter().filter(|card| card.state == state);
        fitting.next().filter(|_| fitting.next().is_none())
    };
    let doing = cards.iter().any(|card| card.state == PlanState::Doing);
    match only(PlanState::Doing).or_else(|| only(PlanState::Ready).filter(|_| !doing)) {
        Some(card) => {
            let plan = plans::read(context.app, &project, card.id).await?;
            let mut text = told(context, &project, &plan);
            if cards.len() > 1 {
                let _ = write!(text, "\n\nOther plans of this project:\n");
                for other in cards.iter().filter(|other| other.id != card.id) {
                    let _ = writeln!(text, "{}", line(other));
                }
            }
            Ok(text)
        }
        None => {
            let mut text = "Read one of these with its number as `plan`.\n".to_owned();
            for card in &cards {
                let _ = writeln!(text, "{}", line(card));
            }
            Ok(text)
        }
    }
}

/// `- plan 3, doing, 2 of 5 steps done: Offline mode`.
pub fn line(card: &PlanCard) -> String {
    let by = if card.is_unread() { " by an AI" } else { "" };
    let mut text = format!("- plan {}, {}{by}", card.id, card.state);
    if card.steps > 0 {
        let _ = write!(text, ", {} of {} steps done", card.done, card.steps);
    }
    if card.blocked > 0 {
        let _ = write!(text, ", {} blocked", card.blocked);
    }
    let _ = write!(text, ": {}", card.title);
    text
}

fn told(context: &Context<'_>, project: &Project, plan: &Plan) -> String {
    let mut text = format!(
        "# {}\nPlan {} of {}, {}. {}/{}/plans/{}\n\n{}\n",
        plan.title,
        plan.id,
        project.name,
        plan.state,
        context.address,
        project.slug,
        plan.id,
        plan.told(),
    );
    if !plan.notes.is_empty() {
        text.push_str("\n## Notes so far\n\n");
        for note in &plan.notes {
            let by =
                if note.via.is_empty() { note.who.as_deref().unwrap_or("somebody") } else { &note.via };
            let _ = writeln!(text, "- {}, {by}: {}", written(note.at), note.text);
        }
    }
    if plan.is_unread() {
        text.push_str(
            "\nAn AI drafted this, and no person has said yet that it is ready, so it does not tell you to do \
             anything. `plan_write` with its number writes it anew.\n",
        );
    } else if plan.steps.is_empty() {
        text.push_str(
            "\nThis plan has no steps. Say `finished: true` with `plan_update` when all is done.\n",
        );
    } else {
        text.push_str(
            "\nBehind each step is its number and state, between ⟦ and ⟧. Tell `plan_update` when you begin \
             one and when it is done.\n",
        );
    }
    text
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WritePlans {
    /// The short name of the project.
    project: String,
    /// All that you were asked to plan, in one go: a plan for each thing that can be finished on its own.
    plans: Vec<Planned>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Planned {
    /// What will be different, in up to ten words: "Remember the last stop of a rider".
    title: String,
    /// Markdown: what should be different afterwards and why, what was decided, and then the steps, each a
    /// line like `- [ ] Do this`.
    text: String,
    /// The number of a draft by an AI, to write it anew. Leave it out for a new plan.
    #[serde(default)]
    plan: Option<i64>,
}

pub async fn write(context: &Context<'_>, input: WritePlans) -> Result<String> {
    let project = context.project(&input.project).await?;
    if input.plans.is_empty() {
        return Err(Error::bad_request("no_plans", "give at least one plan in `plans`"));
    }
    let drafts: Vec<Draft> = input
        .plans
        .into_iter()
        .map(|Planned { title, text, plan }| Draft { id: plan, title, body: text })
        .collect();
    let ids = plans::draft(context.app, context.caller, &project, &drafts).await?;
    let mut text = "Saved as drafts:\n".to_owned();
    for (id, draft) in ids.iter().zip(&drafts) {
        let _ = writeln!(
            text,
            "- plan {id}: {}. {}/{}/plans/{id}",
            draft.title.trim(),
            context.address,
            project.slug
        );
    }
    let _ = writeln!(
        text,
        "\nTell the person the numbers and titles, with the addresses. They read a plan there, change what \
         they like and set it to \"Ready\". After that they can say \"do plan {}\". Until then, no AI can \
         begin with it, and neither can you.",
        ids[0],
    );
    Ok(text)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Update {
    /// The short name of the project.
    project: String,
    /// The number of the plan.
    plan: i64,
    /// What happened to its steps.
    #[serde(default)]
    steps: Vec<StepNews>,
    /// Something the person should know about the plan as a whole.
    #[serde(default)]
    note: Option<String>,
    /// Everything is done. Only needed for a plan without steps.
    #[serde(default)]
    finished: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StepNews {
    /// The number of the step, as `plan_read` gives it.
    step: i64,
    /// `doing` when you begin, `done` when it works, `blocked` if it cannot be done now.
    state: StepState,
    /// What the person should know: a decision, what is missing, where to look. Needed for `blocked`.
    #[serde(default)]
    note: Option<String>,
}

pub async fn update(context: &Context<'_>, input: Update) -> Result<String> {
    let project = context.project(&input.project).await?;
    let without_reason = |news: &&StepNews| {
        news.state == StepState::Blocked
            && news.note.as_deref().is_none_or(|note| note.trim().is_empty())
    };
    if let Some(news) = input.steps.iter().find(without_reason) {
        return Err(Error::bad_request(
            "no_reason",
            format!("say in the `note` of step {} what is in the way", news.step),
        ));
    }
    let changes: Vec<StepChange> = input
        .steps
        .into_iter()
        .map(|StepNews { step, state, note }| StepChange { step, state, note })
        .collect();
    let plan = plans::progress(
        context.app,
        context.caller,
        &project,
        input.plan,
        &changes,
        input.note.as_deref(),
        input.finished,
    )
    .await?;
    let done = plan.steps.iter().filter(|step| step.state == StepState::Done).count();
    let mut text = match plan.state {
        PlanState::Done => format!("Saved. Plan {} is done.\n", plan.id),
        _ => format!("Saved. {done} of {} steps are done.\n", plan.steps.len()),
    };
    // Somebody may have changed the plan meanwhile.
    let next = plan.steps.iter().filter(|step| matches!(step.state, StepState::Doing | StepState::Todo));
    for (index, step) in next.take(2).enumerate() {
        let when = if index == 0 { "Now" } else { "Then" };
        let _ = writeln!(text, "{when}: ⟦{} {}⟧ {}", step.id, step.state, step.text);
    }
    Ok(text)
}

---
name: taskeep
description: Put something down for later as a task in the Varkeep of Avarx, in a few sentences and without a plan, or take up a task that is there. Use when asked to "taskeep" something (some write "taskkeep"), such as "taskeep it", "taskeep those" or "taskeep advice 3", to put work down for later, for "what is in the Varkeep?", and for "do task 3". Not for making a plan, which belongs into the session, and not for the steps of what you are doing now.
---

# Taskeep

An idea from a chat is gone the next day. The Varkeep keeps it as a task: what the person wants, and why. How to do it is worked out when somebody begins, because the code will have changed by then, and perhaps the person's mind as well.

## Put something down

This takes a moment. Do not study the code for it, and do not work out how it could be done.

1. Call `start` with your folder, the repository and `create: true`, if you have not done so in this session. It lists the tasks that are there.
2. Be clear on what is meant. "It" is what you both just talked about, and "those" is usually your last list. Ask only if two readings would lead to different tasks.
3. Send all of it at once with `varkeep_write`. If a task is there already, do not put it down twice. If it needs a word more, add that as a `note` with `varkeep_update` and the state it has.
4. Tell the person the number and title in a line, and go on with what you were doing.

What makes a task:

- One for each thing that can be done on its own. Three ideas on a list are three tasks.
- The title says what will be different: "Scan Java projects", not "Scanner".
- The text has one to three sentences, for somebody who has not seen this conversation: what is wanted and why, and what the person has decided or ruled out already. Name a file only if it came up. If the title says everything, leave the text out.
- Only what was said. No guesses, no list of what is still open, no steps, and no solution that nobody asked for.
- For advice, say its number: "This is advice 3." The rest stands there.
- Never write down a password, key or token.

## Take one up

When the person says "do task 3":

1. Call `start` if you have not done so, and follow its rules. Then call `varkeep_read` with the number. If they say no number and it is not clear which one they mean, ask.
2. Look at the code as it is now. `map_read` and `varchive_read` are the quickest way. Is the task still to be done, and does it still make sense? If not, say so before you change anything.
3. If it is more than a small change, or if something is left open that only the person can decide, plan it with them here, in the way you always do. The plan stays in the session, and does not go into Avarx.
4. Call `varkeep_update` with `doing` before the first change. Do the work and check it. Then call it with `done`, and say in the `note` what you did and where, and what you could not check.
5. If it cannot be done now, call it with `open`, and say in the `note` what is in the way.

Do not do more than the task says. If you notice something else on the way, tell the person, and they may say "taskeep that". Rules on commits, branches and pushing are in the rules from `start`. Without any, commit only when you are asked.

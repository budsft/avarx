---
name: vibeplan
description: Turn ideas, a list or advice from the conversation into plans in Avarx, as drafts that the person reads and makes ready. Use when asked to "vibeplan" something, such as "vibeplan those", "vibeplan 2 and 3" or "vibeplan advice 3", to make a plan of something, or to put work down for later. Not for carrying a plan out, which is the skill `plan`.
---

# Vibeplan

An idea from a chat is gone the next day. You put it where the person finds it, so that they, you or another AI can take it up at any time. That other AI has not seen this conversation, and has only what you write.

1. Call `start` with your folder, the repository and `create: true`.
2. Be clear on what is meant. "Those" is what you both just talked about, usually your last list. Take over what the person has decided or ruled out on the way. Ask only if two readings would lead to different plans.
3. Look at the code until the steps are true. `map_read` and `varchive_read` are the quickest way, and then the files that will change. For advice, call `advice_read` and check that it still holds.
4. Call `plan_read`. Do not plan something twice. If a plan is there already, and only an AI has drafted it, write that one anew with its number. If it is a person's, propose the change with `suggest`.
5. Send all plans at once with `plan_write`.
6. Tell the person the numbers and titles, with the addresses, and what they still have to decide. Do not repeat the plans, and do not begin with one: they make it ready in the browser first.

## What makes a plan

- One plan for each thing that can be finished on its own. Three ideas on a list are usually three plans. Small ones that belong together are one.
- The title says what will be different: "Scan Python projects", not "Scanner".
- The text begins with what should be different afterwards, and why, in one to three sentences.
- Then what was decided, and what is left out on purpose, if there is any of it.
- Then 3 to 10 steps, in the order they are done, each a line that begins with `- [ ]`. A step is something that can be checked on its own. Say where it happens, with paths in backticks: "Read classes and functions in a new `src/scan/python.rs`".
- The last steps say how one knows that it works, such as what to test or to try.
- What only the person can decide stands under "To decide", as a list without boxes, with what you would choose.

Do not plan more than was asked for. Leave out what the rules say anyway, such as committing or pushing. Never write down a password, key or token.

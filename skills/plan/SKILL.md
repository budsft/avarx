---
name: plan
description: Work on a plan in Avarx, step by step, so that the person can follow the progress. Use when asked to look at the plan, to do or implement a plan, or to go on with one. To write a new plan, use the skill `vibeplan`.
---

# Plan

A plan says what a person wants to have done. You carry it out, and they watch the steps get done in the browser.

1. Call `start` in the project's folder, and follow its rules.
2. Call `plan_read`. If there are several plans and it is not clear which one is meant, take the one that is `doing`, then the one that is `ready`. Ask if that does not settle it. A `draft` is still being written: begin with one only when the person means exactly that one. A draft by an AI has to be made ready by the person first, in the browser. Give them its address.
3. Read the whole plan before you change anything. If the code makes a step impossible or pointless, say so before you begin.
4. For each step: `plan_update` with `doing`, do the work, check it, then `plan_update` with `done`. Add a note only when the person should know something: what you decided, what you left out, where to look.
5. If a step cannot be done, mark it `blocked` with the reason, and go on with what does not depend on it.
6. When all steps are done, the plan is done. A plan without steps needs `finished: true` at the end.

The plan belongs to the person. Do not do more than it says. If it should be changed, use `suggest` with the new text, and go on with what is certain.

Rules on commits, branches and pushing are in the rules from `start`. Without any, commit only when you are asked.

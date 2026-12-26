---
name: vibescribe
description: Write down in the Varchive, the private wiki of a project in Avarx, what its code cannot say, such as decisions and their reasons, operations, background and traps. Use when asked to "vibescribe" something or a whole project, to "write that down" or put it in the wiki, or when you need such knowledge. Not for a README, docs in the repository, a GitHub wiki or your own memory.
---

# Vibescribe

The Varchive is the private wiki of a project, outside of its repository. It holds what a good colleague would tell somebody new, but what must not or need not be public. The code already says what there is. You write down why it is so, and what to do when it breaks.

If you only need to know something, `varchive_read` is enough: with `find` for a word, or without it for the list of pages.

## What is wanted

- **One thing**, such as "vibescribe why there is no cache", "write that down" or "put it in the wiki". Write that, and nothing else. If you have learned something more that belongs here, offer to write it down.
- **A whole project**, such as "vibescribe this project" or "fill the Varchive". Find out what the code leaves open, and ask the person.

"Vibescribe this" means what you have just talked about. If there was nothing yet, it means the project.

## Write one thing

1. Call `start` with your folder, the repository and `create: true` if you have not done so in this project, and `varchive_read` for the list of pages. Read those that are close to your subject.
2. If the reason is missing, ask for it. Never write one that you only suppose.
3. Send it with `varchive_write`. Extend a page that fits instead of adding another one. Ten good pages are worth more than fifty.

## Go through a project

1. Call `start` as above, then `varchive_read`, and read the pages that are there. If the project has a map, `map_read` shows your way.
2. Look for what makes somebody new ask "why?" or "what now?": an unusual choice, a workaround, a limit without a reason, a service it depends on, the way it is deployed. The README, the configuration and the history of the repository say more about this than the code. Do not read the whole project.
3. Ask the person up to five questions, all at once: those whose answers would be missed most. Each is about one thing and names what you saw, such as "Every request reads from the disk. Why is there no cache?" or "Who is asked when the deployment fails?" Say that they can skip any of them.
4. Write pages from the answers, and from what you can prove, such as a message in the history. Say where you have it from. What nobody answered gets no page.

If nobody is there to answer, write only what you can prove, and put the open questions at the end of your answer.

## What belongs here

- Decisions, with the reason and what was rejected.
- Operations: how it is deployed, where it runs, what to do when it breaks, who to ask.
- Background: customers, contracts, plans, limits, and quirks of other services.
- Traps: what looks wrong but is on purpose, and what has gone wrong before.

What the code already says does not belong here, and neither does what the map says.

**Never write a password, key or token on a page.** Write where it is kept and what it is for. Mark a page as `sensitive` when it would hurt if a stranger, or another AI, could read it.

## How to write

- The title names the subject: "Deployment", "Why there is no cache". Begin with the answer, then the details.
- A page says what is known. Open questions go to the person, and never on a page.
- Short paragraphs and lists, in Markdown. Dates in full, such as 2026-12-25, never "recently".
- Write `[[Title of a page]]` to lead to another page, and `@src/db.rs` or `@src/db.rs#Db::open` to lead to a place on the map.
- When you change a page, keep what is still true. Older versions stay available, but nobody likes to need them.

Tell the person at the end what you wrote and where.
